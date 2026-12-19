use std::{
    collections::HashSet,
    io::{Read, Seek, SeekFrom},
};

use thiserror::Error;

use hyalite_codec::{
    chunking::CHUNK_SIZE,
    compression::{CompressionError, decompress_chunk},
    pixels::{PixelData, PixelError},
};

use hyalite_format::{
    directory::{Directory, DirectoryError, ImageRecord},
    header::{HEADER_SIZE, Header, HeaderError},
};

const MAX_DIRECTORY_SIZE: u64 = 64 * 1024 * 1024;
const MAX_IMAGE_SIZE: u64 = 1024 * 1024 * 1024;

#[derive(Debug, Error)]
pub enum ReaderError {
    #[error("File I/O failed: {0}")]
    Io(#[from] std::io::Error),

    #[error("Header error: {0}")]
    Header(#[from] HeaderError),

    #[error("Directory error: {0}")]
    Directory(#[from] DirectoryError),

    #[error("Decompression failed: {0}")]
    Compression(#[from] CompressionError),

    #[error("Invalid container layout: {0}")]
    InvalidLayout(String),

    #[error("Image ID {0} was not found")]
    ImageNotFound(u64),

    #[error("Image data hash verification failed for chunk {0}")]
    HashMismatch(u64),

    #[error("Image exceeds the configured size limit")]
    ImageTooLarge,

    #[error("Pixel data validation failed: {0}")]
    Pixels(#[from] PixelError),
}

pub struct HyaliteReader<R> {
    input: R,
    pub header: Header,
    pub directory: Directory,
}

impl<R: Read + Seek> HyaliteReader<R> {
    /// Opens and validates an unencrypted Hyalite container.
    pub fn open(mut input: R) -> Result<Self, ReaderError> {
        // Determine the physical file size.
        let actual_file_size = input.seek(SeekFrom::End(0))?;

        if actual_file_size < HEADER_SIZE as u64 {
            return Err(ReaderError::InvalidLayout(
                "File is smaller than the Hyalite header".into(),
            ));
        }

        // Read and validate the fixed header.
        input.seek(SeekFrom::Start(0))?;

        let mut header_bytes = [0u8; HEADER_SIZE];
        input.read_exact(&mut header_bytes)?;

        let header = Header::from_bytes(&header_bytes)?;

        // Encryption is not supported by this initial reader.
        if header.flags & hyalite_format::header::FLAG_ENCRYPTED != 0 {
            return Err(ReaderError::InvalidLayout(
                "Encrypted containers are not supported yet".into(),
            ));
        }

        if header.file_size != actual_file_size {
            return Err(ReaderError::InvalidLayout(
                "Header file size does not match physical file size".into(),
            ));
        }

        // Validate directory boundaries before allocating memory.
        if header.directory_offset < HEADER_SIZE as u64 {
            return Err(ReaderError::InvalidLayout(
                "Directory overlaps the header".into(),
            ));
        }

        if header.directory_size == 0 || header.directory_size > MAX_DIRECTORY_SIZE {
            return Err(ReaderError::InvalidLayout("Invalid directory size".into()));
        }

        let directory_end = header
            .directory_offset
            .checked_add(header.directory_size)
            .ok_or_else(|| ReaderError::InvalidLayout("Directory offset overflow".into()))?;

        if directory_end != actual_file_size {
            return Err(ReaderError::InvalidLayout(
                "Directory does not end at the end of the file".into(),
            ));
        }

        // Read the directory.
        let directory_len = usize::try_from(header.directory_size).map_err(|_| {
            ReaderError::InvalidLayout("Directory size exceeds addressable memory".into())
        })?;

        let mut directory_bytes = vec![0u8; directory_len];

        input.seek(SeekFrom::Start(header.directory_offset))?;
        input.read_exact(&mut directory_bytes)?;

        let directory = Directory::from_cbor(&directory_bytes)?;

        // Validate all physical chunk locations.
        let mut ranges = Vec::with_capacity(directory.chunks.len());

        for chunk in &directory.chunks {
            if chunk.uncompressed_size > CHUNK_SIZE as u64 {
                return Err(ReaderError::InvalidLayout(format!(
                    "Chunk {} exceeds the maximum uncompressed size",
                    chunk.id
                )));
            }

            let end = chunk
                .offset
                .checked_add(chunk.stored_size)
                .ok_or_else(|| ReaderError::InvalidLayout("Chunk offset overflow".into()))?;

            if chunk.offset < HEADER_SIZE as u64 || end > header.directory_offset {
                return Err(ReaderError::InvalidLayout(format!(
                    "Chunk {} lies outside the chunk-data region",
                    chunk.id
                )));
            }

            ranges.push((chunk.offset, end, chunk.id));
        }

        // Chunks must not overlap each other.
        ranges.sort_unstable_by_key(|range| range.0);

        for pair in ranges.windows(2) {
            if pair[0].1 > pair[1].0 {
                return Err(ReaderError::InvalidLayout(format!(
                    "Chunks {} and {} overlap",
                    pair[0].2, pair[1].2
                )));
            }
        }

        Ok(Self {
            input,
            header,
            directory,
        })
    }

    /// Retrieves and reconstructs an image by its numeric ID.
    pub fn read_image(&mut self, image_id: u64) -> Result<PixelData, ReaderError> {
        let image = self
            .directory
            .images
            .iter()
            .find(|image| image.id == image_id)
            .ok_or(ReaderError::ImageNotFound(image_id))?;

        let expected_size = u64::from(image.width)
            .checked_mul(u64::from(image.height))
            .and_then(|size| size.checked_mul(4))
            .ok_or(ReaderError::ImageTooLarge)?;

        if expected_size > MAX_IMAGE_SIZE {
            return Err(ReaderError::ImageTooLarge);
        }

        let capacity = usize::try_from(expected_size).map_err(|_| ReaderError::ImageTooLarge)?;

        let mut image_data = Vec::new();

        image_data
            .try_reserve_exact(capacity)
            .map_err(|_| ReaderError::ImageTooLarge)?;

        // Track references to prevent accidental duplicate reconstruction.
        let mut seen_chunks = HashSet::new();

        for chunk_id in &image.chunk_ids {
            if !seen_chunks.insert(*chunk_id) {
                return Err(ReaderError::InvalidLayout(format!(
                    "Image {} references chunk {} more than once",
                    image_id, chunk_id
                )));
            }

            let chunk = self
                .directory
                .chunks
                .iter()
                .find(|chunk| chunk.id == *chunk_id)
                .ok_or_else(|| ReaderError::InvalidLayout(format!("Missing chunk {}", chunk_id)))?;

            let stored_size =
                usize::try_from(chunk.stored_size).map_err(|_| ReaderError::ImageTooLarge)?;

            let uncompressed_size =
                usize::try_from(chunk.uncompressed_size).map_err(|_| ReaderError::ImageTooLarge)?;

            let mut stored_data = vec![0u8; stored_size];

            self.input.seek(SeekFrom::Start(chunk.offset))?;
            self.input.read_exact(&mut stored_data)?;

            let decoded = decompress_chunk(&stored_data, chunk.codec_id, uncompressed_size)?;

            // Verify the original, uncompressed chunk.
            let actual_hash = *blake3::hash(&decoded).as_bytes();

            if actual_hash != chunk.hash {
                return Err(ReaderError::HashMismatch(chunk.id));
            }

            image_data.extend_from_slice(&decoded);

            if image_data.len() > capacity {
                return Err(ReaderError::InvalidLayout(
                    "Reconstructed image exceeds its declared dimensions".into(),
                ));
            }
        }

        PixelData::new(image.width, image.height, image_data).map_err(ReaderError::Pixels)
    }

    /// Returns the image records without decoding their pixel data.
    pub fn images(&self) -> &[ImageRecord] {
        &self.directory.images
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::writer::write_image;
    use std::io::Cursor;

    #[test]
    fn reads_image_written_by_writer() {
        let original = PixelData::new(
            2,
            2,
            vec![
                255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
            ],
        )
        .unwrap();

        let mut output = Cursor::new(Vec::new());

        write_image(&mut output, 437, Some("sunset".into()), &original).unwrap();

        output.set_position(0);

        let mut reader = HyaliteReader::open(output).unwrap();
        let restored = reader.read_image(437).unwrap();

        assert_eq!(restored, original);
    }

    #[test]
    fn rejects_missing_image() {
        let original = PixelData::new(1, 1, vec![255; 4]).unwrap();
        let mut output = Cursor::new(Vec::new());

        write_image(&mut output, 1, None, &original).unwrap();
        output.set_position(0);

        let mut reader = HyaliteReader::open(output).unwrap();

        assert!(matches!(
            reader.read_image(999),
            Err(ReaderError::ImageNotFound(999))
        ));
    }

    #[test]
    fn rejects_corrupted_chunk_data() {
        let original = PixelData::new(1, 1, vec![255; 4]).unwrap();
        let mut output = Cursor::new(Vec::new());

        write_image(&mut output, 1, None, &original).unwrap();

        let mut bytes = output.into_inner();

        // The first chunk starts immediately after the header.
        bytes[HEADER_SIZE] ^= 0xFF;

        let mut reader = HyaliteReader::open(Cursor::new(bytes)).unwrap();

        assert!(reader.read_image(1).is_err());
    }
}
