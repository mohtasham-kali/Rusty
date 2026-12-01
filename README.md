<p align="center">
  <img src="assets/rusty-logo.png" alt="Rusty Logo" width="220" />
</p>

# Rusty: Hybrid Systems & Python Runtime Ecosystem

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Release](https://img.shields.io/github/v/release/mohtasham-kali/rusty)](https://github.com/mohtasham-kali/rusty/releases)

**Rusty** (`*.rusty`) is an open-source hybrid programming language and runtime engine that combines Rust's low-memory, low-CPU execution model and single-core cooperative concurrency with Python's rich library ecosystem (FastAPI, Flask, Django, NumPy, PyTorch, SciPy).

Rusty is managed by **`rusty-pm`**, a unified package manager that orchestrates both Cargo crates and Python distributions inside an isolated `.rusty/` sandbox.

---

## Performance Targets & Architecture

| Feature | Rusty Approach | Python Default | Benefit |
| :--- | :--- | :--- | :--- |
| **RAM Footprint** | Native 64-bit compact values, `LazyRange` iterators, and `MemoryArena` bump allocator | Heavy PyObject headers + pointer indirection | Compact memory footprint |
| **CPU Usage** | Single-threaded cooperative `async`/`await` via Tokio `current_thread` | Heavy OS thread pools with GIL contention | Default **1 core usage**, zero thread churn |
| **Python Overhead** | **Lazy-initialized**: embedded Python boots only upon first `py` call | Eager interpreter initialization | **Near-zero overhead** for pure-Rust scripts |
| **GIL Management** | Releases Python's GIL (`PyEval_SaveThread`) during Rust compute | Constant GIL locking across tasks | Seamless background async tasks |
| **Cold Starts** | SHA-256 AOT hash-cached AST artifacts (`.rusty/cache/`) | Re-parsing on cold execution | Instant re-execution of unchanged scripts |

---

## Quick Start & Installation

### Linux & macOS

```bash
curl -fsSL https://raw.githubusercontent.com/mohtasham-kali/rusty/main/install.sh | sh
```

### Windows (PowerShell)

```powershell
irm https://raw.githubusercontent.com/mohtasham-kali/rusty/main/install.ps1 | iex
```

### Python (`pip`)

Install the `rusty` CLI and `rusty_py_bridge` Python import hook:

```bash
pip install rusty-lang
```

### Cargo (Crates.io)

```bash
cargo install rusty-cli
cargo install rusty-pm
```

### Build from Source

```bash
git clone https://github.com/mohtasham-kali/rusty.git
cd rusty
cargo build --release
```

---

## Bidirectional `fn` (Rust Mode) + `def` (Python-Bridge Mode)

Inside a single `.rusty` file, combine **`fn`** for native zero-GIL compute kernels with **`def`** for Python-parameterized functions and ecosystem calls:

```rusty
// hybrid_app.rusty
py import math

struct ComputeStats {
    primes: int,
    sqrt_primes: float,
    status: str,
}

// Compiled-style native compute function (zero Python GIL overhead)
fn count_primes(limit: int) -> int {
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

// Python-bridge orchestrator with default parameters & `py` interop
async def analyze(limit: int = 20000, label: str = "Prime Report") -> ComputeStats {
    let total = count_primes(limit)
    let root = py math.sqrt(total)
    print(label, "-> primes:", total, "sqrt:", root, sep=" ")

    return ComputeStats {
        primes: total,
        sqrt_primes: root,
        status: "complete",
    }
}

async def main() {
    let report = await analyze(label="Rusty Hybrid Benchmark")
    print("Status:", report.status)
}
```

Run with built-in benchmarking:

```bash
rusty run hybrid_app.rusty --bench
```

---

## Unified Package Manager (`rusty-pm`)

`rusty-pm` manages Cargo crates, Python wheels, and `.rusty` modules in `rusty.toml`:

```bash
rusty-pm init my-app
rusty-pm add --rust tokio
rusty-pm add --py fastapi
rusty-pm install
rusty-pm sync     # Syncs packages installed manually via pip back into rusty.toml
rusty-pm dev
```

Scaffold full-stack templates:

```bash
rusty-pm create my-api --template fastapi
rusty-pm create my-desktop --template react-electron
```

---

## Documentation

- [Language Syntax (`fn`, `def`, `.rusty` rules)](docs/syntax.md)
- [Package Manager (`rusty.toml` & `rusty-pm`)](docs/package-manager.md)
- [Framework Integration (FastAPI, Flask, Django, React, Electron, Flutter)](docs/frameworks.md)
- [Launch & Release Notes](LAUNCH.md)

---

## Repository Workspace Structure

```text
rusty/
├── assets/                  # Rusty logos and icons
├── docs/                    # Language, package manager, and framework docs
├── rusty-core/              # Core compiler, AST parser, MemoryArena, PyO3/FFI C ABI
├── rusty-cli/               # CLI frontend: `rusty run`, `build`, `eval`, `check`, `info`
├── rusty-pm/                # Unified package manager (`rusty-pm`)
├── rusty-py-bridge/         # Maturin package (`rusty-lang`) & Python import hook
├── editors/vscode/          # VS Code extension & .rusty TextMate grammar
├── examples/                # Runnable .rusty demonstration scripts
├── install.sh               # Linux/macOS one-line installer
├── install.ps1              # Windows PowerShell one-line installer
└── LICENSE                  # MIT License
```

---

## License

Licensed under the [MIT License](LICENSE) — Copyright (c) 2026 `mohtasham-kali`.
