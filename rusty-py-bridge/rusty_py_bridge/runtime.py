import os
import sys
import shutil
import subprocess
import json
import ctypes
from typing import Any, Optional

class RustyRuntime:
    """Wrapper around the Rusty language execution engine."""

    def __init__(self, lib_path: Optional[str] = None):
        self._lib = None
        self._find_and_load_library(lib_path)

    def _find_and_load_library(self, explicit_path: Optional[str]):
        if sys.platform.startswith("win"):
            lib_name = "rusty_core.dll"
        elif sys.platform == "darwin":
            lib_name = "librusty_core.dylib"
        else:
            lib_name = "librusty_core.so"

        base_dir = os.path.dirname(__file__)
        search_candidates = [
            explicit_path,
            os.path.join(base_dir, "..", "..", "target", "debug", lib_name),
            os.path.join(base_dir, "..", "..", "target", "release", lib_name),
            os.path.join(os.path.expanduser("~"), ".rusty", "lib", lib_name),
            f"/usr/local/lib/{lib_name}",
        ]

        for candidate in search_candidates:
            if candidate and os.path.exists(candidate):
                try:
                    self._lib = ctypes.CDLL(candidate)
                    break
                except Exception:
                    pass

        if self._lib:
            self._setup_ffi()

    def _setup_ffi(self):
        # Configure C ABI bindings
        self._lib.rusty_runtime_new.restype = ctypes.c_void_p
        self._lib.rusty_runtime_free.argtypes = [ctypes.c_void_p]

        self._lib.rusty_eval.restype = ctypes.c_void_p
        self._lib.rusty_eval.argtypes = [ctypes.c_void_p, ctypes.c_char_p, ctypes.POINTER(ctypes.c_void_p)]

        self._lib.rusty_value_to_json.restype = ctypes.c_void_p
        self._lib.rusty_value_to_json.argtypes = [ctypes.c_void_p]

        self._lib.rusty_value_free.argtypes = [ctypes.c_void_p]
        self._lib.rusty_string_free.argtypes = [ctypes.c_void_p]

    def eval(self, code: str) -> Any:
        """Evaluates Rusty code string and returns the Python-native representation."""
        if self._lib:
            rt = self._lib.rusty_runtime_new()
            err_ptr = ctypes.c_void_p()
            code_bytes = code.encode("utf-8")
            val_ptr = self._lib.rusty_eval(rt, code_bytes, ctypes.byref(err_ptr))

            if err_ptr.value:
                err_msg = ctypes.string_at(err_ptr.value).decode("utf-8")
                self._lib.rusty_string_free(err_ptr.value)
                self._lib.rusty_runtime_free(rt)
                raise RuntimeError(f"Rusty Evaluation Error: {err_msg}")

            if val_ptr:
                raw_json_ptr = self._lib.rusty_value_to_json(val_ptr)
                if raw_json_ptr:
                    json_bytes = ctypes.string_at(raw_json_ptr)
                    self._lib.rusty_string_free(raw_json_ptr)
                    self._lib.rusty_value_free(val_ptr)
                    self._lib.rusty_runtime_free(rt)
                    return json.loads(json_bytes.decode("utf-8"))
                self._lib.rusty_value_free(val_ptr)

            self._lib.rusty_runtime_free(rt)
            return None

        # Fallback to invoking the installed `rusty` CLI (or `cargo run` in source checkouts)
        rusty_cmd = shutil.which("rusty")
        cmd = (
            [rusty_cmd, "eval", code]
            if rusty_cmd
            else ["cargo", "run", "-q", "-p", "rusty-cli", "--bin", "rusty", "--", "eval", code]
        )
        proc = subprocess.run(cmd, capture_output=True, text=True)
        if proc.returncode != 0:
            raise RuntimeError(f"Rusty Evaluation Error: {proc.stderr}")
        return proc.stdout.strip()

    def run_file(self, filepath: str) -> Any:
        """Executes a .rusty file."""
        with open(filepath, "r", encoding="utf-8") as f:
            code = f.read()
        return self.eval(code)
