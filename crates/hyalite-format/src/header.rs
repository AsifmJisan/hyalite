use std::fmt;

/// Hyalite v1 fixed header size.
pub const HEADER_SIZE: usize = 128;

/// Hyalite file signature.
pub const MAGIC: [u8; 4] = *b"HYLT";

/// Header field offsets.
const CHECKSUM_OFFSET: usize = 100;

/// Hyalite header flags.
pub const FLAG_ENCRYPTED: u32 = 1 << 0;
pub const FLAG_MULTIPLE_IMAGES: u32 = 1 << 1;

/// Represents a Hyalite file header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    pub major: u16,
    pub minor: u16,
    pub flags: u32,

    pub directory_offset: u64,
    pub directory_size: u64,
    pub file_size: u64,

    pub file_id: [u8; 16],
    pub encryption_salt: [u8; 16],

    pub kdf_id: u32,
    pub kdf_memory: u32,
    pub kdf_iterations: u32,
    pub kdf_parallelism: u32,

    pub directory_nonce: [u8; 12],
    pub reserved: [u8; 24],
}

/// Errors that can occur while reading or writing a Hyalite header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeaderError {
    InvalidLength,
    InvalidMagic,
    InvalidHeaderSize,
    UnsupportedVersion,
    InvalidChecksum,
}

impl fmt::Display for HeaderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLength => write!(f, "Invalid header length"),
            Self::InvalidMagic => write!(f, "Invalid Hyalite magic bytes"),
            Self::InvalidHeaderSize => write!(f, "Invalid header size"),
            Self::UnsupportedVersion => write!(f, "Unsupported Hyalite version"),
            Self::InvalidChecksum => write!(f, "Header checksum mismatch"),
        }
    }
}

impl std::error::Error for HeaderError {}

impl Header {
    /// Creates a new Hyalite v1.0 header.
    pub fn new(file_id: [u8; 16]) -> Self {
        Self {
            major: 1,
            minor: 0,
            flags: 0,

            directory_offset: 0,
            directory_size: 0,
            file_size: HEADER_SIZE as u64,

            file_id,
            encryption_salt: [0; 16],

            kdf_id: 0,
            kdf_memory: 0,
            kdf_iterations: 0,
            kdf_parallelism: 0,

            directory_nonce: [0; 12],
            reserved: [0; 24],
        }
    }

    /// Serializes the header into exactly 128 bytes.
    pub fn to_bytes(&self) -> Result<[u8; HEADER_SIZE], HeaderError> {
        if self.major != 1 {
            return Err(HeaderError::UnsupportedVersion);
        }

        let mut bytes = [0u8; HEADER_SIZE];

        bytes[0..4].copy_from_slice(&MAGIC);
        bytes[4..6].copy_from_slice(&self.major.to_le_bytes());
        bytes[6..8].copy_from_slice(&self.minor.to_le_bytes());

        bytes[8..12].copy_from_slice(&(HEADER_SIZE as u32).to_le_bytes());
        bytes[12..16].copy_from_slice(&self.flags.to_le_bytes());

        bytes[16..24].copy_from_slice(&self.directory_offset.to_le_bytes());
        bytes[24..32].copy_from_slice(&self.directory_size.to_le_bytes());
        bytes[32..40].copy_from_slice(&self.file_size.to_le_bytes());

        bytes[40..56].copy_from_slice(&self.file_id);
        bytes[56..72].copy_from_slice(&self.encryption_salt);

        bytes[72..76].copy_from_slice(&self.kdf_id.to_le_bytes());
        bytes[76..80].copy_from_slice(&self.kdf_memory.to_le_bytes());
        bytes[80..84].copy_from_slice(&self.kdf_iterations.to_le_bytes());
        bytes[84..88].copy_from_slice(&self.kdf_parallelism.to_le_bytes());

        bytes[88..100].copy_from_slice(&self.directory_nonce);

        // The checksum field is initially zero.
        bytes[CHECKSUM_OFFSET..CHECKSUM_OFFSET + 4].fill(0);

        bytes[104..128].copy_from_slice(&self.reserved);

        let checksum = crc32c(&bytes);

        bytes[CHECKSUM_OFFSET..CHECKSUM_OFFSET + 4].copy_from_slice(&checksum.to_le_bytes());

        Ok(bytes)
    }

    /// Parses and validates a 128-byte Hyalite header.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, HeaderError> {
        if bytes.len() != HEADER_SIZE {
            return Err(HeaderError::InvalidLength);
        }

        if bytes[0..4] != MAGIC {
            return Err(HeaderError::InvalidMagic);
        }

        let header_size = u32::from_le_bytes(bytes[8..12].try_into().unwrap());

        if header_size != HEADER_SIZE as u32 {
            return Err(HeaderError::InvalidHeaderSize);
        }

        let major = u16::from_le_bytes(bytes[4..6].try_into().unwrap());

        let minor = u16::from_le_bytes(bytes[6..8].try_into().unwrap());

        if major != 1 {
            return Err(HeaderError::UnsupportedVersion);
        }

        // Verify the checksum using a copy with the checksum field zeroed.
        let expected_checksum = u32::from_le_bytes(bytes[100..104].try_into().unwrap());

        let mut checksum_bytes = [0u8; HEADER_SIZE];
        checksum_bytes.copy_from_slice(bytes);
        checksum_bytes[CHECKSUM_OFFSET..CHECKSUM_OFFSET + 4].fill(0);

        if crc32c(&checksum_bytes) != expected_checksum {
            return Err(HeaderError::InvalidChecksum);
        }

        Ok(Self {
            major,
            minor,

            flags: u32::from_le_bytes(bytes[12..16].try_into().unwrap()),

            directory_offset: u64::from_le_bytes(bytes[16..24].try_into().unwrap()),
            directory_size: u64::from_le_bytes(bytes[24..32].try_into().unwrap()),
            file_size: u64::from_le_bytes(bytes[32..40].try_into().unwrap()),

            file_id: bytes[40..56].try_into().unwrap(),
            encryption_salt: bytes[56..72].try_into().unwrap(),

            kdf_id: u32::from_le_bytes(bytes[72..76].try_into().unwrap()),
            kdf_memory: u32::from_le_bytes(bytes[76..80].try_into().unwrap()),
            kdf_iterations: u32::from_le_bytes(bytes[80..84].try_into().unwrap()),
            kdf_parallelism: u32::from_le_bytes(bytes[84..88].try_into().unwrap()),

            directory_nonce: bytes[88..100].try_into().unwrap(),
            reserved: bytes[104..128].try_into().unwrap(),
        })
    }
}

/// CRC-32C (Castagnoli).
fn crc32c(data: &[u8]) -> u32 {
    let mut crc = !0u32;

    for &byte in data {
        crc ^= byte as u32;

        for _ in 0..8 {
            if crc & 1 != 0 {
                crc = (crc >> 1) ^ 0x82F63B78;
            } else {
                crc >>= 1;
            }
        }
    }

    !crc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_round_trip() {
        let original = Header::new([42; 16]);

        let bytes = original.to_bytes().unwrap();
        let parsed = Header::from_bytes(&bytes).unwrap();

        assert_eq!(original, parsed);
        assert_eq!(bytes.len(), 128);
    }

    #[test]
    fn rejects_invalid_magic() {
        let mut bytes = Header::new([42; 16]).to_bytes().unwrap();

        bytes[0] = b'X';

        assert_eq!(Header::from_bytes(&bytes), Err(HeaderError::InvalidMagic));
    }

    #[test]
    fn rejects_corrupted_header() {
        let mut bytes = Header::new([42; 16]).to_bytes().unwrap();

        bytes[40] ^= 0xFF;

        assert_eq!(
            Header::from_bytes(&bytes),
            Err(HeaderError::InvalidChecksum)
        );
    }

    #[test]
    fn rejects_wrong_length() {
        let bytes = [0u8; 64];

        assert_eq!(Header::from_bytes(&bytes), Err(HeaderError::InvalidLength));
    }
}
