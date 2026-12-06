# Free & Open-Source DevSecOps Stack

Every security, compliance, and infrastructure layer in Rusty runs on **100% free / open-source tools**.

---

## 1. CI/CD DevSecOps Pipeline (`.github/workflows/devsecops.yml`)

| Layer | Tools | Purpose |
| :--- | :--- | :--- |
| **SAST** | **CodeQL** & **Semgrep OSS** | Static code analysis across Rust, Python, JS/TS, Dockerfile, Kubernetes, and Terraform |
| **Vulnerability & SBOM** | **Trivy** (`fs` + `config` + CycloneDX) | Scans dependencies, IaC misconfigurations, secrets, and generates `sbom.cdx.json` |
| **Dependency Audit** | `cargo audit`, `pip-audit`, `npm audit` | Checks `Cargo.lock`, Python packages, and `prettier-plugin-rustylang` |
| **Secret Scanning** | **Gitleaks** & **TruffleHog OSS** | Prevents leaked API keys/tokens across git history |
| **DAST** | **OWASP ZAP** & **Nuclei** + live curl probes | Dynamically scans a running FastAPI + `RustyFirewallMiddleware` instance (`403` SQLi / `429` burst) |
| **Release Signing** | **Sigstore Cosign** (keyless OIDC) | Signs every release archive & `.vsix` in `.github/workflows/release.yml` (`.sigstore.json`) |

Verify any downloaded release artifact with Cosign:

```bash
cosign verify-blob rusty-x86_64-unknown-linux-gnu.tar.gz \
  --bundle rusty-x86_64-unknown-linux-gnu.tar.gz.sigstore.json \
  --certificate-identity "https://github.com/mohtasham-kali/Rusty/.github/workflows/release.yml@refs/tags/v0.1.0" \
  --certificate-oidc-issuer "https://token.actions.githubusercontent.com"
```

---

## 2. Application & Infrastructure Defense-in-Depth

### Layer 1 — HCP Terraform & Cloud Edge WAF (`deploy/terraform/`)
Manage Rusty's firewall policy state in HCP Terraform (`deploy/terraform/`):

```bash
cd deploy/terraform
terraform login
terraform init
terraform apply
```

When attaching a Cloudflare Free Plan domain, configure edge WAF + rate limiting via `deploy/terraform/cloudflare/`:

```bash
cd deploy/terraform/cloudflare
export CLOUDFLARE_API_TOKEN="your-token"
export TF_VAR_cloudflare_zone_id="your-zone-id"
terraform init && terraform apply
```

### Layer 2 — Server-Level Network Firewall (`deploy/server/setup-firewall.sh`)
Hardens Linux hosts with **UFW** (default-deny incoming, rate-limited SSH, HTTP/HTTPS only) + **CrowdSec** collaborative IPS (`crowdsec-firewall-bouncer-iptables`):

```bash
sudo bash deploy/server/setup-firewall.sh
```

### Layer 3 — Self-Hosted WAF & Containers (`Dockerfile`, `deploy/docker/`)
Run Rusty behind **BunkerWeb** (open-source ModSecurity/CRS WAF + bad-behavior auto-ban) — or swap in **Chaitin SafeLine**:

```bash
docker compose -f deploy/docker/docker-compose.yml up -d --build
```

### Layer 4 — Kubernetes Zero-Trust (`deploy/k8s/`)
Deploys under a `restricted` Pod Security Standard namespace (`namespace.yaml`), non-root read-only rootfs (`deployment.yaml`), NGINX ingress rate limits (`ingress.yaml`), and zero-trust `NetworkPolicy` (`networkpolicy.yaml`).

### Layer 5 — In-Process App Firewall (`rusty-core` & `rusty_py_bridge`)
- Native Rust [`security.rs`](../rusty-core/src/security.rs) (`RateLimiter`, `inspect_payload`, `firewall_check`, `rate_limit`)
- FastAPI / ASGI [`RustyFirewallMiddleware`](../rusty-py-bridge/rusty_py_bridge/firewall.py) (`403` SQLi/XSS/traversal, `429` rate limit + brute-force lockout, security response headers)

