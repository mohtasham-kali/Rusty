variable "environment" {
  type        = string
  default     = "production"
  description = "Deployment environment name"
}

variable "rate_limit_max_requests" {
  type        = number
  default     = 60
  description = "Maximum requests per client IP within the sliding window"
}

variable "rate_limit_window_seconds" {
  type        = number
  default     = 60
  description = "Sliding window length in seconds"
}

variable "auth_max_failures" {
  type        = number
  default     = 5
  description = "Failed auth attempts before temporary brute-force IP ban"
}

variable "ban_seconds" {
  type        = number
  default     = 300
  description = "Temporary IP ban duration in seconds"
}
