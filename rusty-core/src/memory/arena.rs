use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

/// Statistics on arena memory usage.
#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct ArenaStats {
    pub total_chunks: usize,
    pub allocated_bytes: usize,
    pub peak_bytes: usize,
    pub allocation_count: usize,
}

/// A high-performance chunked arena allocator for low-memory overhead AST and temporary values.
/// Drastically reduces heap fragmentation and per-object allocator overhead compared to Python.
pub struct MemoryArena {
    chunk_size: usize,
    current_chunk: Mutex<Vec<u8>>,
    old_chunks: Mutex<Vec<Vec<u8>>>,
    allocated_bytes: AtomicUsize,
    allocation_count: AtomicUsize,
}

impl MemoryArena {
    pub fn new() -> Self {
        Self::with_chunk_size(64 * 1024) // 64 KB chunks
    }

    pub fn with_chunk_size(chunk_size: usize) -> Self {
        Self {
            chunk_size,
            current_chunk: Mutex::new(Vec::with_capacity(chunk_size)),
            old_chunks: Mutex::new(Vec::new()),
            allocated_bytes: AtomicUsize::new(0),
            allocation_count: AtomicUsize::new(0),
        }
    }

    /// Allocates raw byte slice inside the arena
    pub fn alloc_bytes(&self, data: &[u8]) -> usize {
        let len = data.len();
        let mut curr = self.current_chunk.lock().unwrap();

        if curr.len() + len > curr.capacity() {
            let mut old = self.old_chunks.lock().unwrap();
            let new_cap = self.chunk_size.max(len);
            let full_chunk = std::mem::replace(&mut *curr, Vec::with_capacity(new_cap));
            old.push(full_chunk);
        }

        let offset = curr.len();
        curr.extend_from_slice(data);
        self.allocated_bytes.fetch_add(len, Ordering::Relaxed);
        self.allocation_count.fetch_add(1, Ordering::Relaxed);
        offset
    }

    /// Resets the arena, reclaiming memory for reuse
    pub fn reset(&self) {
        let mut curr = self.current_chunk.lock().unwrap();
        let mut old = self.old_chunks.lock().unwrap();
        curr.clear();
        old.clear();
        self.allocated_bytes.store(0, Ordering::Relaxed);
        self.allocation_count.store(0, Ordering::Relaxed);
    }

    pub fn stats(&self) -> ArenaStats {
        let _curr = self.current_chunk.lock().unwrap();
        let old = self.old_chunks.lock().unwrap();
        let bytes = self.allocated_bytes.load(Ordering::Relaxed);
        ArenaStats {
            total_chunks: old.len() + 1,
            allocated_bytes: bytes,
            peak_bytes: (old.len() + 1) * self.chunk_size,
            allocation_count: self.allocation_count.load(Ordering::Relaxed),
        }
    }
}

impl Default for MemoryArena {
    fn default() -> Self {
        Self::new()
    }
}

