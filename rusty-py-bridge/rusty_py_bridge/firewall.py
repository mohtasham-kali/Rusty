import json
import re
import time
from collections import deque
from dataclasses import dataclass, field
from typing import Any, Callable, Deque, Dict, Iterable, List, Optional, Tuple
from urllib.parse import unquote_plus


@dataclass
class FirewallDecision:
    allowed: bool
    status_code: int = 200
    reason: str = "ok"
    retry_after: int = 0


_SQLI_SUBSTRINGS = (
    "' or 1=1",
    "' or '1'='1",
    '" or 1=1',
    '" or "1"="1',
    "or 1=1--",
    "' or true--",
    "admin'--",
    "union select ",
    "union all select ",
    "; drop table",
    "; delete from",
    "; insert into",
    "; update ",
    "; alter table",
    "; truncate ",
    "waitfor delay",
    "pg_sleep(",
    "benchmark(",
    "sleep(",
    "xp_cmdshell",
    "information_schema",
    "load_file(",
    "into outfile",
    "into dumpfile",
    "extractvalue(",
    "updatexml(",
    "'--",
    "' --",
    "';--",
    '"--',
    '" --',
    "'/*",
)

_XSS_SUBSTRINGS = (
    "<script",
    "</script",
    "javascript:",
    "onerror=",
    "onload=",
)

_TRAVERSAL_SUBSTRINGS = (
    "../",
    "..\\",
    "/etc/passwd",
)


def normalize_payload(raw: str) -> str:
    decoded = unquote_plus(raw.replace("\x00", "")).lower()
    return re.sub(r"\s+", " ", decoded)


def inspect_payload(payload: str) -> Optional[str]:
    """Returns a block reason if SQLi, XSS, null-byte, or path traversal is detected."""
    if not payload:
        return None
    if "\x00" in payload or "%00" in payload.lower():
        return "Null-byte injection detected"

    norm = normalize_payload(payload)
    for pat in _SQLI_SUBSTRINGS:
        if pat in norm:
            return f"SQL injection pattern detected: {pat.strip()}"
    for pat in _XSS_SUBSTRINGS:
        if pat in norm:
            return f"XSS payload detected: {pat}"
    for pat in _TRAVERSAL_SUBSTRINGS:
        if pat in norm:
            return "Path traversal attempt detected"
    return None


@dataclass
class _ClientState:
    requests: Deque[float] = field(default_factory=deque)
    auth_failures: Deque[float] = field(default_factory=deque)
    violations: int = 0
    banned_until: float = 0.0


class FirewallEngine:
    """In-memory sliding-window rate limiter, brute-force blocker, and WAF."""

    def __init__(
        self,
        max_requests: int = 60,
        window_seconds: int = 60,
        auth_max_failures: int = 5,
        ban_seconds: int = 300,
    ):
        self.max_requests = max(1, max_requests)
        self.window_seconds = max(1, window_seconds)
        self.auth_max_failures = max(1, auth_max_failures)
        self.ban_seconds = max(1, ban_seconds)
        self._clients: Dict[str, _ClientState] = {}

    def check_rate_limit(self, client_ip: str, now: Optional[float] = None) -> FirewallDecision:
        ts = time.monotonic() if now is None else now
        state = self._clients.setdefault(client_ip, _ClientState())

        if state.banned_until > ts:
            retry_after = max(1, int(state.banned_until - ts))
            return FirewallDecision(
                allowed=False,
                status_code=429,
                reason="Client temporarily banned due to repeated abuse",
                retry_after=retry_after,
            )

        cutoff = ts - self.window_seconds
        while state.requests and state.requests[0] <= cutoff:
            state.requests.popleft()

        if len(state.requests) >= self.max_requests:
            state.violations += 1
            if state.violations >= self.auth_max_failures:
                state.banned_until = ts + self.ban_seconds
                return FirewallDecision(
                    allowed=False,
                    status_code=429,
                    reason="Rate limit exceeded; temporary IP ban activated",
                    retry_after=self.ban_seconds,
                )
            retry_after = max(1, int(self.window_seconds - (ts - state.requests[0])))
            return FirewallDecision(
                allowed=False,
                status_code=429,
                reason="Rate limit exceeded",
                retry_after=retry_after,
            )

        state.requests.append(ts)
        return FirewallDecision(allowed=True)

    def record_auth_failure(self, client_ip: str, now: Optional[float] = None) -> FirewallDecision:
        ts = time.monotonic() if now is None else now
        state = self._clients.setdefault(client_ip, _ClientState())
        cutoff = ts - self.window_seconds
        while state.auth_failures and state.auth_failures[0] <= cutoff:
            state.auth_failures.popleft()

        state.auth_failures.append(ts)
        if len(state.auth_failures) >= self.auth_max_failures:
            state.banned_until = ts + self.ban_seconds
            return FirewallDecision(
                allowed=False,
                status_code=429,
                reason="Brute-force lockout: too many failed login/auth attempts",
                retry_after=self.ban_seconds,
            )
        return FirewallDecision(allowed=True)

    def inspect_request(
        self,
        client_ip: str,
        path: str = "/",
        query_string: str = "",
        body_text: str = "",
        headers: Optional[Iterable[Tuple[str, str]]] = None,
        now: Optional[float] = None,
    ) -> FirewallDecision:
        rl = self.check_rate_limit(client_ip, now=now)
        if not rl.allowed:
            return rl

        for target in (path, query_string, body_text):
            reason = inspect_payload(target)
            if reason:
                return FirewallDecision(allowed=False, status_code=403, reason=reason)

        if headers:
            for name, value in headers:
                if name.lower() in ("user-agent", "referer", "x-forwarded-host", "host"):
                    reason = inspect_payload(value)
                    if reason:
                        return FirewallDecision(allowed=False, status_code=403, reason=reason)

        return FirewallDecision(allowed=True)


_SECURITY_HEADERS: List[Tuple[bytes, bytes]] = [
    (b"x-content-type-options", b"nosniff"),
    (b"x-frame-options", b"DENY"),
    (b"referrer-policy", b"strict-origin-when-cross-origin"),
    (b"permissions-policy", b"geolocation=(), microphone=(), camera=()"),
    (b"x-xss-protection", b"1; mode=block"),
]


class RustyFirewallMiddleware:
    """Zero-dependency ASGI 3.0 WAF + rate limiter for FastAPI / Starlette."""

    def __init__(
        self,
        app: Any,
        max_requests: int = 60,
        window_seconds: int = 60,
        auth_max_failures: int = 5,
        ban_seconds: int = 300,
        trust_proxy: bool = False,
        auth_paths: Tuple[str, ...] = ("/login", "/auth", "/token"),
    ):
        self.app = app
        self.trust_proxy = trust_proxy
        self.auth_paths = auth_paths
        self.engine = FirewallEngine(
            max_requests=max_requests,
            window_seconds=window_seconds,
            auth_max_failures=auth_max_failures,
            ban_seconds=ban_seconds,
        )

    def _extract_client_ip(self, scope: Dict[str, Any]) -> str:
        if self.trust_proxy:
            for k, v in scope.get("headers", []):
                if k.lower() == b"x-forwarded-for":
                    return v.decode("latin1").split(",")[0].strip()
        client = scope.get("client")
        if client and len(client) >= 1:
            return str(client[0])
        return "unknown"

    async def _send_json_error(
        self, send: Callable[..., Any], status: int, detail: str, retry_after: int = 0
    ) -> None:
        payload = json.dumps({"error": "Blocked by Rusty Firewall", "detail": detail}).encode("utf-8")
        headers: List[Tuple[bytes, bytes]] = [
            (b"content-type", b"application/json"),
            (b"content-length", str(len(payload)).encode("ascii")),
            *_SECURITY_HEADERS,
        ]
        if retry_after > 0:
            headers.append((b"retry-after", str(retry_after).encode("ascii")))

        await send({"type": "http.response.start", "status": status, "headers": headers})
        await send({"type": "http.response.body", "body": payload})

    async def __call__(self, scope: Dict[str, Any], receive: Callable[..., Any], send: Callable[..., Any]) -> None:
        if scope.get("type") != "http":
            await self.app(scope, receive, send)
            return

        client_ip = self._extract_client_ip(scope)
        path = scope.get("path", "/")
        raw_query = scope.get("query_string", b"")
        query_str = raw_query.decode("utf-8", errors="ignore")
        headers = [
            (k.decode("latin1"), v.decode("latin1"))
            for k, v in scope.get("headers", [])
        ]

        # Buffer request body for inspection and replay downstream
        body_chunks: List[bytes] = []
        body_messages: List[Dict[str, Any]] = []
        more_body = True
        if scope.get("method", "GET").upper() in ("POST", "PUT", "PATCH", "DELETE"):
            while more_body:
                message = await receive()
                body_messages.append(message)
                chunk = message.get("body", b"")
                if chunk:
                    body_chunks.append(chunk)
                more_body = message.get("more_body", False)
                if sum(len(c) for c in body_chunks) > 1_048_576:
                    break

        body_text = b"".join(body_chunks).decode("utf-8", errors="ignore")
        decision = self.engine.inspect_request(
            client_ip=client_ip,
            path=path,
            query_string=query_str,
            body_text=body_text,
            headers=headers,
        )
        if not decision.allowed:
            await self._send_json_error(send, decision.status_code, decision.reason, decision.retry_after)
            return

        msg_iter = iter(body_messages)

        async def replay_receive() -> Dict[str, Any]:
            try:
                return next(msg_iter)
            except StopIteration:
                return await receive()

        is_auth_route = any(path.startswith(p) for p in self.auth_paths)

        async def wrapped_send(message: Dict[str, Any]) -> None:
            if message.get("type") == "http.response.start":
                status = message.get("status", 200)
                if is_auth_route and status in (401, 403):
                    self.engine.record_auth_failure(client_ip)
                resp_headers = list(message.get("headers", []))
                existing = {k.lower() for k, _ in resp_headers}
                for hk, hv in _SECURITY_HEADERS:
                    if hk not in existing:
                        resp_headers.append((hk, hv))
                message = {**message, "headers": resp_headers}
            await send(message)

        await self.app(scope, replay_receive if body_messages else receive, wrapped_send)

