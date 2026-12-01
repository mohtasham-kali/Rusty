use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct EnvironmentManager {
    root_dir: PathBuf,
}

impl EnvironmentManager {
    pub fn new(root_dir: impl AsRef<Path>) -> Self {
        Self {
            root_dir: root_dir.as_ref().to_path_buf(),
        }
    }

    pub fn rusty_dir(&self) -> PathBuf {
        self.root_dir.join(".rusty")
    }

    pub fn venv_dir(&self) -> PathBuf {
        self.rusty_dir().join("venv")
    }

    pub fn target_dir(&self) -> PathBuf {
        self.rusty_dir().join("target")
    }

    pub fn cache_dir(&self) -> PathBuf {
        self.rusty_dir().join("cache")
    }

    pub fn ensure_directories(&self) -> anyhow::Result<()> {
        fs::create_dir_all(self.rusty_dir())?;
        fs::create_dir_all(self.target_dir())?;
        fs::create_dir_all(self.cache_dir())?;
        Ok(())
    }

    /// Checks if `.rusty/venv` exists; if not, creates it using `python3 -m venv` or `uv venv`.
    pub fn ensure_venv(&self) -> anyhow::Result<PathBuf> {
        let venv = self.venv_dir();
        if venv.join("bin").join("python").exists() || venv.join("bin").join("python3").exists() {
            return Ok(venv);
        }

        self.ensure_directories()?;
        println!(
            "⚙ Creating isolated virtual environment in {}...",
            venv.display()
        );

        // Try `python3 -m venv --system-site-packages` first for reliable offline/online isolation
        let py_status = Command::new("python3")
            .args(["-m", "venv", "--system-site-packages"])
            .arg(&venv)
            .status();

        if py_status.map(|s| s.success()).unwrap_or(false) {
            println!("✔ Created virtualenv using python3 -m venv");
            return Ok(venv);
        }

        // Fallback to uv venv
        let uv_status = Command::new("uv")
            .arg("venv")
            .arg("--system-site-packages")
            .arg(&venv)
            .status()?;

        if uv_status.success() {
            println!("✔ Created virtualenv using uv");
            Ok(venv)
        } else {
            anyhow::bail!("Failed to create Python virtual environment");
        }
    }

    /// Installs Python packages into `.rusty/venv` using `uv pip` or `pip`
    pub fn install_python_packages(&self, packages: &[String]) -> anyhow::Result<()> {
        if packages.is_empty() {
            return Ok(());
        }

        let venv = self.ensure_venv()?;
        let pip_bin = venv.join("bin").join("pip");
        let python_bin = venv.join("bin").join("python");

        println!("📦 Installing Python packages: {}", packages.join(", "));

        // Try `uv pip install --python <venv/bin/python>`
        let uv_status = Command::new("uv")
            .arg("pip")
            .arg("install")
            .arg("--python")
            .arg(&python_bin)
            .args(packages)
            .status();

        if uv_status.map(|s| s.success()).unwrap_or(false) {
            println!("✔ Packages successfully installed via uv");
            return Ok(());
        }

        // Try pip in venv if present
        if pip_bin.exists() {
            let pip_status = Command::new(&pip_bin)
                .arg("install")
                .args(packages)
                .status();

            if pip_status.map(|s| s.success()).unwrap_or(false) {
                println!("✔ Packages successfully installed via pip");
                return Ok(());
            }
        }

        // Check if packages are already accessible (e.g. through system-site-packages)
        let mut all_available = true;
        for pkg in packages {
            let mod_name = pkg.split(['>', '<', '=', ' ', '~']).next().unwrap_or(pkg);
            let check = Command::new(&python_bin)
                .args(["-c", &format!("import {}", mod_name)])
                .status();
            if check.map(|s| s.success()).unwrap_or(false) {
                println!(
                    "✔ Package '{}' is available in environment (via system-site-packages)",
                    mod_name
                );
            } else {
                all_available = false;
            }
        }

        if all_available {
            Ok(())
        } else {
            anyhow::bail!("Some packages could not be installed and are not in site-packages");
        }
    }
}
