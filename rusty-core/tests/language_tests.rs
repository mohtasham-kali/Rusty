use rusty_core::{execute_source, AotCache, RustyRuntime, RustyValue};

#[test]
fn test_bidirectional_fn_and_def() {
    let source = r#"
fn double(n: int) -> int {
    return n * 2
}

def greet_calc(base: int, factor: int = 3) -> int {
    return double(base) + factor
}

async def main() {
    let a = greet_calc(10)
    let b = greet_calc(base=10, factor=5)
    return a + b
}
"#;
    let mut rt = RustyRuntime::new();
    let res = execute_source(source, &mut rt, false).expect("execution failed");
    assert_eq!(res, RustyValue::Int(23 + 25));
}

#[test]
fn test_python_style_print_and_println() {
    let source = r#"
def run() -> int {
    print()
    print("Hello", "Rusty", sep=", ", end="!\n")
    print("NoNewline", end="", flush=true)
    println(" -> {}", 42)
    return 42
}
return run()
"#;
    let mut rt = RustyRuntime::new();
    let res = execute_source(source, &mut rt, false).expect("print failed");
    assert_eq!(res, RustyValue::Int(42));
}

#[test]
fn test_invalid_print_kwarg_rejected() {
    let source = r#"print("hi", unknown_kw=1)"#;
    let mut rt = RustyRuntime::new();
    let err = execute_source(source, &mut rt, false).unwrap_err();
    assert!(err.contains("unknown_kw"), "unexpected error: {}", err);
}

#[test]
fn test_lazy_range_and_arena() {
    let source = r#"
let r = range(0, 100000)
let count = len(r)
let _off = arena_alloc("compact buffer")
let stats = arena_stats()
assert(count == 100000, "range length mismatch")
assert(stats.allocated_bytes >= 14, "arena allocation failed")
return count
"#;
    let mut rt = RustyRuntime::new();
    let res = execute_source(source, &mut rt, false).expect("arena test failed");
    assert_eq!(res, RustyValue::Int(100000));
}

#[test]
fn test_python_math_interop() {
    let source = r#"
py import math

async def main() {
    let root = py math.sqrt(144)
    return root
}
"#;
    let mut rt = RustyRuntime::new();
    let res = execute_source(source, &mut rt, false).expect("python interop failed");
    assert_eq!(res, RustyValue::Float(12.0));
}

#[test]
fn test_aot_cache_hash_determinism() {
    let h1 = AotCache::compute_hash("def a() { return 1 }");
    let h2 = AotCache::compute_hash("def a() { return 1 }");
    let h3 = AotCache::compute_hash("def a() { return 2 }");
    assert_eq!(h1, h2);
    assert_ne!(h1, h3);
}

