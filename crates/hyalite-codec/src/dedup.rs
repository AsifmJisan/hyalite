use std::collections::HashMap;

use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DedupResult {
    pub chunk_id: u64,
    pub is_new: bool,
}

#[derive(Debug, Error)]
pub enum DedupError {
    #[error("Chunk ID space exhausted")]
    IdExhausted,
}

/// Tracks previously encountered chunks.
#[derive(Debug, Default)]
pub struct Deduplicator {
    chunks: HashMap<[u8; 32], Vec<(u64, Vec<u8>)>>,
    next_id: u64,
}

impl Deduplicator {
    pub fn new() -> Self {
        Self::default()
    }

    /// Finds an identical chunk or registers a new one.
    ///
    /// Hash matches are always verified against the actual bytes.
    pub fn find_or_insert(&mut self, data: &[u8]) -> Result<DedupResult, DedupError> {
        let hash = *blake3::hash(data).as_bytes();

        if let Some(candidates) = self.chunks.get(&hash) {
            for (chunk_id, existing_data) in candidates {
                if existing_data.as_slice() == data {
                    return Ok(DedupResult {
                        chunk_id: *chunk_id,
                        is_new: false,
                    });
                }
            }
        }

        let chunk_id = self.next_id;

        self.next_id = self.next_id.checked_add(1).ok_or(DedupError::IdExhausted)?;

        self.chunks
            .entry(hash)
            .or_default()
            .push((chunk_id, data.to_vec()));

        Ok(DedupResult {
            chunk_id,
            is_new: true,
        })
    }

    pub fn unique_chunk_count(&self) -> usize {
        self.chunks.values().map(Vec::len).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registers_new_chunks() {
        let mut dedup = Deduplicator::new();

        let result = dedup.find_or_insert(b"hello").unwrap();

        assert_eq!(
            result,
            DedupResult {
                chunk_id: 0,
                is_new: true,
            }
        );
    }

    #[test]
    fn detects_duplicate_chunks() {
        let mut dedup = Deduplicator::new();

        let first = dedup.find_or_insert(b"hello").unwrap();
        let second = dedup.find_or_insert(b"hello").unwrap();

        assert!(first.is_new);
        assert!(!second.is_new);
        assert_eq!(first.chunk_id, second.chunk_id);
    }

    #[test]
    fn keeps_different_chunks_separate() {
        let mut dedup = Deduplicator::new();

        let first = dedup.find_or_insert(b"hello").unwrap();
        let second = dedup.find_or_insert(b"world").unwrap();

        assert_ne!(first.chunk_id, second.chunk_id);
        assert_eq!(dedup.unique_chunk_count(), 2);
    }

    #[test]
    fn counts_only_unique_chunks() {
        let mut dedup = Deduplicator::new();

        dedup.find_or_insert(b"A").unwrap();
        dedup.find_or_insert(b"B").unwrap();
        dedup.find_or_insert(b"A").unwrap();

        assert_eq!(dedup.unique_chunk_count(), 2);
    }
}
