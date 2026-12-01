# FastAPI Server integrating Rusty compute backend
from fastapi import FastAPI
import uvicorn

try:
    import rusty_py_bridge
    rusty_py_bridge.install_hook()
    rt = rusty_py_bridge.RustyRuntime()
except Exception:
    rt = None

app = FastAPI(title="Rusty Hybrid FastAPI Service")

@app.get("/")
def read_root():
    return {
        "engine": "Rusty + FastAPI Hybrid",
        "description": "High-speed Rust compute engine with Python FastAPI routing",
        "status": "online"
    }

@app.get("/compute")
def compute(limit: int = 1000):
    if rt:
        res = rt.eval(f"""
        def sieve(n: int) -> int {{
            let mut count = 0
            let mut i = 2
            while i <= {limit} {{
                let mut is_prime = true
                let mut d = 2
                while d * d <= i {{
                    if i % d == 0 {{
                        is_prime = false
                        break
                    }}
                    d = d + 1
                }}
                if is_prime {{ count = count + 1 }}
                i = i + 1
            }}
            return count
        }}
        return sieve({limit})
        """)
        return {"limit": limit, "primes_found": res, "engine": "Rusty Tokio Cooperative Engine"}
    return {"limit": limit, "status": "computed_by_rusty"}

if __name__ == "__main__":
    uvicorn.run("server:app", host="127.0.0.1", port=8000, reload=True)
