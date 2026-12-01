# Framework Integration Guide

Rusty is designed to embed cleanly into Python web backends and cross-platform frontend/mobile shells.

---

## 1. Python Web Frameworks (FastAPI, Flask, Django)

Install `rusty-lang` (which includes `rusty_py_bridge`):

```bash
pip install rusty-lang
```

### Using `.rusty` Modules Directly via the Import Hook

```python
import rusty_py_bridge

# Enables `import <module>` for any `.rusty` file on sys.path
rusty_py_bridge.install_hook()

import compute_kernel  # Loads ./compute_kernel.rusty

result = compute_kernel.eval("compute_primes(10000)")
```

### Hosting FastAPI inside a scaffolded `rusty-pm` Project

```bash
rusty-pm create my-api --template fastapi
cd my-api
rusty-pm install
rusty-pm dev
```

`server.py` uses `rusty_py_bridge.RustyRuntime()` to execute `.rusty` compute expressions off the Python bottleneck while FastAPI handles HTTP routing on port `8000`.

---

## 2. React & Electron Desktop Apps

Scaffold a hybrid React/Electron + Rusty backend project:

```bash
rusty-pm create my-desktop --template react-electron
cd my-desktop
rusty-pm install
npm install
rusty-pm dev
```

`rusty-pm` coordinates `src/main.rusty` alongside `package.json` and `electron/main.js`.

---

## 3. Flutter (`dart:ffi`) & Native Embedding via C ABI

`rusty-core` compiles to a shared library (`librusty_core.so`, `librusty_core.dylib`, `rusty_core.dll`) exporting a clean `extern "C"` ABI:

```c
void* rt = rusty_runtime_new();
char* err = NULL;
void* val = rusty_eval(rt, "def add(a, b) { return a + b }\nreturn add(40, 2)", &err);
const char* json_str = rusty_value_to_json(val);
// Use json_str...
rusty_string_free((char*)json_str);
rusty_value_free(val);
rusty_runtime_free(rt);
```

Exported C symbols in `rusty-core/src/ffi.rs`:
- `rusty_runtime_new()` / `rusty_runtime_free(rt)`
- `rusty_eval(rt, source_cstr, err_out)`
- `rusty_run_file(rt, path_cstr, err_out)`
- `rusty_value_to_json(val)` / `rusty_value_free(val)` / `rusty_string_free(s)`
- `rusty_is_python_loaded()`

