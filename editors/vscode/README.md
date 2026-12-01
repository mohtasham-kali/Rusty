# Rusty Language Support for VS Code

Official Visual Studio Code language extension for **Rusty** (`*.rusty`) — the hybrid programming language combining Rust's low-memory performance with Python's ecosystem.

## Features

- **Syntax Highlighting** for `.rusty` files:
  - Native Rust-style `fn` / `async fn` and Python-style `def` / `async def` functions
  - `struct`, `let`, `mut`, control flow (`if`, `else`, `while`, `for`, `in`, `await`)
  - Python interop blocks (`py { ... }`), `py import`, and `py <module>.<func>(...)`
  - Built-ins (`print`, `println`, `range`, `len`, `arena_alloc`, `arena_stats`, `time_now_ms`, `sleep_ms`)
- **Language Configuration**: Auto-closing brackets/quotes, smart indentation, and `//` / `/* */` comment toggling.
- **Custom `.rusty` File & Extension Icon**.

## Installation & CLI Setup

Install the Rusty runtime (`rusty`) and unified package manager (`rusty-pm`) from https://github.com/mohtasham-kali/rusty:

```bash
# Linux / macOS
curl -fsSL https://raw.githubusercontent.com/mohtasham-kali/rusty/main/install.sh | sh
```

```powershell
# Windows (PowerShell)
irm https://raw.githubusercontent.com/mohtasham-kali/rusty/main/install.ps1 | iex
```

## License

MIT — Copyright (c) 2026 `mohtasham-kali`

