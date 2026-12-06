terraform {
  required_version = ">= 1.17.3"

  required_providers {
    cloudflare = {
      source  = "cloudflare/cloudflare"
      version = "~> 4.0"
    }
  }
}

provider "cloudflare" {}

# Hardened TLS & DDoS defaults included on Cloudflare Free Plan
resource "cloudflare_zone_settings_override" "rusty_security" {
  zone_id = var.cloudflare_zone_id

  settings {
    always_use_https         = "on"
    automatic_https_rewrites = "on"
    min_tls_version          = "1.2"
    ssl                      = "strict"
    security_level           = "high"
    browser_check            = "on"
  }
}

# Cloudflare Free Custom WAF Rule (up to 5 free rules)
resource "cloudflare_ruleset" "rusty_waf_custom" {
  zone_id     = var.cloudflare_zone_id
  name        = "Rusty Free WAF Rules"
  description = "Blocks SQLi, XSS, and path traversal payloads at the Cloudflare edge"
  kind        = "zone"
  phase       = "http_request_firewall_custom"

  rules {
    action = "block"
    expression = join(" or ", [
      "(lower(http.request.uri.query) contains \"union select\")",
      "(lower(http.request.uri.query) contains \"' or 1=1\")",
      "(lower(http.request.uri.query) contains \"drop table\")",
      "(lower(http.request.uri.query) contains \"<script\")",
      "(lower(http.request.uri.path) contains \"../\")",
      "(lower(http.request.uri.path) contains \"/etc/passwd\")"
    ])
    description = "Block SQLi, XSS, and Path Traversal"
    enabled     = true
  }
}

# Cloudflare Free Rate Limiting Rule (1 free rule per zone)
resource "cloudflare_ruleset" "rusty_rate_limit" {
  zone_id     = var.cloudflare_zone_id
  name        = "Rusty Free Edge Rate Limiting"
  description = "Mitigates brute-force and volumetric abuse on API/auth paths"
  kind        = "zone"
  phase       = "http_ratelimit"

  rules {
    action      = "block"
    expression  = "(http.request.uri.path matches \"^/(login|auth|token|compute)\")"
    description = "Limit burst requests to 30 per 10 seconds per IP"
    enabled     = true

    ratelimit {
      characteristics     = ["cf.colo.id", "ip.src"]
      period              = 10
      requests_per_period = 30
      mitigation_timeout  = 10
    }
  }
}

