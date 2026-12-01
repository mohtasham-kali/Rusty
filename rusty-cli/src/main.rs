use clap::{Parser, Subcommand};
use rusty_core::{
    execute_source, AotCache, Lexer, Parser as RustyParser, RustyRuntime, RustyValue,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

fn resolve_file_path(path: &Path) -> PathBuf {
    if path.exists() {
        return path.to_path_buf();
    }

    // If relative, search upwards through parent directories (e.g. if executed from a subfolder)
    if path.is_relative() {
        if let Ok(curr) = std::env::current_dir() {
            let mut dir = curr.as_path();
            while let Some(parent) = dir.parent() {
                let candidate = parent.join(path);
                if candidate.exists() {
                    return candidate;
                }
                dir = parent;
            }
        }
    }

    path.to_path_buf()
}

#[derive(Parser)]
#[command(name = "rusty")]
#[command(about = "Rusty: High-performance hybrid systems & Python runtime")]
#[command(version = "0.1.0")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Run a .rusty script
    Run {
        /// Source file path (*.rusty)
        file: PathBuf,
        /// Disable AOT cache and parse directly
        #[arg(long)]
        no_cache: bool,
        /// Enable multi-threaded Tokio runtime (defaults to single-threaded cooperative)
        #[arg(long)]
        multi_threaded: bool,
        /// Benchmark execution time and print memory stats
        #[arg(short, long)]
        bench: bool,
    },
    /// Ahead-of-Time (AOT) build and cache a .rusty script
    Build {
        /// Source file path
        file: PathBuf,
        /// Custom output path
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Evaluate an inline code string
    Eval {
        /// Code string to evaluate
        code: String,
        /// Enable multi-threaded runtime
        #[arg(long)]
        multi_threaded: bool,
    },
    /// Syntax and structure check without executing
    Check {
        /// Source file path
        file: PathBuf,
    },
    /// Display Rusty runtime and system info
    Info,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Run {
            file,
            no_cache,
            multi_threaded,
            bench,
        } => {
            let file = resolve_file_path(&file);
            if !file.exists() {
                eprintln!("Error: File '{}' not found", file.display());
                std::process::exit(1);
            }

            let source = fs::read_to_string(&file)?;
            let mut runtime = RustyRuntime::with_options(multi_threaded);

            let start = Instant::now();
            let result = execute_source(&source, &mut runtime, !no_cache);
            let elapsed = start.elapsed();

            match result {
                Ok(val) => {
                    if bench {
                        println!("\n─── Performance Benchmark ───");
                        println!("Elapsed Time: {:.2?}", elapsed);
                        println!(
                            "Threading:    {}",
                            if multi_threaded {
                                "Multi-Threaded"
                            } else {
                                "Single-Threaded Cooperative (Tokio current_thread)"
                            }
                        );
                        println!(
                            "Python Init:  {}",
                            if rusty_core::ffi::rusty_is_python_loaded() == 1 {
                                "Loaded (On-demand)"
                            } else {
                                "Zero Overhead (Pure Rust)"
                            }
                        );
                        let arena_stats = runtime.arena.stats();
                        println!("Arena Chunks: {}", arena_stats.total_chunks);
                        println!("Arena Bytes:  {} bytes", arena_stats.allocated_bytes);
                    }
                    if !matches!(val, RustyValue::Nil) {
                        println!("{}", val);
                    }
                }
                Err(e) => {
                    eprintln!("Execution Error: {}", e);
                    std::process::exit(1);
                }
            }
        }
        Commands::Build { file, output } => {
            let file = resolve_file_path(&file);
            if !file.exists() {
                eprintln!("Error: File '{}' not found", file.display());
                std::process::exit(1);
            }

            let source = fs::read_to_string(&file)?;
            let mut lexer = Lexer::new(&source);
            let tokens = match lexer.tokenize() {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("Lexer Error: {}", e);
                    std::process::exit(1);
                }
            };

            let mut parser = RustyParser::new(tokens);
            let program = match parser.parse_program() {
                Ok(p) => p,
                Err(e) => {
                    eprintln!("Parser Error: {}", e);
                    std::process::exit(1);
                }
            };

            let cache = AotCache::new();
            let hash = AotCache::compute_hash(&source);

            let target_path = output.unwrap_or_else(|| {
                let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or("app");
                PathBuf::from(format!(".rusty/target/{}.rcache", stem))
            });

            if let Some(parent) = target_path.parent() {
                let _ = fs::create_dir_all(parent);
            }

            let serialized = serde_json::to_string_pretty(&program)?;
            fs::write(&target_path, serialized)?;
            let _ = cache.save(&hash, &program);

            println!("✔ Successfully compiled and cached artifact:");
            println!("  Source: {}", file.display());
            println!("  Hash:   {}", hash);
            println!("  Output: {}", target_path.display());
        }
        Commands::Eval {
            code,
            multi_threaded,
        } => {
            let mut runtime = RustyRuntime::with_options(multi_threaded);
            match execute_source(&code, &mut runtime, false) {
                Ok(val) => {
                    if !matches!(val, RustyValue::Nil) {
                        println!("{}", val);
                    }
                }
                Err(e) => {
                    eprintln!("Evaluation Error: {}", e);
                    std::process::exit(1);
                }
            }
        }
        Commands::Check { file } => {
            let file = resolve_file_path(&file);
            if !file.exists() {
                eprintln!("Error: File '{}' not found", file.display());
                std::process::exit(1);
            }

            let source = fs::read_to_string(&file)?;
            let mut lexer = Lexer::new(&source);
            let tokens = match lexer.tokenize() {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("Lexer Error: {}", e);
                    std::process::exit(1);
                }
            };

            let mut parser = RustyParser::new(tokens);
            match parser.parse_program() {
                Ok(prog) => {
                    println!(
                        "✔ Syntax Check Passed: {} statements in {}",
                        prog.statements.len(),
                        file.display()
                    );
                }
                Err(e) => {
                    eprintln!("Syntax Error: {}", e);
                    std::process::exit(1);
                }
            }
        }
        Commands::Info => {
            println!("Rusty Language & Runtime Ecosystem");
            println!("  Version:       0.1.0 (2026)");
            println!("  File ext:      .rusty");
            println!("  Default Async: Tokio current_thread (cooperative single core)");
            println!("  Python FFI:    libpython3.13.so (Lazy Initialized)");
            println!("  C ABI:         extern \"C\" ABI ready (Flutter / Electron / WASM)");
            println!("  AOT Cache:     .rusty/cache/ (SHA-256)");
        }
    }

    Ok(())
}
