use thiserror::Error;

/// Number of bytes in one RGBA8 pixel.
pub const BYTES_PER_PIXEL: usize = 4;

/// Canonical Hyalite v1 pixel representation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PixelData {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum PixelError {
    #[error("Image dimensions must be non-zero")]
    ZeroDimensions,

    #[error("Image dimensions exceed supported limits")]
    DimensionsTooLarge,

    #[error("Pixel data has an incorrect length")]
    InvalidDataLength,
}

impl PixelData {
    /// Creates validated RGBA8 pixel data.
    pub fn new(width: u32, height: u32, data: Vec<u8>) -> Result<Self, PixelError> {
        if width == 0 || height == 0 {
            return Err(PixelError::ZeroDimensions);
        }

        let expected_size = u64::from(width)
            .checked_mul(u64::from(height))
            .and_then(|pixels| pixels.checked_mul(BYTES_PER_PIXEL as u64))
            .ok_or(PixelError::DimensionsTooLarge)?;

        if expected_size > usize::MAX as u64 {
            return Err(PixelError::DimensionsTooLarge);
        }

        if data.len() != expected_size as usize {
            return Err(PixelError::InvalidDataLength);
        }

        Ok(Self {
            width,
            height,
            data,
        })
    }

    pub fn byte_len(&self) -> usize {
        self.data.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_pixels() {
        let pixels = PixelData::new(2, 2, vec![255; 16]).unwrap();

        assert_eq!(pixels.width, 2);
        assert_eq!(pixels.height, 2);
        assert_eq!(pixels.byte_len(), 16);
    }

    #[test]
    fn rejects_zero_dimensions() {
        assert_eq!(
            PixelData::new(0, 2, vec![]),
            Err(PixelError::ZeroDimensions)
        );
    }

    #[test]
    fn rejects_incorrect_data_length() {
        assert_eq!(
            PixelData::new(2, 2, vec![0; 12]),
            Err(PixelError::InvalidDataLength)
        );
    }
}
