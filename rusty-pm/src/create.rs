use crate::manifest::Manifest;
use std::fs;
use std::path::Path;

pub struct TemplateScaffolder;

impl TemplateScaffolder {
    pub fn scaffold(
        name: &str,
        template: &str,
        target_dir: impl AsRef<Path>,
    ) -> anyhow::Result<()> {
        let root = target_dir.as_ref().join(name);
        fs::create_dir_all(&root)?;
        fs::create_dir_all(root.join("src"))?;

        match template {
            "fastapi" => Self::scaffold_fastapi(name, &root)?,
            "react-electron" => Self::scaffold_react_electron(name, &root)?,
            _ => anyhow::bail!(
                "Unknown template '{}'. Available: 'fastapi', 'react-electron'",
                template
            ),
        }

        println!(
            "✔ Successfully scaffolded project '{}' with template '{}' at {}",
            name,
            template,
            root.display()
        );
        println!("\nNext steps:");
        println!("  cd {}", name);
        println!("  rusty-pm install");
        println!("  rusty-pm dev");
        Ok(())
    }

    fn scaffold_fastapi(name: &str, root: &Path) -> anyhow::Result<()> {
        let mut manifest = Manifest::new(name);
        manifest.dependencies.python.insert(
            "fastapi".to_string(),
            toml::Value::String(">=0.110.0".to_string()),
        );
        manifest.dependencies.python.insert(
            "uvicorn".to_string(),
            toml::Value::String(">=0.28.0".to_string()),
        );
        manifest.dependencies.python.insert(
            "numpy".to_string(),
            toml::Value::String(">=1.26.0".to_string()),
        );
        manifest
            .dependencies
            .rust
            .insert("tokio".to_string(), toml::Value::String("1.0".to_string()));
        manifest
            .dependencies
            .rust
            .insert("serde".to_string(), toml::Value::String("1.0".to_string()));
        manifest.save_to_file(root.join("rusty.toml"))?;

        // Write src/main.rusty
        let main_rusty = r#"// Rusty + FastAPI Hybrid Microservice
py import math

struct ComputeStats {
    total_primes: int,
    sqrt_total: float,
    status: str,
}

// Pure Rust compute with zero GIL overhead
def sieve_primes(limit: int) -> int {
    let mut count = 0
    let mut n = 2
    while n <= limit {
        let mut is_prime = true
        let mut d = 2
        while d * d <= n {
            if n % d == 0 {
                is_prime = false
                break
            }
            d = d + 1
        }
        if is_prime {
            count = count + 1
        }
        n = n + 1
    }
    return count
}

async def handle_compute(limit: int) -> ComputeStats {
    let total = sieve_primes(limit)
    let sqrt_val = py math.sqrt(total)
    print("Calculated", total, "primes up to", limit, "Sqrt:", sqrt_val)

    return ComputeStats {
        total_primes: total,
        sqrt_total: sqrt_val,
        status: "complete",
    }
}

async def main() {
    print("Starting Rusty + FastAPI Hybrid Service...")
    let stats = await handle_compute(5000)
    print("Computation finished with status:", stats.status)
}
"#;
        fs::write(root.join("src").join("main.rusty"), main_rusty)?;

        // Write server.py (FastAPI entry point)
        let server_py = r#"# FastAPI Server integrating Rusty compute backend
from fastapi import FastAPI
import uvicorn

try:
    import rusty_py_bridge
    from rusty_py_bridge import RustyFirewallMiddleware
    rusty_py_bridge.install_hook()
    rt = rusty_py_bridge.RustyRuntime()
except Exception:
    RustyFirewallMiddleware = None
    rt = None

app = FastAPI(title="Rusty Hybrid FastAPI Service")
if RustyFirewallMiddleware is not None:
    app.add_middleware(
        RustyFirewallMiddleware,
        max_requests=60,
        window_seconds=60,
        auth_max_failures=5,
        ban_seconds=300,
    )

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
"#;
        fs::write(root.join("server.py"), server_py)?;

        // Write .gitignore
        fs::write(
            root.join(".gitignore"),
            ".rusty/\n__pycache__/\n*.pyc\n*.rcache\n",
        )?;

        Ok(())
    }

    fn scaffold_react_electron(name: &str, root: &Path) -> anyhow::Result<()> {
        let mut manifest = Manifest::new(name);
        manifest
            .dependencies
            .rust
            .insert("tokio".to_string(), toml::Value::String("1.0".to_string()));
        manifest
            .dependencies
            .rust
            .insert("serde".to_string(), toml::Value::String("1.0".to_string()));
        manifest.save_to_file(root.join("rusty.toml"))?;

        // Write package.json for Electron & React
        let pkg_json = serde_json::json!({
            "name": name,
            "version": "0.1.0",
            "private": true,
            "main": "electron/main.js",
            "scripts": {
                "start": "rusty-pm dev & electron .",
                "build": "rusty-pm build && react-scripts build",
                "rusty:install": "rusty-pm install"
            },
            "devDependencies": {
                "electron": "^29.0.0"
            }
        });
        fs::write(
            root.join("package.json"),
            serde_json::to_string_pretty(&pkg_json)?,
        )?;

        // Write src/main.rusty
        let main_rusty = r#"// Rusty Desktop Backend for React / Electron
struct AppStatus {
    app_name: str,
    ready: bool,
    active_threads: int,
}

def get_status() -> AppStatus {
    return AppStatus {
        app_name: "Rusty Desktop",
        ready: true,
        active_threads: 1,
    }
}

async def main() {
    print("Rusty Electron Native Backend started cooperatively on 1 thread.")
    let st = get_status()
    print("App:", st.app_name, "Ready:", st.ready)
}
"#;
        fs::write(root.join("src").join("main.rusty"), main_rusty)?;

        // Write electron/main.js
        fs::create_dir_all(root.join("electron"))?;
        let electron_main = r#"const { app, BrowserWindow } = require('electron');
const path = require('path');

function createWindow() {
    const win = new BrowserWindow({
        width: 1000,
        height: 700,
        webPreferences: {
            nodeIntegration: true,
            contextIsolation: false
        }
    });

    win.loadURL('data:text/html,<h2>Rusty + React + Electron Hybrid Application</h2><p>Backend powered by Rusty native runtime.</p>');
}

app.whenReady().then(createWindow);
"#;
        fs::write(root.join("electron").join("main.js"), electron_main)?;
        fs::write(root.join(".gitignore"), ".rusty/\nnode_modules/\ndist/\n")?;

        Ok(())
    }
}
