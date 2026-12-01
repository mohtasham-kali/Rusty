use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LockFile {
    pub lock_version: u32,
    pub rust_crates: BTreeMap<String, String>,
    pub python_packages: BTreeMap<String, String>,
    pub rusty_modules: BTreeMap<String, String>,
}

impl LockFile {
    pub fn load_or_default(path: impl AsRef<Path>) -> Self {
        if let Ok(data) = fs::read_to_string(path) {
            if let Ok(lock) = toml::from_str(&data) {
                return lock;
            }
        }
        Self {
            lock_version: 1,
            ..Default::default()
        }
    }

    pub fn save(&self, path: impl AsRef<Path>) -> anyhow::Result<()> {
        let data = toml::to_string_pretty(self)?;
        fs::write(path, data)?;
        Ok(())
    }
}

