use thiserror::Error;

use hyalite_format::directory::{CODEC_RAW, CODEC_ZSTD};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompressedChunk {
    pub codec_id: u16,
    pub data: Vec<u8>,
    pub uncompressed_size: usize,
}

#[derive(Debug, Error)]
pub enum CompressionError {
    #[error("Zstandard compression failed: {0}")]
    Compression(#[from] std::io::Error),

    #[error("Unknown codec identifier: {0}")]
    UnsupportedCodec(u16),

    #[error("Decompressed data has an incorrect size or is invalid")]
    InvalidDecompressedSize,
}

/// Compresses a chunk, falling back to raw storage when
/// compression does not produce a smaller result.
pub fn compress_chunk(input: &[u8], level: i32) -> Result<CompressedChunk, CompressionError> {
    let compressed = zstd::bulk::compress(input, level)?;

    if compressed.len() < input.len() {
        Ok(CompressedChunk {
            codec_id: CODEC_ZSTD,
            data: compressed,
            uncompressed_size: input.len(),
        })
    } else {
        Ok(CompressedChunk {
            codec_id: CODEC_RAW,
            data: input.to_vec(),
            uncompressed_size: input.len(),
        })
    }
}

/// Decompresses a chunk and verifies its expected output size.
pub fn decompress_chunk(
    input: &[u8],
    codec_id: u16,
    expected_size: usize,
) -> Result<Vec<u8>, CompressionError> {
    let output = match codec_id {
        CODEC_RAW => input.to_vec(),

        CODEC_ZSTD => zstd::bulk::decompress(input, expected_size)
            .map_err(|_| CompressionError::InvalidDecompressedSize)?,

        other => {
            return Err(CompressionError::UnsupportedCodec(other));
        }
    };

    if output.len() != expected_size {
        return Err(CompressionError::InvalidDecompressedSize);
    }

    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compresses_and_decompresses_repetitive_data() {
        let original = vec![42u8; 100_000];

        let compressed = compress_chunk(&original, 3).unwrap();

        assert_eq!(compressed.codec_id, CODEC_ZSTD);
        assert!(compressed.data.len() < original.len());

        let restored = decompress_chunk(
            &compressed.data,
            compressed.codec_id,
            compressed.uncompressed_size,
        )
        .unwrap();

        assert_eq!(restored, original);
    }

    #[test]
    fn uses_raw_storage_when_compression_is_not_smaller() {
        let original: Vec<u8> = (0..=255).cycle().take(256).collect();

        let compressed = compress_chunk(&original, 3).unwrap();

        assert_eq!(compressed.codec_id, CODEC_RAW);
        assert_eq!(compressed.data, original);
    }

    #[test]
    fn rejects_unknown_codec() {
        assert!(matches!(
            decompress_chunk(&[], 999, 0),
            Err(CompressionError::UnsupportedCodec(999))
        ));
    }

    #[test]
    fn rejects_incorrect_output_size() {
        let original = vec![42u8; 100_000];
        let compressed = compress_chunk(&original, 3).unwrap();

        assert!(matches!(
            decompress_chunk(&compressed.data, compressed.codec_id, original.len() - 1,),
            Err(CompressionError::InvalidDecompressedSize)
        ));
    }
}
