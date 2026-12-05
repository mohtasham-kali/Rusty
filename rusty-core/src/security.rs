use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Result of inspecting a request or payload through the Rusty firewall.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SecurityDecision {
    Allow,
    RateLimited { retry_after_secs: u64 },
    Blocked { reason: String },
}

#[derive(Debug)]
struct ClientRecord {
    timestamps: VecDeque<Instant>,
    violations: usize,
    auth_failures: VecDeque<Instant>,
    banned_until: Option<Instant>,
}

impl ClientRecord {
    fn new() -> Self {
        Self {
            timestamps: VecDeque::new(),
            violations: 0,
            auth_failures: VecDeque::new(),
            banned_until: None,
        }
    }
}

/// Thread-safe in-memory sliding-window rate limiter and brute-force protector.
pub struct RateLimiter {
    max_requests: usize,
    window: Duration,
    ban_threshold: usize,
    ban_duration: Duration,
    clients: Mutex<HashMap<String, ClientRecord>>,
}

impl RateLimiter {
    pub fn new(max_requests: usize, window_secs: u64, ban_threshold: usize, ban_secs: u64) -> Self {
        Self {
            max_requests: max_requests.max(1),
            window: Duration::from_secs(window_secs.max(1)),
            ban_threshold: ban_threshold.max(1),
            ban_duration: Duration::from_secs(ban_secs.max(1)),
            clients: Mutex::new(HashMap::new()),
        }
    }

    pub fn check_request(&self, client_key: &str) -> SecurityDecision {
        let now = Instant::now();
        let mut clients = self.clients.lock().unwrap();
        let rec = clients
            .entry(client_key.to_string())
            .or_insert_with(ClientRecord::new);

        if let Some(until) = rec.banned_until {
            if now < until {
                let remaining = until.saturating_duration_since(now).as_secs().max(1);
                return SecurityDecision::RateLimited {
                    retry_after_secs: remaining,
                };
            }
            rec.banned_until = None;
            rec.violations = 0;
        }

        while let Some(&front) = rec.timestamps.front() {
            if now.saturating_duration_since(front) >= self.window {
                rec.timestamps.pop_front();
            } else {
                break;
            }
        }

        if rec.timestamps.len() >= self.max_requests {
            rec.violations += 1;
            if rec.violations >= self.ban_threshold {
                rec.banned_until = Some(now + self.ban_duration);
                return SecurityDecision::RateLimited {
                    retry_after_secs: self.ban_duration.as_secs().max(1),
                };
            }
            let retry_after = rec
                .timestamps
                .front()
                .map(|&oldest| {
                    self.window
                        .saturating_sub(now.saturating_duration_since(oldest))
                        .as_secs()
                        .max(1)
                })
                .unwrap_or(1);
            return SecurityDecision::RateLimited {
                retry_after_secs: retry_after,
            };
        }

        rec.timestamps.push_back(now);
        SecurityDecision::Allow
    }

    /// Records a failed authentication attempt and locks out brute-force callers.
    pub fn record_auth_failure(&self, client_key: &str) -> SecurityDecision {
        let now = Instant::now();
        let mut clients = self.clients.lock().unwrap();
        let rec = clients
            .entry(client_key.to_string())
            .or_insert_with(ClientRecord::new);

        if let Some(until) = rec.banned_until {
            if now < until {
                let remaining = until.saturating_duration_since(now).as_secs().max(1);
                return SecurityDecision::RateLimited {
                    retry_after_secs: remaining,
                };
            }
            rec.banned_until = None;
        }

        while let Some(&front) = rec.auth_failures.front() {
            if now.saturating_duration_since(front) >= self.window {
                rec.auth_failures.pop_front();
            } else {
                break;
            }
        }

        rec.auth_failures.push_back(now);
        if rec.auth_failures.len() >= self.ban_threshold {
            rec.banned_until = Some(now + self.ban_duration);
            return SecurityDecision::Blocked {
                reason: "Brute-force protection triggered: too many failed attempts".to_string(),
            };
        }

        SecurityDecision::Allow
    }

    pub fn reset_client(&self, client_key: &str) {
        let mut clients = self.clients.lock().unwrap();
        clients.remove(client_key);
    }
}

/// Decodes common URL percent encodings (`%27`, `%20`, `+`) and normalizes whitespace.
fn normalize_payload(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                let ch = (hi << 4) | lo;
                if ch != 0 {
                    decoded.push(ch);
                }
                i += 3;
                continue;
            }
        } else if bytes[i] == b'+' {
            decoded.push(b' ');
            i += 1;
            continue;
        } else if bytes[i] == 0 {
            i += 1;
            continue;
        }
        decoded.push(bytes[i]);
        i += 1;
    }

    let lossy = String::from_utf8_lossy(&decoded).to_ascii_lowercase();
    let mut normalized = String::with_capacity(lossy.len());
    let mut prev_space = false;
    for ch in lossy.chars() {
        if ch.is_whitespace() {
            if !prev_space {
                normalized.push(' ');
                prev_space = true;
            }
        } else {
            normalized.push(ch);
            prev_space = false;
        }
    }
    normalized
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Inspects a request string/payload for SQL injection, XSS, and path traversal.
pub fn inspect_payload(payload: &str) -> SecurityDecision {
    if payload.contains('\0') || payload.to_ascii_lowercase().contains("%00") {
        return SecurityDecision::Blocked {
            reason: "Null-byte injection detected".to_string(),
        };
    }

    let norm = normalize_payload(payload);

    // 1. SQL Injection detection
    const SQLI_PATTERNS: &[&str] = &[
        "' or 1=1",
        "' or '1'='1",
        "\" or 1=1",
        "\" or \"1\"=\"1",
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
    ];

    for pat in SQLI_PATTERNS {
        if norm.contains(pat) {
            return SecurityDecision::Blocked {
                reason: format!("SQL injection pattern detected: {}", pat.trim()),
            };
        }
    }

    // Quote + SQL comment sequences (e.g. `1' --`, `';--`, `1'/*`)
    if norm.contains("'--")
        || norm.contains("' --")
        || norm.contains("';--")
        || norm.contains("\"--")
        || norm.contains("\" --")
        || norm.contains("'/*")
    {
        return SecurityDecision::Blocked {
            reason: "SQL comment injection detected".to_string(),
        };
    }

    // 2. XSS detection
    const XSS_PATTERNS: &[&str] = &["<script", "</script", "javascript:", "onerror=", "onload="];
    for pat in XSS_PATTERNS {
        if norm.contains(pat) {
            return SecurityDecision::Blocked {
                reason: format!("XSS payload detected: {}", pat),
            };
        }
    }

    // 3. Path Traversal detection
    if norm.contains("../") || norm.contains("..\\") || norm.contains("/etc/passwd") {
        return SecurityDecision::Blocked {
            reason: "Path traversal attempt detected".to_string(),
        };
    }

    SecurityDecision::Allow
}

static GLOBAL_RATE_LIMITER: OnceLock<RateLimiter> = OnceLock::new();

pub fn global_rate_limiter() -> &'static RateLimiter {
    GLOBAL_RATE_LIMITER.get_or_init(|| RateLimiter::new(60, 60, 5, 300))
}

/// Inspects both rate limit and payload safety using the global firewall state.
pub fn firewall_check(client_ip: &str, payload: &str) -> SecurityDecision {
    match global_rate_limiter().check_request(client_ip) {
        SecurityDecision::Allow => inspect_payload(payload),
        limited => limited,
    }
}
