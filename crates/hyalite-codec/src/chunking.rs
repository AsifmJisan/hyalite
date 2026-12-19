/// Initial Hyalite v1 fixed chunk size.
pub const CHUNK_SIZE: usize = 256 * 1024;

/// Splits image bytes into independent chunks.
///
/// Each image is chunked independently. The final chunk
/// may be smaller than CHUNK_SIZE.
pub fn split_into_chunks(data: &[u8]) -> Vec<&[u8]> {
    data.chunks(CHUNK_SIZE).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_data_into_correct_chunks() {
        let data = vec![0u8; CHUNK_SIZE * 2 + 100];

        let chunks = split_into_chunks(&data);

        assert_eq!(chunks.len(), 3);
        assert_eq!(chunks[0].len(), CHUNK_SIZE);
        assert_eq!(chunks[1].len(), CHUNK_SIZE);
        assert_eq!(chunks[2].len(), 100);
    }

    #[test]
    fn handles_empty_data() {
        let chunks = split_into_chunks(&[]);

        assert!(chunks.is_empty());
    }

    #[test]
    fn handles_single_small_chunk() {
        let data = vec![42u8; 100];

        let chunks = split_into_chunks(&data);

        assert_eq!(chunks.len(), 1);
        assert_eq!(chunks[0], data.as_slice());
    }
}
