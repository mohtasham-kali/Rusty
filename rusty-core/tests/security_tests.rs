use rusty_core::{
    execute_source, inspect_payload, RateLimiter, RustyRuntime, RustyValue, SecurityDecision,
};

#[test]
fn test_sqli_and_xss_payloads_blocked() {
    let malicious = [
        "' OR 1=1 --",
        "admin' OR '1'='1",
        "%27%20union%20select%20username,password%20from%20users",
        "1; DROP TABLE users;--",
        "1' AND pg_sleep(5)--",
        "<script>alert(1)</script>",
        "../../etc/passwd",
        "test\0bypass",
    ];

    for payload in malicious {
        let decision = inspect_payload(payload);
        assert!(
            matches!(decision, SecurityDecision::Blocked { .. }),
            "Expected payload to be blocked: {}",
            payload
        );
    }
}

#[test]
fn test_legitimate_payloads_allowed() {
    let clean = [
        "hello world",
        "user_id=42&limit=100",
        "alice@example.com",
        "{\"status\": \"ok\", \"count\": 25}",
    ];

    for payload in clean {
        assert_eq!(
            inspect_payload(payload),
            SecurityDecision::Allow,
            "False positive on clean payload: {}",
            payload
        );
    }
}

#[test]
fn test_rate_limiter_and_bruteforce_ban() {
    let limiter = RateLimiter::new(3, 60, 2, 120);
    let ip = "198.51.100.10";

    assert_eq!(limiter.check_request(ip), SecurityDecision::Allow);
    assert_eq!(limiter.check_request(ip), SecurityDecision::Allow);
    assert_eq!(limiter.check_request(ip), SecurityDecision::Allow);

    // 4th request exceeds max_requests=3
    assert!(matches!(
        limiter.check_request(ip),
        SecurityDecision::RateLimited { .. }
    ));

    // Auth brute-force lockout after 2 failures
    let attacker = "198.51.100.99";
    assert_eq!(
        limiter.record_auth_failure(attacker),
        SecurityDecision::Allow
    );
    assert!(matches!(
        limiter.record_auth_failure(attacker),
        SecurityDecision::Blocked { .. }
    ));
    // Subsequent requests are blocked/rate-limited during ban
    assert!(matches!(
        limiter.check_request(attacker),
        SecurityDecision::RateLimited { .. }
    ));
}

#[test]
fn test_rusty_script_firewall_builtins() {
    let source = r#"
def handle_req(ip: str, q: str) -> bool {
    if not rate_limit(ip, 2, 60) {
        return false
    }
    return firewall_check(ip, q)
}

async def main() {
    let ok1 = handle_req("10.0.0.5", "search=rusty")
    let sqli = handle_req("10.0.0.5", "' OR 1=1 --")
    let over_limit = handle_req("10.0.0.5", "search=again")
    assert(ok1 == true, "first clean request should pass")
    assert(sqli == false, "SQL injection must be blocked")
    assert(over_limit == false, "3rd request should hit rate limit=2")
    return true
}
"#;
    let mut rt = RustyRuntime::new();
    let res = execute_source(source, &mut rt, false).expect("firewall builtin test failed");
    assert_eq!(res, RustyValue::Bool(true));
}
