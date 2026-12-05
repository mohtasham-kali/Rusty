"""
Rusty-Py Bridge
Allows Python frameworks (FastAPI, Flask, Django) to import .rusty modules directly,
evaluate Rusty hybrid code, and protect endpoints with the Rusty WAF & rate limiter.
"""

from .firewall import FirewallDecision, FirewallEngine, RustyFirewallMiddleware, inspect_payload
from .importer import RustyFinder, RustyLoader, install_hook, uninstall_hook
from .runtime import RustyRuntime

__all__ = [
    "install_hook",
    "uninstall_hook",
    "RustyFinder",
    "RustyLoader",
    "RustyRuntime",
    "FirewallEngine",
    "FirewallDecision",
    "RustyFirewallMiddleware",
    "inspect_payload",
]
