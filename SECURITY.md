# Security Policy

Repository: https://github.com/mohtasham-kali/Rusty

## Supported Versions

| Version | Supported |
| :--- | :--- |
| `0.1.x` | Yes |

## Built-in Application Security

Rusty includes a zero-dependency Web Application Firewall (WAF) and sliding-window rate limiter across both native Rust (`rusty-core`) and FastAPI/ASGI (`rusty_py_bridge`):

- **Rate Limiting & Brute-Force Lockout**: Per-IP sliding-window request throttling and automatic temporary bans after repeated failed authentication (`401`/`403`) or rate violations (`429 Too Many Requests` + `Retry-After`).
- **SQL Injection (SQLi), XSS & Path Traversal Filtering**: Normalizes URL-encoded/null-byte payloads and blocks tautology bypasses (`' OR 1=1`), `UNION SELECT`, stacked queries (`; DROP TABLE`), sleep/benchmark payloads, `<script>` XSS, and `../` traversal (`403 Forbidden`).
- **Automated Free DevSecOps**: Every push, pull request, and weekly schedule runs CodeQL SAST (`rust`, `python`, `javascript-typescript`), RustSec `Cargo.lock` auditing, `npm audit`, TruffleHog secret scanning, and firewall regression tests.

## Reporting a Vulnerability

Please **do not** open public GitHub issues for undisclosed security vulnerabilities.

1. Use **GitHub Security Advisories** (**Security -> Advisories -> Report a vulnerability**) on `mohtasham-kali/Rusty`.
2. Include steps to reproduce, affected version/component, and potential impact.
3. You can expect an acknowledgment within 48 hours and coordinated remediation before public disclosure.

