use crate::ast::Program;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::PathBuf;

pub struct AotCache {
    cache_dir: PathBuf,
}

impl AotCache {
    pub fn new() -> Self {
        let dir = PathBuf::from(".rusty/cache");
        let _ = fs::create_dir_all(&dir);
        Self { cache_dir: dir }
    }

    pub fn compute_hash(source: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(b"rusty-v0.1.0-");
        hasher.update(source.as_bytes());
        format!("{:x}", hasher.finalize())
    }

    pub fn get_cache_path(&self, hash: &str) -> PathBuf {
        self.cache_dir.join(format!("{}.rcache", hash))
    }

    pub fn load(&self, hash: &str) -> Option<Program> {
        let path = self.get_cache_path(hash);
        if path.exists() {
            if let Ok(data) = fs::read_to_string(path) {
                if let Ok(prog) = serde_json::from_str::<Program>(&data) {
                    return Some(prog);
                }
            }
        }
        None
    }

    pub fn save(&self, hash: &str, program: &Program) -> Result<(), String> {
        let path = self.get_cache_path(hash);
        let data = serde_json::to_string(program).map_err(|e| e.to_string())?;
        fs::write(path, data).map_err(|e| e.to_string())
    }
}

impl Default for AotCache {
    fn default() -> Self {
        Self::new()
    }
}
