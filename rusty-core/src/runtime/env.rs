use crate::memory::RustyValue;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Scoped variable environment supporting lexical scoping and mutation
#[derive(Clone)]
pub struct Environment {
    bindings: Arc<Mutex<HashMap<String, RustyValue>>>,
    parent: Option<Box<Environment>>,
}

impl Environment {
    pub fn new() -> Self {
        Self {
            bindings: Arc::new(Mutex::new(HashMap::new())),
            parent: None,
        }
    }

    pub fn new_child(parent: &Environment) -> Self {
        Self {
            bindings: Arc::new(Mutex::new(HashMap::new())),
            parent: Some(Box::new(parent.clone())),
        }
    }

    pub fn set(&self, name: String, val: RustyValue) {
        let mut map = self.bindings.lock().unwrap();
        map.insert(name, val);
    }

    pub fn get(&self, name: &str) -> Option<RustyValue> {
        let map = self.bindings.lock().unwrap();
        if let Some(v) = map.get(name) {
            return Some(v.clone());
        }
        if let Some(parent) = &self.parent {
            return parent.get(name);
        }
        None
    }

    pub fn assign(&self, name: &str, val: RustyValue) -> bool {
        let mut map = self.bindings.lock().unwrap();
        if map.contains_key(name) {
            map.insert(name.to_string(), val);
            return true;
        }
        if let Some(parent) = &self.parent {
            return parent.assign(name, val);
        }
        false
    }
}

impl Default for Environment {
    fn default() -> Self {
        Self::new()
    }
}

