pub mod ast;
pub mod cache;
pub mod ffi;
pub mod lexer;
pub mod memory;
pub mod parser;
pub mod python;
pub mod runtime;
pub mod security;

pub use cache::AotCache;
pub use lexer::Lexer;
pub use memory::{ArenaStats, LazyRange, MemoryArena, RustyValue};
pub use parser::Parser;
pub use python::PythonBridge;
pub use runtime::{Environment, RustyRuntime};
pub use security::{firewall_check, inspect_payload, RateLimiter, SecurityDecision};

/// Compiles and executes a Rusty source string with optional AOT caching
pub fn execute_source(
    source: &str,
    runtime: &mut RustyRuntime,
    use_cache: bool,
) -> Result<RustyValue, String> {
    let cache = AotCache::new();
    let hash = AotCache::compute_hash(source);

    let program = if use_cache {
        if let Some(cached_prog) = cache.load(&hash) {
            cached_prog
        } else {
            let mut lexer = Lexer::new(source);
            let tokens = lexer.tokenize()?;
            let mut parser = Parser::new(tokens);
            let parsed = parser.parse_program()?;
            let _ = cache.save(&hash, &parsed);
            parsed
        }
    } else {
        let mut lexer = Lexer::new(source);
        let tokens = lexer.tokenize()?;
        let mut parser = Parser::new(tokens);
        parser.parse_program()?
    };

    runtime.eval_program(&program)
}
