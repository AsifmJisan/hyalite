use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    None,
    Sub,
    Up,
    Average,
    Paeth,
}

impl Filter {
    pub const ALL: [Filter; 5] = [
        Filter::None,
        Filter::Sub,
        Filter::Up,
        Filter::Average,
        Filter::Paeth,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Filter::None => "None",
            Filter::Sub => "Sub",
            Filter::Up => "Up",
            Filter::Average => "Average",
            Filter::Paeth => "Paeth",
        }
    }
}

#[derive(Debug, Error)]
pub enum FilterError {
    #[error("Row width must not be zero")]
    ZeroRowWidth,

    #[error("Bytes per pixel must not be zero")]
    ZeroBytesPerPixel,

    #[error("Row width must be divisible by bytes per pixel")]
    InvalidPixelAlignment,

    #[error("Input length is not a multiple of the row width")]
    IncompleteRows,
}

fn validate_layout(
    input_len: usize,
    row_bytes: usize,
    bytes_per_pixel: usize,
) -> Result<(), FilterError> {
    if row_bytes == 0 {
        return Err(FilterError::ZeroRowWidth);
    }

    if bytes_per_pixel == 0 {
        return Err(FilterError::ZeroBytesPerPixel);
    }

    if row_bytes % bytes_per_pixel != 0 {
        return Err(FilterError::InvalidPixelAlignment);
    }

    if input_len % row_bytes != 0 {
        return Err(FilterError::IncompleteRows);
    }

    Ok(())
}

fn paeth_predictor(left: u8, above: u8, upper_left: u8) -> u8 {
    let left = i32::from(left);
    let above = i32::from(above);
    let upper_left = i32::from(upper_left);

    let estimate = left + above - upper_left;

    let left_distance = (estimate - left).abs();
    let above_distance = (estimate - above).abs();
    let upper_left_distance = (estimate - upper_left).abs();

    if left_distance <= above_distance && left_distance <= upper_left_distance {
        left as u8
    } else if above_distance <= upper_left_distance {
        above as u8
    } else {
        upper_left as u8
    }
}

/// Applies a reversible predictive filter to RGBA8 rows.
pub fn filter_chunk(
    input: &[u8],
    row_bytes: usize,
    filter: Filter,
) -> Result<Vec<u8>, FilterError> {
    filter_chunk_with_bpp(input, row_bytes, 4, filter)
}

/// Applies a reversible predictive filter with a configurable pixel stride.
pub fn filter_chunk_with_bpp(
    input: &[u8],
    row_bytes: usize,
    bytes_per_pixel: usize,
    filter: Filter,
) -> Result<Vec<u8>, FilterError> {
    validate_layout(input.len(), row_bytes, bytes_per_pixel)?;

    let mut output = vec![0u8; input.len()];

    for row_start in (0..input.len()).step_by(row_bytes) {
        for i in 0..row_bytes {
            let index = row_start + i;

            let left = if i >= bytes_per_pixel {
                input[index - bytes_per_pixel]
            } else {
                0
            };

            let above = if row_start >= row_bytes {
                input[index - row_bytes]
            } else {
                0
            };

            let upper_left = if row_start >= row_bytes && i >= bytes_per_pixel {
                input[index - row_bytes - bytes_per_pixel]
            } else {
                0
            };

            let predictor = match filter {
                Filter::None => 0,
                Filter::Sub => left,
                Filter::Up => above,
                Filter::Average => ((u16::from(left) + u16::from(above)) / 2) as u8,
                Filter::Paeth => paeth_predictor(left, above, upper_left),
            };

            output[index] = input[index].wrapping_sub(predictor);
        }
    }

    Ok(output)
}

/// Reverses a predictive filter on RGBA8 rows.
pub fn unfilter_chunk(
    input: &[u8],
    row_bytes: usize,
    filter: Filter,
) -> Result<Vec<u8>, FilterError> {
    unfilter_chunk_with_bpp(input, row_bytes, 4, filter)
}

/// Reverses a predictive filter with a configurable pixel stride.
pub fn unfilter_chunk_with_bpp(
    input: &[u8],
    row_bytes: usize,
    bytes_per_pixel: usize,
    filter: Filter,
) -> Result<Vec<u8>, FilterError> {
    validate_layout(input.len(), row_bytes, bytes_per_pixel)?;

    let mut output = vec![0u8; input.len()];

    for row_start in (0..input.len()).step_by(row_bytes) {
        for i in 0..row_bytes {
            let index = row_start + i;

            let left = if i >= bytes_per_pixel {
                output[index - bytes_per_pixel]
            } else {
                0
            };

            let above = if row_start >= row_bytes {
                output[index - row_bytes]
            } else {
                0
            };

            let upper_left = if row_start >= row_bytes && i >= bytes_per_pixel {
                output[index - row_bytes - bytes_per_pixel]
            } else {
                0
            };

            let predictor = match filter {
                Filter::None => 0,
                Filter::Sub => left,
                Filter::Up => above,
                Filter::Average => ((u16::from(left) + u16::from(above)) / 2) as u8,
                Filter::Paeth => paeth_predictor(left, above, upper_left),
            };

            output[index] = input[index].wrapping_add(predictor);
        }
    }

    Ok(output)
}

/// Adaptive RGBA8 filtering, retaining the original API.
pub fn filter_rows_adaptive(
    input: &[u8],
    row_bytes: usize,
) -> Result<(Vec<u8>, Vec<Filter>), FilterError> {
    filter_rows_adaptive_with_bpp(input, row_bytes, 4)
}

/// Adaptive filtering with a configurable pixel stride.
pub fn filter_rows_adaptive_with_bpp(
    input: &[u8],
    row_bytes: usize,
    bytes_per_pixel: usize,
) -> Result<(Vec<u8>, Vec<Filter>), FilterError> {
    validate_layout(input.len(), row_bytes, bytes_per_pixel)?;

    let row_count = input.len() / row_bytes;
    let mut output = Vec::with_capacity(input.len());
    let mut filters = Vec::with_capacity(row_count);

    for row_index in 0..row_count {
        let start = row_index * row_bytes;
        let end = start + row_bytes;

        let current = &input[start..end];

        let above = if row_index == 0 {
            None
        } else {
            let above_start = start - row_bytes;
            Some(&input[above_start..start])
        };

        let mut best_filter = Filter::None;
        let mut best_score = u64::MAX;
        let mut best_residuals = Vec::new();

        for filter in Filter::ALL {
            let residuals = filter_row(current, above, bytes_per_pixel, filter);

            let score = residual_score(&residuals);

            if score < best_score {
                best_score = score;
                best_filter = filter;
                best_residuals = residuals;
            }
        }

        output.extend_from_slice(&best_residuals);
        filters.push(best_filter);
    }

    Ok((output, filters))
}

/// Adaptive RGBA8 reconstruction, retaining the original API.
pub fn unfilter_rows_adaptive(
    input: &[u8],
    row_bytes: usize,
    filters: &[Filter],
) -> Result<Vec<u8>, FilterError> {
    unfilter_rows_adaptive_with_bpp(input, row_bytes, filters, 4)
}

/// Reconstructs rows using independent filter choices and a configurable stride.
pub fn unfilter_rows_adaptive_with_bpp(
    input: &[u8],
    row_bytes: usize,
    filters: &[Filter],
    bytes_per_pixel: usize,
) -> Result<Vec<u8>, FilterError> {
    validate_layout(input.len(), row_bytes, bytes_per_pixel)?;

    let row_count = input.len() / row_bytes;

    if filters.len() != row_count {
        return Err(FilterError::IncompleteRows);
    }

    let mut output = Vec::with_capacity(input.len());

    for row_index in 0..row_count {
        let start = row_index * row_bytes;
        let end = start + row_bytes;

        let residuals = &input[start..end];

        let above = if row_index == 0 {
            None
        } else {
            let above_start = start - row_bytes;
            Some(&output[above_start..start])
        };

        let reconstructed = unfilter_row(residuals, above, bytes_per_pixel, filters[row_index]);

        output.extend_from_slice(&reconstructed);
    }

    Ok(output)
}

fn filter_row(
    current: &[u8],
    above: Option<&[u8]>,
    bytes_per_pixel: usize,
    filter: Filter,
) -> Vec<u8> {
    let mut output = Vec::with_capacity(current.len());

    for i in 0..current.len() {
        let left = if i >= bytes_per_pixel {
            current[i - bytes_per_pixel]
        } else {
            0
        };

        let up = above.map_or(0, |row| row[i]);

        let upper_left = if i >= bytes_per_pixel {
            above.map_or(0, |row| row[i - bytes_per_pixel])
        } else {
            0
        };

        let prediction = match filter {
            Filter::None => 0,
            Filter::Sub => left,
            Filter::Up => up,
            Filter::Average => ((left as u16 + up as u16) / 2) as u8,
            Filter::Paeth => paeth_predictor(left, up, upper_left),
        };

        output.push(current[i].wrapping_sub(prediction));
    }

    output
}

fn unfilter_row(
    residuals: &[u8],
    above: Option<&[u8]>,
    bytes_per_pixel: usize,
    filter: Filter,
) -> Vec<u8> {
    let mut output = Vec::with_capacity(residuals.len());

    for i in 0..residuals.len() {
        let left = if i >= bytes_per_pixel {
            output[i - bytes_per_pixel]
        } else {
            0
        };

        let up = above.map_or(0, |row| row[i]);

        let upper_left = if i >= bytes_per_pixel {
            above.map_or(0, |row| row[i - bytes_per_pixel])
        } else {
            0
        };

        let prediction = match filter {
            Filter::None => 0,
            Filter::Sub => left,
            Filter::Up => up,
            Filter::Average => ((left as u16 + up as u16) / 2) as u8,
            Filter::Paeth => paeth_predictor(left, up, upper_left),
        };

        output.push(residuals[i].wrapping_add(prediction));
    }

    output
}

fn residual_score(data: &[u8]) -> u64 {
    data.iter()
        .map(|&byte| {
            let signed = byte as i8 as i16;
            signed.unsigned_abs() as u64
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_rgba_filters_round_trip() {
        let original: Vec<u8> = (0..=255).cycle().take(4096).collect();
        let row_bytes = 64;

        for filter in Filter::ALL {
            let filtered = filter_chunk(&original, row_bytes, filter).unwrap();
            let restored = unfilter_chunk(&filtered, row_bytes, filter).unwrap();

            assert_eq!(restored, original, "Failed with {:?}", filter);
        }
    }

    #[test]
    fn all_rgb_filters_round_trip() {
        let original: Vec<u8> = (0..=255).cycle().take(3072).collect();
        let row_bytes = 48;

        for filter in Filter::ALL {
            let filtered = filter_chunk_with_bpp(&original, row_bytes, 3, filter).unwrap();

            let restored = unfilter_chunk_with_bpp(&filtered, row_bytes, 3, filter).unwrap();

            assert_eq!(restored, original, "Failed with {:?}", filter);
        }
    }

    #[test]
    fn adaptive_rgb_round_trip() {
        let original: Vec<u8> = (0..4032).map(|i| ((i * 17 + i / 7) % 256) as u8).collect();

        let row_bytes = ninety_six();

        let (filtered, filters) = filter_rows_adaptive_with_bpp(&original, row_bytes, 3).unwrap();

        let restored = unfilter_rows_adaptive_with_bpp(&filtered, row_bytes, &filters, 3).unwrap();

        assert_eq!(original, restored);
        assert_eq!(filters.len(), original.len() / row_bytes);
    }

    fn ninety_six() -> usize {
        96
    }

    #[test]
    fn adaptive_rgba_round_trip() {
        let original: Vec<u8> = (0..4096).map(|i| ((i * 17 + i / 7) % 256) as u8).collect();

        let row_bytes = 256;

        let (filtered, filters) = filter_rows_adaptive(&original, row_bytes).unwrap();

        let restored = unfilter_rows_adaptive(&filtered, row_bytes, &filters).unwrap();

        assert_eq!(original, restored);
        assert_eq!(filters.len(), original.len() / row_bytes);
    }

    #[test]
    fn rejects_incomplete_rows() {
        assert!(matches!(
            filter_chunk(&[1, 2, 3], 4, Filter::None),
            Err(FilterError::IncompleteRows)
        ));
    }

    #[test]
    fn rejects_zero_row_width() {
        assert!(matches!(
            filter_chunk(&[1, 2, 3], 0, Filter::None),
            Err(FilterError::ZeroRowWidth)
        ));
    }

    #[test]
    fn rejects_zero_pixel_stride() {
        assert!(matches!(
            filter_chunk_with_bpp(&[1, 2, 3], 3, 0, Filter::None),
            Err(FilterError::ZeroBytesPerPixel)
        ));
    }

    #[test]
    fn rejects_invalid_pixel_alignment() {
        assert!(matches!(
            filter_chunk_with_bpp(&[1, 2, 3, 4], 4, 3, Filter::None),
            Err(FilterError::InvalidPixelAlignment)
        ));
    }

    #[test]
    fn adaptive_filtering_rejects_wrong_filter_count() {
        let data = vec![0u8; 512];

        let result = unfilter_rows_adaptive(&data, 256, &[Filter::Up]);

        assert!(result.is_err());
    }
}
