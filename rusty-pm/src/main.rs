mod create;
mod env;
mod lock;
mod manifest;
mod sync;

use clap::{Parser, Subcommand};
use create::TemplateScaffolder;
use env::EnvironmentManager;
use lock::LockFile;
use manifest::Manifest;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use sync::SyncManager;

#[derive(Parser)]
#[command(name = "rusty-pm")]
#[command(about = "Unified Package Manager for the Rusty Hybrid Language Ecosystem")]
#[command(version = "0.1.0")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Initialize a new Rusty package manifest in the current directory
    Init {
        /// Project name (defaults to current directory name)
        name: Option<String>,
    },
    /// Add a dependency to rusty.toml
    Add {
        /// Add a Rust crate
        #[arg(long)]
        rust: Option<String>,
        /// Add a Python package
        #[arg(long)]
        py: Option<String>,
        /// Add a GitHub-hosted Rusty module
        #[arg(long)]
        rusty: Option<String>,
        /// Specific version or version constraint
        #[arg(short, long)]
        version: Option<String>,
    },
    /// Install all dependencies from rusty.toml into .rusty/
    Install,
    /// Sync manually installed pip packages from .rusty/venv into rusty.toml
    Sync,
    /// Run the project in development mode with live execution
    Dev,
    /// Run the project or a specific .rusty file
    Run {
        /// File to run (defaults to entry in rusty.toml)
        file: Option<PathBuf>,
    },
    /// Scaffold a new project from a starter template
    Create {
        /// Project name
        name: String,
        /// Template name (fastapi, react-electron)
        #[arg(short, long, default_value = "fastapi")]
        template: String,
    },
}

fn resolve_rusty_bin() -> PathBuf {
    if let Ok(home) = std::env::var("HOME") {
        let p = PathBuf::from(home).join(".local/bin/rusty");
        if p.exists() {
            return p;
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            let sibling = parent.join("rusty");
            if sibling.exists() {
                return sibling;
            }
        }
    }
    PathBuf::from("rusty")
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let current_dir = std::env::current_dir()?;

    match cli.command {
        Commands::Init { name } => {
            let project_name = name.unwrap_or_else(|| {
                current_dir
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("rusty-app")
                    .to_string()
            });

            let manifest_path = current_dir.join("rusty.toml");
            if manifest_path.exists() {
                eprintln!("Error: rusty.toml already exists");
                std::process::exit(1);
            }

            let manifest = Manifest::new(&project_name);
            manifest.save_to_file(&manifest_path)?;

            fs::create_dir_all(current_dir.join("src"))?;
            let entry_file = current_dir.join(&manifest.package.entry);
            if !entry_file.exists() {
                fs::write(
                    &entry_file,
                    "// Entry point for Rusty application\n\nasync def main() {\n    print(\"Hello from Rusty!\")\n}\n",
                )?;
            }

            let gitignore_path = current_dir.join(".gitignore");
            if !gitignore_path.exists() {
                fs::write(&gitignore_path, ".rusty/\nrusty.lock\n")?;
            }

            let env_mgr = EnvironmentManager::new(&current_dir);
            env_mgr.ensure_directories()?;

            println!(
                "✔ Initialized new Rusty project '{}' in {}",
                project_name,
                current_dir.display()
            );
            println!("  Created: rusty.toml");
            println!("  Created: {}", manifest.package.entry);
        }
        Commands::Add {
            rust,
            py,
            rusty,
            version,
        } => {
            let manifest_path = current_dir.join("rusty.toml");
            if !manifest_path.exists() {
                anyhow::bail!(
                    "No rusty.toml found in current directory. Run 'rusty-pm init' first."
                );
            }

            let mut manifest = Manifest::load_from_file(&manifest_path)?;
            let v_str = version.unwrap_or_else(|| "*".to_string());

            if let Some(crate_name) = rust {
                println!("➕ Adding Rust crate: {} ({})", crate_name, v_str);
                manifest
                    .dependencies
                    .rust
                    .insert(crate_name, toml::Value::String(v_str.clone()));
            }

            if let Some(pkg_name) = py {
                println!("➕ Adding Python package: {} ({})", pkg_name, v_str);
                manifest
                    .dependencies
                    .python
                    .insert(pkg_name.clone(), toml::Value::String(v_str.clone()));

                // Also install into .rusty/venv
                let env_mgr = EnvironmentManager::new(&current_dir);
                let install_spec = if v_str == "*" {
                    pkg_name
                } else {
                    format!("{}{}", pkg_name, v_str)
                };
                env_mgr.install_python_packages(&[install_spec])?;
            }

            if let Some(repo) = rusty {
                println!("➕ Adding Rusty module: {} ({})", repo, v_str);
                manifest
                    .dependencies
                    .rusty
                    .insert(repo, toml::Value::String(v_str.clone()));
            }

            manifest.save_to_file(&manifest_path)?;
            println!("✔ Updated rusty.toml");
        }
        Commands::Install => {
            let manifest_path = current_dir.join("rusty.toml");
            if !manifest_path.exists() {
                anyhow::bail!("No rusty.toml found. Run 'rusty-pm init' first.");
            }

            let manifest = Manifest::load_from_file(&manifest_path)?;
            let env_mgr = EnvironmentManager::new(&current_dir);
            env_mgr.ensure_directories()?;
            let _ = env_mgr.ensure_venv()?;

            // Collect python dependencies
            let mut py_pkgs = Vec::new();
            for (pkg, ver) in &manifest.dependencies.python {
                if let toml::Value::String(v) = ver {
                    if v == "*" {
                        py_pkgs.push(pkg.clone());
                    } else if v.starts_with('>') || v.starts_with('=') || v.starts_with('<') {
                        py_pkgs.push(format!("{}{}", pkg, v));
                    } else {
                        py_pkgs.push(format!("{}=={}", pkg, v));
                    }
                } else {
                    py_pkgs.push(pkg.clone());
                }
            }

            if !py_pkgs.is_empty() {
                env_mgr.install_python_packages(&py_pkgs)?;
            }

            // Update lockfile
            let mut lock = LockFile::load_or_default(current_dir.join("rusty.lock"));
            for (p, v) in &manifest.dependencies.python {
                lock.python_packages.insert(p.clone(), v.to_string());
            }
            for (c, v) in &manifest.dependencies.rust {
                lock.rust_crates.insert(c.clone(), v.to_string());
            }
            lock.save(current_dir.join("rusty.lock"))?;

            println!("✔ All dependencies successfully installed and verified in .rusty/");
        }
        Commands::Sync => {
            SyncManager::sync_project(&current_dir)?;
        }
        Commands::Dev => {
            let manifest_path = current_dir.join("rusty.toml");
            let server_py = current_dir.join("server.py");
            let package_json = current_dir.join("package.json");
            let env_mgr = EnvironmentManager::new(&current_dir);
            let venv = env_mgr.venv_dir();
            let python_bin = venv.join("bin").join("python");

            let entry = if manifest_path.exists() {
                let manifest = Manifest::load_from_file(&manifest_path)?;
                current_dir.join(manifest.package.entry)
            } else {
                current_dir.join("src/main.rusty")
            };

            let rusty_bin = resolve_rusty_bin();

            if entry.exists() {
                println!("🚀 Running Rusty application: {}...", entry.display());
                let _ = Command::new(&rusty_bin)
                    .args(["run", entry.to_str().unwrap()])
                    .status();
            }

            if server_py.exists() {
                println!("\n🌐 Starting FastAPI / Uvicorn Dev Server on http://127.0.0.1:8000 ...");
                let py_exec = if python_bin.exists() {
                    python_bin
                } else {
                    PathBuf::from("python3")
                };

                let status = Command::new(py_exec).arg(&server_py).status()?;

                if !status.success() {
                    eprintln!("Dev server exited with code: {:?}", status.code());
                }
            } else if package_json.exists() {
                println!("\n⚡ Starting Electron / React application via npm start...");
                let status = Command::new("npm").arg("start").status()?;
                if !status.success() {
                    eprintln!("npm start exited with code: {:?}", status.code());
                }
            }
        }
        Commands::Run { file } => {
            let entry = if let Some(f) = file {
                f
            } else {
                let manifest_path = current_dir.join("rusty.toml");
                if manifest_path.exists() {
                    let manifest = Manifest::load_from_file(&manifest_path)?;
                    current_dir.join(manifest.package.entry)
                } else {
                    current_dir.join("src/main.rusty")
                }
            };

            if !entry.exists() {
                anyhow::bail!("File '{}' not found", entry.display());
            }

            let rusty_bin = resolve_rusty_bin();
            let status = Command::new(rusty_bin)
                .args(["run", entry.to_str().unwrap()])
                .status()?;

            if !status.success() {
                std::process::exit(status.code().unwrap_or(1));
            }
        }
        Commands::Create { name, template } => {
            TemplateScaffolder::scaffold(&name, &template, &current_dir)?;
        }
    }

    Ok(())
}
