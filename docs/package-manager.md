# Unified Package Manager (`rusty-pm`)

`rusty-pm` manages Rust Cargo crates, Python wheels, and remote `.rusty` modules together inside a self-contained `.rusty/` project directory.

---

## Manifest File: `rusty.toml`

```toml
[package]
name = "my-hybrid-app"
version = "0.1.0"
edition = "2026"
description = "A Rusty hybrid application"
entry = "src/main.rusty"
authors = ["mohtasham-kali"]

[dependencies.rust]
tokio = "1.0"
serde = "1.0"

[dependencies.python]
fastapi = ">=0.110.0"
uvicorn = ">=0.28.0"
numpy = ">=1.26.0"

[dependencies.rusty]
"github.com/mohtasham-kali/rusty-stdlib" = "v0.1.0"
```

---

## Isolated `.rusty/` Workspace & `rusty.lock`

- **`.rusty/venv/`**: Isolated Python virtual environment managed via `uv` (with automatic fallback to `python3 -m venv` + `pip`).
- **`.rusty/target/`**: Cached build & AOT artifacts (`.rcache`).
- **`rusty.lock`**: Deterministic lockfile capturing resolved Cargo crates and Python packages.

---

## CLI Reference

| Command | Description |
| :--- | :--- |
| `rusty-pm init [name]` | Initialize `rusty.toml`, `src/main.rusty`, `.gitignore`, and `.rusty/` |
| `rusty-pm add --rust <crate> [--version <ver>]` | Add a Rust crate to `[dependencies.rust]` |
| `rusty-pm add --py <pkg> [--version <ver>]` | Add and install a Python package into `.rusty/venv` |
| `rusty-pm add --rusty <repo> [--version <ver>]` | Add a GitHub-hosted `.rusty` module dependency |
| `rusty-pm install` | Install all declared Python & Rust dependencies and update `rusty.lock` |
| `rusty-pm sync` | Detect packages installed manually with `pip` inside `.rusty/venv` and sync them back to `rusty.toml` |
| `rusty-pm run [file.rusty]` | Run the project entry point or a specified `.rusty` file |
| `rusty-pm dev` | Execute `src/main.rusty` and launch `server.py` (Uvicorn) or `package.json` (`npm start`) |
| `rusty-pm create <name> --template <tpl>` | Scaffold a project (`fastapi` or `react-electron`) |

