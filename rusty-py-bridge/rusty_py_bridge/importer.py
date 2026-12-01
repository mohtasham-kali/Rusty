import os
import sys
import types
from importlib.abc import MetaPathFinder, Loader
from importlib.machinery import ModuleSpec
from .runtime import RustyRuntime

class RustyLoader(Loader):
    def __init__(self, filepath):
        self.filepath = filepath

    def create_module(self, spec):
        return None  # default module creation

    def exec_module(self, module):
        module.__file__ = self.filepath
        module.__loader__ = self

        runtime = RustyRuntime()
        with open(self.filepath, "r", encoding="utf-8") as f:
            code = f.read()

        # Execute code in Rusty runtime
        result = runtime.eval(code)
        module.runtime = runtime
        module.__result__ = result

        # Export declared functions and structs to module namespace
        module.eval = runtime.eval
        module.run_file = runtime.run_file

class RustyFinder(MetaPathFinder):
    EXTENSIONS = [".rusty"]

    def find_spec(self, fullname, path, target=None):
        search_paths = path or sys.path
        filename = fullname.split(".")[-1]

        for p in search_paths:
            for ext in self.EXTENSIONS:
                candidate = os.path.join(p, filename + ext)
                if os.path.isfile(candidate):
                    return ModuleSpec(
                        fullname,
                        RustyLoader(candidate),
                        origin=candidate
                    )
        return None

_hook_installed = False

def install_hook():
    """Installs the sys.meta_path import hook allowing Python to import *.rusty modules directly."""
    global _hook_installed
    if not _hook_installed:
        sys.meta_path.insert(0, RustyFinder())
        _hook_installed = True

def uninstall_hook():
    """Uninstalls the Rusty import hook."""
    global _hook_installed
    sys.meta_path = [finder for finder in sys.meta_path if not isinstance(finder, RustyFinder)]
    _hook_installed = False
