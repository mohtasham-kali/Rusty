# Rusty Language Syntax Guide (`.rusty`)

All Rusty source files strictly use the **`.rusty`** file extension. Rusty blends Rust's systems performance and compact memory model with Python-friendly readability.

---

## Functions: `fn` and `def`

Rusty supports both **`fn`** (compiled native-style systems functions) and **`def`** (Python-bridge / ergonomic functions) within the same `.rusty` file. Both support `async`, type annotations, default parameter values, and keyword arguments.

### Native Compute Mode (`fn`)

Use `fn` for tight numerical loops, data kernels, and zero-GIL pure-Rust execution:

```rusty
fn compute_primes(limit: int) -> int {
    let mut count = 0
    let mut n = 2
    while n <= limit {
        let mut is_prime = true
        let mut d = 2
        while d * d <= n {
            if n % d == 0 {
                is_prime = false
                break
            }
            d = d + 1
        }
        if is_prime {
            count = count + 1
        }
        n = n + 1
    }
    return count
}
```

### Python-Bridge Mode (`def`)

Use `def` for orchestration, default parameters, and Python ecosystem integration:

```rusty
py import math

def summarize(total: int, label: str = "Result") {
    let root = py math.sqrt(total)
    print(label, "-> total:", total, "sqrt:", root, sep=" ")
}
```

### Cooperative Async (`async fn` / `async def`)

By default, Rusty runs `async` entry points on a **single-threaded Tokio `current_thread` runtime** and releases Python's GIL during compute work:

```rusty
async def main() {
    let primes = compute_primes(20000)
    summarize(primes, label="Primes Found")
}
```

---

## Variables, Structs, and Types

- Immutable binding: `let x = 42`
- Mutable binding: `let mut count = 0`
- Optional type annotations: `let rate: float = 0.95`
- Semicolons (`;`) are optional.
- Primitive types: `int`, `float`, `str`, `bool`, `nil`, `list`, `map`

```rusty
struct ComputeStats {
    prime_count: int,
    elapsed_ms: float,
    status: str,
}

let stats = ComputeStats {
    prime_count: 2262,
    elapsed_ms: 12.4,
    status: "complete",
}
```

---

## Printing & Built-ins

Rusty provides Python-parameterized `print(...)` as well as Rust-style `println(...)`:

```rusty
print("Hello", "Rusty", sep=", ", end="!\n")
print("Loading...", end="", flush=true)
println("Formatted value: {}", 42)
```

Other built-ins:
- `range(start, end)` / `range(end)`: Lazy iterator with zero eager heap allocation
- `len(collection)`: Length of string, list, map, or `LazyRange`
- `arena_alloc(text)` / `arena_stats()`: Bump-allocated arena buffers
- `time_now_ms()` / `sleep_ms(ms)`: High-resolution clock & async sleep
- `assert(cond, message)`

---

## Python Interoperability (`py`)

Embedded Python is **lazy-initialized** only if a `.rusty` file uses `py`:

- Module import: `py import numpy as np`
- Direct function call: `let val = py math.sqrt(144)`
- Inline Python block:
  ```rusty
  py {
      from fastapi import FastAPI
      app = FastAPI(title="Rusty Service")
  }
  ```

