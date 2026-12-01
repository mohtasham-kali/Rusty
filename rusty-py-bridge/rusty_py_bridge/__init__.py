"""
Rusty-Py Bridge
Allows Python frameworks (FastAPI, Flask, Django) to import .rusty modules directly
and evaluate Rusty hybrid code with zero overhead.
"""

from .importer import install_hook, uninstall_hook, RustyFinder, RustyLoader
from .runtime import RustyRuntime

__all__ = ["install_hook", "uninstall_hook", "RustyFinder", "RustyLoader", "RustyRuntime"]

