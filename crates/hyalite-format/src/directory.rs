use std::collections::HashSet;

use ciborium::value::Value;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Codec identifier for uncompressed data.
pub const CODEC_RAW: u16 = 0;

/// Codec identifier for Zstandard compression.
pub const CODEC_ZSTD: u16 = 1;

/// Pixel format identifier: 8-bit RGBA, sRGB, straight alpha.
pub const PIXEL_FORMAT_RGBA8: u16 = 1;

/// Represents the complete Hyalite directory.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Directory {
    pub version: u16,
    pub images: Vec<ImageRecord>,
    pub chunks: Vec<ChunkRecord>,
}

/// Describes one image stored in the container.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImageRecord {
    pub id: u64,
    pub name: Option<String>,

    pub width: u32,
    pub height: u32,

    pub pixel_format: u16,

    /// Ordered references to chunks containing this image's pixel data.
    pub chunk_ids: Vec<u64>,

    pub metadata: Metadata,
}

/// Describes a chunk stored somewhere in the Hyalite file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChunkRecord {
    pub id: u64,

    /// Absolute byte offset from the beginning of the Hyalite file.
    pub offset: u64,

    /// Number of bytes physically stored in the file.
    pub stored_size: u64,

    /// Number of bytes after decompression and decryption.
    pub uncompressed_size: u64,

    pub codec_id: u16,

    /// BLAKE3 hash of the uncompressed chunk data.
    pub hash: [u8; 32],

    /// Present when this chunk is encrypted.
    pub nonce: Option<[u8; 12]>,
}

/// Standard and custom image metadata.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Metadata {
    pub title: Option<String>,
    pub description: Option<String>,
    pub author: Option<String>,
    pub software: Option<String>,

    /// Arbitrary CBOR-compatible custom metadata.
    pub custom: std::collections::BTreeMap<String, Value>,
}

/// Errors produced by directory parsing and validation.
#[derive(Debug, Error)]
pub enum DirectoryError {
    #[error("CBOR encoding or decoding failed: {0}")]
    Cbor(String),

    #[error("Unsupported directory version: {0}")]
    UnsupportedVersion(u16),

    #[error("Duplicate image ID: {0}")]
    DuplicateImageId(u64),

    #[error("Duplicate chunk ID: {0}")]
    DuplicateChunkId(u64),

    #[error("Image {image_id} references missing chunk {chunk_id}")]
    MissingChunk { image_id: u64, chunk_id: u64 },

    #[error("Image {0} has invalid dimensions")]
    InvalidDimensions(u64),

    #[error("Image {0} uses an unsupported pixel format")]
    UnsupportedPixelFormat(u64),

    #[error("Image {0} has an incorrect total pixel-data size")]
    InvalidImageDataSize(u64),

    #[error("Chunk {0} has an invalid size")]
    InvalidChunkSize(u64),

    #[error("Chunk {0} has an invalid file offset")]
    InvalidChunkOffset(u64),
}

impl Directory {
    /// Serializes the directory into CBOR.
    pub fn to_cbor(&self) -> Result<Vec<u8>, DirectoryError> {
        let mut bytes = Vec::new();

        ciborium::ser::into_writer(self, &mut bytes)
            .map_err(|error| DirectoryError::Cbor(error.to_string()))?;

        Ok(bytes)
    }

    /// Deserializes a directory from CBOR.
    pub fn from_cbor(bytes: &[u8]) -> Result<Self, DirectoryError> {
        let directory: Self = ciborium::de::from_reader(bytes)
            .map_err(|error| DirectoryError::Cbor(error.to_string()))?;

        directory.validate()?;

        Ok(directory)
    }

    /// Validates IDs, references, dimensions and chunk sizes.
    pub fn validate(&self) -> Result<(), DirectoryError> {
        if self.version != 1 {
            return Err(DirectoryError::UnsupportedVersion(self.version));
        }

        let mut image_ids = HashSet::new();

        for image in &self.images {
            if !image_ids.insert(image.id) {
                return Err(DirectoryError::DuplicateImageId(image.id));
            }

            if image.width == 0 || image.height == 0 {
                return Err(DirectoryError::InvalidDimensions(image.id));
            }

            if image.pixel_format != PIXEL_FORMAT_RGBA8 {
                return Err(DirectoryError::UnsupportedPixelFormat(image.id));
            }

            if image.chunk_ids.is_empty() {
                return Err(DirectoryError::InvalidImageDataSize(image.id));
            }
        }

        let mut chunk_ids = HashSet::new();

        for chunk in &self.chunks {
            if !chunk_ids.insert(chunk.id) {
                return Err(DirectoryError::DuplicateChunkId(chunk.id));
            }

            if chunk.stored_size == 0 || chunk.uncompressed_size == 0 {
                return Err(DirectoryError::InvalidChunkSize(chunk.id));
            }

            if chunk.offset.checked_add(chunk.stored_size).is_none() {
                return Err(DirectoryError::InvalidChunkOffset(chunk.id));
            }
        }

        for image in &self.images {
            let mut total_size = 0u64;

            for chunk_id in &image.chunk_ids {
                let chunk = self
                    .chunks
                    .iter()
                    .find(|chunk| chunk.id == *chunk_id)
                    .ok_or(DirectoryError::MissingChunk {
                        image_id: image.id,
                        chunk_id: *chunk_id,
                    })?;

                total_size = total_size
                    .checked_add(chunk.uncompressed_size)
                    .ok_or(DirectoryError::InvalidImageDataSize(image.id))?;
            }

            let expected_size = u64::from(image.width)
                .checked_mul(u64::from(image.height))
                .and_then(|pixels| pixels.checked_mul(4))
                .ok_or(DirectoryError::InvalidImageDataSize(image.id))?;

            if total_size != expected_size {
                return Err(DirectoryError::InvalidImageDataSize(image.id));
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example_directory() -> Directory {
        Directory {
            version: 1,
            images: vec![ImageRecord {
                id: 437,
                name: Some("sunset".to_string()),
                width: 2,
                height: 2,
                pixel_format: PIXEL_FORMAT_RGBA8,
                chunk_ids: vec![12],
                metadata: Metadata::default(),
            }],
            chunks: vec![ChunkRecord {
                id: 12,
                offset: 128,
                stored_size: 16,
                uncompressed_size: 16,
                codec_id: CODEC_RAW,
                hash: [0; 32],
                nonce: None,
            }],
        }
    }

    #[test]
    fn directory_cbor_round_trip() {
        let original = example_directory();

        let bytes = original.to_cbor().unwrap();
        let parsed = Directory::from_cbor(&bytes).unwrap();

        assert_eq!(original, parsed);
    }

    #[test]
    fn rejects_duplicate_image_ids() {
        let mut directory = example_directory();
        directory.images.push(directory.images[0].clone());

        assert!(matches!(
            directory.validate(),
            Err(DirectoryError::DuplicateImageId(437))
        ));
    }

    #[test]
    fn rejects_missing_chunk_references() {
        let mut directory = example_directory();
        directory.images[0].chunk_ids = vec![999];

        assert!(matches!(
            directory.validate(),
            Err(DirectoryError::MissingChunk {
                image_id: 437,
                chunk_id: 999
            })
        ));
    }

    #[test]
    fn rejects_incorrect_image_data_size() {
        let mut directory = example_directory();
        directory.chunks[0].uncompressed_size = 8;

        assert!(matches!(
            directory.validate(),
            Err(DirectoryError::InvalidImageDataSize(437))
        ));
    }
}
