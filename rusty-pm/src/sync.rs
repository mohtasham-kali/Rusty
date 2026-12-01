use crate::env::EnvironmentManager;
use crate::lock::LockFile;
use crate::manifest::Manifest;
use serde::Deserialize;
use std::path::Path;
use std::process::Command;

#[derive(Debug, Deserialize)]
struct PipListEntry {
    name: String,
    version: String,
}

pub struct SyncManager;

impl SyncManager {
    /// Inspects `.rusty/venv` to detect packages installed manually via `pip`
    /// and synchronizes them into `rusty.toml` and `rusty.lock`.
    pub fn sync_project(root_dir: impl AsRef<Path>) -> anyhow::Result<()> {
        let root = root_dir.as_ref();
        let manifest_path = root.join("rusty.toml");
        if !manifest_path.exists() {
            anyhow::bail!("No rusty.toml found in {}", root.display());
        }

        let mut manifest = Manifest::load_from_file(&manifest_path)?;
        let env_mgr = EnvironmentManager::new(root);
        let venv = env_mgr.ensure_venv()?;
        let python_bin = venv.join("bin").join("python");

        // Run `uv pip list --format=json` or `pip list --format=json`
        let output = Command::new("uv")
            .arg("pip")
            .arg("list")
            .arg("--python")
            .arg(&python_bin)
            .arg("--format=json")
            .output();

        let json_data = match output {
            Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout).into_owned(),
            _ => {
                let pip_bin = venv.join("bin").join("pip");
                let pip_out = Command::new(pip_bin)
                    .args(["list", "--format=json"])
                    .output()?;
                String::from_utf8_lossy(&pip_out.stdout).into_owned()
            }
        };

        let installed_entries: Vec<PipListEntry> =
            serde_json::from_str(&json_data).unwrap_or_default();

        let mut lock = LockFile::load_or_default(root.join("rusty.lock"));
        let mut added_count = 0;

        for entry in installed_entries {
            // Ignore standard build tools
            if matches!(
                entry.name.to_lowercase().as_str(),
                "pip" | "setuptools" | "wheel"
            ) {
                continue;
            }

            lock.python_packages
                .insert(entry.name.clone(), entry.version.clone());

            // Check if present in rusty.toml
            if let std::collections::btree_map::Entry::Vacant(e) =
                manifest.dependencies.python.entry(entry.name)
            {
                println!(
                    "➕ Detected manually installed package: {} == {}",
                    e.key(),
                    entry.version
                );
                e.insert(toml::Value::String(format!(">={}", entry.version)));
                added_count += 1;
            }
        }

        manifest.save_to_file(&manifest_path)?;
        lock.save(root.join("rusty.lock"))?;

        if added_count > 0 {
            println!(
                "✔ Synced {} new manually installed package(s) into rusty.toml and rusty.lock",
                added_count
            );
        } else {
            println!("✔ All environment packages already in sync with rusty.toml");
        }

        Ok(())
    }
}
