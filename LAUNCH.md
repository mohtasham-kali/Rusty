# Rusty `v0.1.0` Public Launch Templates

Repository: https://github.com/mohtasham-kali/rusty

---

## 1. GitHub Release Notes (`v0.1.0`)

```markdown
## Rusty `v0.1.0` — Hybrid Systems Speed Meets the Python Ecosystem

**Rusty** (`*.rusty`) is an open-source hybrid programming language and runtime pairing Rust's compact memory layout and cooperative Tokio async with first-class Python interoperability, managed by **`rusty-pm`**.

### Highlights
- **Bidirectional `fn` + `def` syntax**: Write native zero-GIL `fn` kernels and Python-bridged `def` orchestrators in the same `.rusty` file.
- **Lazy Python initialization**: Embedded Python boots only when `py` is invoked — pure-Rust scripts pay zero interpreter overhead.
- **Single-threaded cooperative async**: Defaults to Tokio `current_thread` with GIL release during Rust compute.
- **Unified Package Manager (`rusty-pm`)**: Manage Cargo crates and `.rusty/venv` Python packages together in `rusty.toml`, with `rusty-pm sync` and `fastapi` / `react-electron` templates.
- **Python Import Hook (`rusty-lang`) & C ABI**: Import `.rusty` modules directly from FastAPI, Flask, or Django, or embed `librusty_core` via `extern "C"`.

### Quick Install
**Linux / macOS:**
```bash
curl -fsSL https://raw.githubusercontent.com/mohtasham-kali/rusty/main/install.sh | sh
```
**Windows (PowerShell):**
```powershell
irm https://raw.githubusercontent.com/mohtasham-kali/rusty/main/install.ps1 | iex
```
**PyPI & Cargo:**
```bash
pip install rusty-lang
cargo install rusty-cli rusty-pm
```

Full documentation: https://github.com/mohtasham-kali/rusty
```

---

## 2. X / Twitter Thread

```text
Introducing Rusty v0.1.0 — a hybrid programming language (*.rusty) combining Rust's low-memory speed with Python's ecosystem.

- Mix native `fn` & Python-bridge `def` in one `.rusty` file
- Lazy Python init (0 overhead for pure Rust)
- Unified `rusty-pm` for Cargo + uv/pip

Install:
curl -fsSL https://raw.githubusercontent.com/mohtasham-kali/rusty/main/install.sh | sh

Repo: https://github.com/mohtasham-kali/rusty
```

---

## 3. Show HN / Reddit (`r/rust`, `r/Python`)

**Title:** Show HN: Rusty v0.1.0 – Hybrid language (`.rusty`) combining Rust compute (`fn`) with Python interop (`def`) + unified `rusty-pm`

```text
Hi everyone,

I just released Rusty v0.1.0 (MIT): https://github.com/mohtasham-kali/rusty

Rusty lets you combine compact, zero-GIL Rust-style functions (`fn`) and Python-bridged functions (`def`) in a single `.rusty` script:
- Lazy Python initialization (embedded libpython only boots when `py` is called)
- Single-threaded cooperative async by default via Tokio `current_thread`
- Compact native values + bump-allocated `MemoryArena` + lazy `range()`
- Unified package manager (`rusty-pm`) orchestrating `rusty.toml`, `.rusty/venv` (`uv`/`pip`), Cargo dependencies, and FastAPI / React+Electron templates
- `rusty-py-bridge` (`pip install rusty-lang`) so FastAPI/Flask/Django can import `.rusty` files directly, plus an `extern "C"` ABI for native embedding.

Would love feedback on the language ergonomics, runtime architecture, and package manager workflow!
```

