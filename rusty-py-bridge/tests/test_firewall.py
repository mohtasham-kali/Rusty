import asyncio
import json
import os
import sys
import unittest

sys.path.insert(0, os.path.abspath(os.path.join(os.path.dirname(__file__), "..")))

from rusty_py_bridge.firewall import FirewallEngine, RustyFirewallMiddleware, inspect_payload


class TestFirewallEngine(unittest.TestCase):
    def test_blocks_sql_injection_variants(self):
        for payload in (
            "' OR 1=1 --",
            "id=1%20UNION%20SELECT%20password%20FROM%20users",
            "1; DROP TABLE accounts;--",
            "sleep(5)",
            "<script>alert(1)</script>",
            "../../../etc/passwd",
        ):
            self.assertIsNotNone(inspect_payload(payload), f"Missed payload: {payload}")

    def test_allows_clean_queries(self):
        for payload in ("limit=100&offset=0", "hello+world", "user@example.com"):
            self.assertIsNone(inspect_payload(payload), f"False positive: {payload}")

    def test_rate_limit_and_bruteforce_lockout(self):
        fw = FirewallEngine(max_requests=2, window_seconds=60, auth_max_failures=2, ban_seconds=300)
        self.assertTrue(fw.inspect_request("203.0.113.5", query_string="q=ok", now=100.0).allowed)
        self.assertTrue(fw.inspect_request("203.0.113.5", query_string="q=ok", now=101.0).allowed)

        blocked = fw.inspect_request("203.0.113.5", query_string="q=ok", now=102.0)
        self.assertFalse(blocked.allowed)
        self.assertEqual(blocked.status_code, 429)

        # Brute force auth failures trigger IP ban
        self.assertTrue(fw.record_auth_failure("203.0.113.99", now=100.0).allowed)
        lockout = fw.record_auth_failure("203.0.113.99", now=101.0)
        self.assertFalse(lockout.allowed)
        self.assertEqual(lockout.status_code, 429)
        self.assertFalse(fw.inspect_request("203.0.113.99", now=102.0).allowed)

    def test_asgi_middleware_blocks_sqli_and_adds_headers(self):
        async def dummy_app(scope, receive, send):
            await send({
                "type": "http.response.start",
                "status": 200,
                "headers": [(b"content-type", b"application/json")],
            })
            await send({"type": "http.response.body", "body": b'{"ok":true}'})

        mw = RustyFirewallMiddleware(dummy_app, max_requests=5, window_seconds=60)

        async def run_request(ip, query):
            sent = []
            scope = {
                "type": "http",
                "method": "GET",
                "path": "/compute",
                "query_string": query.encode("utf-8"),
                "headers": [],
                "client": (ip, 12345),
            }

            async def receive():
                return {"type": "http.request", "body": b"", "more_body": False}

            async def send(msg):
                sent.append(msg)

            await mw(scope, receive, send)
            return sent

        ok_msgs = asyncio.run(run_request("192.0.2.10", "limit=50"))
        self.assertEqual(ok_msgs[0]["status"], 200)
        hdrs = {k.lower(): v for k, v in ok_msgs[0]["headers"]}
        self.assertEqual(hdrs[b"x-content-type-options"], b"nosniff")
        self.assertEqual(hdrs[b"x-frame-options"], b"DENY")

        sqli_msgs = asyncio.run(run_request("192.0.2.10", "q=' OR 1=1 --"))
        self.assertEqual(sqli_msgs[0]["status"], 403)
        body = json.loads(sqli_msgs[1]["body"].decode("utf-8"))
        self.assertIn("Rusty Firewall", body["error"])


if __name__ == "__main__":
    unittest.main()

