output "waf_ruleset_id" {
  value       = cloudflare_ruleset.rusty_waf_custom.id
  description = "Cloudflare Free WAF custom ruleset ID"
}

output "ratelimit_ruleset_id" {
  value       = cloudflare_ruleset.rusty_rate_limit.id
  description = "Cloudflare Free rate-limit ruleset ID"
}

