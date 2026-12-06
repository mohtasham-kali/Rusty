terraform {
  required_version = ">= 1.17.3"

  cloud {
    organization = "TechProgression_Official"

    workspaces {
      name = "TechProgression_Official_workspace_1"
    }
  }
}

# Core Rusty application firewall & rate-limiter policy state managed in HCP Terraform
resource "terraform_data" "rusty_firewall_policy" {
  input = {
    environment        = var.environment
    waf_enabled        = true
    sqli_protection    = true
    xss_protection     = true
    traversal_block    = true
    max_requests       = var.rate_limit_max_requests
    window_seconds     = var.rate_limit_window_seconds
    auth_max_failures  = var.auth_max_failures
    ban_seconds        = var.ban_seconds
    cloudflare_enabled = false
  }
}
