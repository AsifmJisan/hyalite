use std::io::{Seek, SeekFrom, Write};

use thiserror::Error;

use hyalite_codec::{
    chunking::split_into_chunks,
    compression::{CompressionError, compress_chunk},
    dedup::{DedupError, Deduplicator},
    pixels::PixelData,
};

use hyalite_format::{
    directory::{
        ChunkRecord, Directory, DirectoryError, ImageRecord, Metadata, PIXEL_FORMAT_RGBA8,
    },
    header::{HEADER_SIZE, Header, HeaderError},
};

#[derive(Debug, Error)]
pub enum WriterError {
    #[error("File I/O failed: {0}")]
    Io(#[from] std::io::Error),

    #[error("Header error: {0}")]
    Header(#[from] HeaderError),

    #[error("Directory error: {0}")]
    Directory(#[from] DirectoryError),

    #[error("Compression error: {0}")]
    Compression(#[from] CompressionError),

    #[error("Deduplication error: {0}")]
    Dedup(#[from] DedupError),

    #[error("Operating system random-number generation failed: {0}")]
    Random(String),

    #[error("Container size exceeds the supported range")]
    SizeOverflow,
}

/// Writes one unencrypted RGBA8 image into a Hyalite container.
///
/// The destination must be an empty or truncated stream.
/// The container is written starting at byte offset zero.
pub fn write_image<W: Write + Seek>(
    output: &mut W,
    image_id: u64,
    name: Option<String>,
    pixels: &PixelData,
) -> Result<(), WriterError> {
    // Generate a unique identifier for this Hyalite container.
    let mut file_id = [0u8; 16];

    getrandom::fill(&mut file_id).map_err(|error| WriterError::Random(error.to_string()))?;

    let mut header = Header::new(file_id);

    // Reserve space for the header.
    output.seek(SeekFrom::Start(0))?;
    output.write_all(&[0u8; HEADER_SIZE])?;

    let mut deduplicator = Deduplicator::new();
    let mut chunks = Vec::new();
    let mut image_chunk_ids = Vec::new();

    // Each image is chunked independently.
    for raw_chunk in split_into_chunks(&pixels.data) {
        let result = deduplicator.find_or_insert(raw_chunk)?;

        image_chunk_ids.push(result.chunk_id);

        // Only write chunks that have not appeared before.
        if result.is_new {
            let compressed = compress_chunk(raw_chunk, 3)?;

            let offset = output.stream_position()?;

            output.write_all(&compressed.data)?;

            let stored_size =
                u64::try_from(compressed.data.len()).map_err(|_| WriterError::SizeOverflow)?;

            let uncompressed_size =
                u64::try_from(raw_chunk.len()).map_err(|_| WriterError::SizeOverflow)?;

            chunks.push(ChunkRecord {
                id: result.chunk_id,
                offset,
                stored_size,
                uncompressed_size,
                codec_id: compressed.codec_id,
                hash: *blake3::hash(raw_chunk).as_bytes(),
                nonce: None,
            });
        }
    }

    let image = ImageRecord {
        id: image_id,
        name,
        width: pixels.width,
        height: pixels.height,
        pixel_format: PIXEL_FORMAT_RGBA8,
        chunk_ids: image_chunk_ids,
        metadata: Metadata::default(),
    };

    let directory = Directory {
        version: 1,
        images: vec![image],
        chunks,
    };

    directory.validate()?;

    // The directory is stored after all chunk data.
    let directory_offset = output.stream_position()?;
    let directory_bytes = directory.to_cbor()?;

    output.write_all(&directory_bytes)?;

    let directory_size =
        u64::try_from(directory_bytes.len()).map_err(|_| WriterError::SizeOverflow)?;

    let file_size = output.stream_position()?;

    // Finalise the header only after all other data has been written.
    header.directory_offset = directory_offset;
    header.directory_size = directory_size;
    header.file_size = file_size;

    let header_bytes = header.to_bytes()?;

    output.seek(SeekFrom::Start(0))?;
    output.write_all(&header_bytes)?;

    output.flush()?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn writes_a_valid_single_image_container() {
        let pixels = PixelData::new(2, 2, vec![42; 16]).unwrap();
        let mut output = Cursor::new(Vec::new());

        write_image(&mut output, 437, Some("sunset".into()), &pixels).unwrap();

        let bytes = output.into_inner();

        // Verify the header.
        let header = Header::from_bytes(&bytes[..HEADER_SIZE]).unwrap();

        assert_eq!(header.major, 1);
        assert_eq!(
            header.directory_offset + header.directory_size,
            header.file_size
        );
        assert_eq!(header.file_size, bytes.len() as u64);

        // Verify the directory.
        let start = header.directory_offset as usize;
        let end = start + header.directory_size as usize;

        let directory = Directory::from_cbor(&bytes[start..end]).unwrap();

        assert_eq!(directory.images.len(), 1);
        assert_eq!(directory.images[0].id, 437);
        assert_eq!(directory.images[0].name.as_deref(), Some("sunset"));

        // Verify the stored chunk.
        let chunk = &directory.chunks[0];

        let chunk_start = chunk.offset as usize;
        let chunk_end = chunk_start + chunk.stored_size as usize;

        let stored_data = &bytes[chunk_start..chunk_end];

        let restored = hyalite_codec::compression::decompress_chunk(
            stored_data,
            chunk.codec_id,
            chunk.uncompressed_size as usize,
        )
        .unwrap();

        assert_eq!(restored, pixels.data);
        assert_eq!(*blake3::hash(&restored).as_bytes(), chunk.hash);
    }
}
