use std::{error::Error, fs::File};

use clap::{Parser, Subcommand};

use hyalite_codec::pixels::PixelData;
use hyalite_core::{reader::HyaliteReader, writer::write_image};

#[derive(Debug, Parser)]
#[command(name = "hyalite", version, about = "Hyalite image container tools")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Convert one image into a Hyalite container.
    Convert { input: String, output: String },

    /// Pack a directory of images into a Hyalite pool.
    Pack {
        input: String,
        #[arg(short, long)]
        output: String,
    },

    /// List images in a Hyalite container.
    List { input: String },

    /// Inspect the Hyalite container structure.
    Inspect { input: String },

    /// Extract an image by numeric ID.
    Extract {
        input: String,
        #[arg(long)]
        id: u64,
        #[arg(short, long)]
        output: String,
    },

    /// Preview an image in the terminal.
    Preview {
        input: String,
        #[arg(long)]
        id: u64,
    },

    /// Verify container structure and integrity.
    Verify { input: String },

    /// Benchmark compression strategies on an image.
    Benchmark { input: String },
}

fn main() -> Result<(), Box<dyn Error>> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Convert { input, output } => {
            let decoded = image::open(&input)?.to_rgba8();

            let pixels = PixelData::new(decoded.width(), decoded.height(), decoded.into_raw())?;

            let mut file = File::create(&output)?;

            write_image(&mut file, 1, None, &pixels)?;

            println!("Successfully converted image!");
            println!("Input:  {input}");
            println!("Output: {output}");
            println!("Image ID: 1");
            println!("Dimensions: {} x {}", pixels.width, pixels.height);
            println!("Pixel data: {} bytes", pixels.byte_len());
        }

        Commands::Extract { input, id, output } => {
            let file = File::open(&input)?;
            let mut reader = HyaliteReader::open(file)?;

            let pixels = reader.read_image(id)?;

            let image = image::RgbaImage::from_raw(pixels.width, pixels.height, pixels.data)
                .ok_or("Could not construct output image")?;

            image.save(&output)?;

            println!("Successfully extracted image!");
            println!("Container: {input}");
            println!("Output: {output}");
            println!("Image ID: {id}");
        }

        Commands::List { input } => {
            let file = File::open(&input)?;
            let reader = HyaliteReader::open(file)?;

            println!("Images in {input}:");

            for image in reader.images() {
                println!(
                    "  ID: {} | {} x {} | {}",
                    image.id,
                    image.width,
                    image.height,
                    image.name.as_deref().unwrap_or("(unnamed)")
                );
            }
        }

        Commands::Inspect { input } => {
            let file = File::open(&input)?;
            let reader = HyaliteReader::open(file)?;

            println!("Hyalite Container");
            println!("-------------");
            println!("Version: {}.{}", reader.header.major, reader.header.minor);
            println!("File size: {} bytes", reader.header.file_size);
            println!("Directory offset: {}", reader.header.directory_offset);
            println!("Directory size: {} bytes", reader.header.directory_size);
            println!("Images: {}", reader.directory.images.len());
            println!("Chunks: {}", reader.directory.chunks.len());
            println!("Encrypted: {}", reader.header.flags & 1 != 0);
        }

        Commands::Verify { input } => {
            let file = File::open(&input)?;
            let mut reader = HyaliteReader::open(file)?;

            let image_ids: Vec<u64> = reader.images().iter().map(|image| image.id).collect();

            for id in &image_ids {
                reader.read_image(*id)?;
                println!("Image {id}: OK");
            }

            println!("Container verification successful.");
        }

        Commands::Pack { .. } => {
            return Err("Pack is not implemented yet.".into());
        }

        Commands::Preview { .. } => {
            return Err("Preview is not implemented yet.".into());
        }

        Commands::Benchmark { input } => {
            benchmark_image(&input)?;
        }
    }

    Ok(())
}

fn benchmark_image(input: &str) -> Result<(), Box<dyn Error>> {
    use std::time::Instant;

    use hyalite_codec::{
        chunking::CHUNK_SIZE,
        filtering::{
            Filter, filter_chunk, filter_rows_adaptive, unfilter_chunk, unfilter_rows_adaptive,
        },
    };

    let source_size = std::fs::metadata(input)?.len();
    let decoded = image::open(input)?.to_rgba8();

    let width = decoded.width() as usize;
    let height = decoded.height() as usize;

    // E0: Image characteristics.
    let mut opaque = true;
    let mut transparent = true;
    let mut grayscale = true;
    let mut unique_colors = std::collections::HashSet::new();

    for pixel in decoded.pixels() {
        let [r, g, b, a] = pixel.0;

        if a != 255 {
            opaque = false;
        }

        if a != 0 {
            transparent = false;
        }

        if r != g || g != b {
            grayscale = false;
        }

        unique_colors.insert([r, g, b, a]);
    }
    let row_bytes = width.checked_mul(4).ok_or("Image row size overflow")?;
    let pixels = decoded.into_raw();

    let rows_per_chunk = (CHUNK_SIZE / row_bytes).max(1);
    let chunk_bytes = rows_per_chunk
        .checked_mul(row_bytes)
        .ok_or("Chunk size overflow")?;

    let chunks: Vec<&[u8]> = pixels.chunks(chunk_bytes).collect();

    let raw_size = pixels.len();
    let levels = [3, 9, 19];

    println!("Hyalite Predictive Filtering Benchmark");
    println!("==================================");
    println!("Input:              {input}");
    println!("Original file:      {source_size} bytes");
    println!("Dimensions:         {width} x {height}");
    println!("Raw RGBA8:          {raw_size} bytes");
    println!("Image row:          {row_bytes} bytes");
    println!("Rows per chunk:     {rows_per_chunk}");
    println!("Actual chunk size:  {} bytes maximum", chunk_bytes);
    println!("Chunks:             {}", chunks.len());
    println!();
    println!();
    println!("Image Characteristics");
    println!("=====================");
    println!(
        "Alpha:              {}",
        if opaque {
            "Fully opaque"
        } else if transparent {
            "Fully transparent"
        } else {
            "Variable alpha"
        }
    );
    println!("Grayscale:          {}", grayscale);
    println!("Unique RGBA colors: {}", unique_colors.len());
    println!(
        "Color diversity:    {:.4}%",
        unique_colors.len() as f64 / (width * height) as f64 * 100.0
    );

    println!(
        "{:<10} {:>5} {:>13} {:>13} {:>13} {:>13}",
        "Filter", "Level", "Effective", "Encode ms", "Decode ms", "Ratio"
    );
    println!("{}", "-".repeat(76));

    for filter in Filter::ALL {
        for level in levels {
            let encode_start = Instant::now();

            let mut stored_chunks = Vec::with_capacity(chunks.len());
            let mut effective_size = 0usize;

            for chunk in &chunks {
                let filtered = filter_chunk(chunk, row_bytes, filter)?;
                let compressed = zstd::bulk::compress(&filtered, level)?;

                if compressed.len() < chunk.len() {
                    effective_size += compressed.len();
                    stored_chunks.push(Some(compressed));
                } else {
                    effective_size += chunk.len();
                    stored_chunks.push(None);
                }
            }

            let encode_time = encode_start.elapsed();

            let decode_start = Instant::now();
            let mut verified_bytes = 0usize;

            for (index, original_chunk) in chunks.iter().enumerate() {
                let filtered = match &stored_chunks[index] {
                    Some(compressed) => zstd::bulk::decompress(compressed, original_chunk.len())?,
                    None => {
                        // Raw fallback stores the original, unfiltered pixels.
                        original_chunk.to_vec()
                    }
                };

                let restored = match &stored_chunks[index] {
                    Some(_) => unfilter_chunk(&filtered, row_bytes, filter)?,
                    None => filtered,
                };

                if restored.as_slice() != *original_chunk {
                    return Err(format!(
                        "Verification failed: filter {}, level {}, chunk {}",
                        filter.name(),
                        level,
                        index
                    )
                    .into());
                }

                verified_bytes += restored.len();
            }

            let decode_time = decode_start.elapsed();
            let ratio = effective_size as f64 / raw_size as f64 * 100.0;

            println!(
                "{:<10} {:>5} {:>10} B {:>10.2} {:>10.2} {:>10.2}%",
                filter.name(),
                level,
                effective_size,
                encode_time.as_secs_f64() * 1000.0,
                decode_time.as_secs_f64() * 1000.0,
                ratio
            );

            assert_eq!(verified_bytes, raw_size);
        }
    }

    // Adaptive per-row filtering benchmark.
    println!();
    println!("Adaptive Per-Row Filtering");
    println!("==========================");

    println!(
        "{:<10} {:>5} {:>13} {:>13} {:>13} {:>13}",
        "Filter", "Level", "Effective", "Encode ms", "Decode ms", "Ratio"
    );
    println!("{}", "-".repeat(76));

    for level in levels {
        let encode_start = Instant::now();

        // Each entry stores compressed data and the filter
        // selected for every row in that chunk.
        let mut stored_chunks = Vec::with_capacity(chunks.len());
        let mut effective_size = 0usize;

        for chunk in &chunks {
            let (filtered, filters) = filter_rows_adaptive(chunk, row_bytes)?;

            let compressed = zstd::bulk::compress(&filtered, level)?;

            // One byte per row for filter metadata.
            let metadata_size = filters.len();

            if compressed.len() + metadata_size < chunk.len() {
                effective_size += compressed.len() + metadata_size;
                stored_chunks.push(Some((compressed, filters)));
            } else {
                // Raw fallback stores original pixels.
                effective_size += chunk.len();
                stored_chunks.push(None);
            }
        }

        let encode_time = encode_start.elapsed();

        let decode_start = Instant::now();
        let mut verified_bytes = 0usize;

        for (index, original_chunk) in chunks.iter().enumerate() {
            let restored = match &stored_chunks[index] {
                Some((compressed, filters)) => {
                    let filtered = zstd::bulk::decompress(compressed, original_chunk.len())?;

                    unfilter_rows_adaptive(&filtered, row_bytes, filters)?
                }
                None => original_chunk.to_vec(),
            };

            if restored.as_slice() != *original_chunk {
                return Err(format!(
                    "Adaptive verification failed: level {}, chunk {}",
                    level, index
                )
                .into());
            }

            verified_bytes += restored.len();
        }

        let decode_time = decode_start.elapsed();
        let ratio = effective_size as f64 / raw_size as f64 * 100.0;

        println!(
            "{:<10} {:>5} {:>10} B {:>10.2} {:>10.2} {:>10.2}%",
            "Adaptive",
            level,
            effective_size,
            encode_time.as_secs_f64() * 1000.0,
            decode_time.as_secs_f64() * 1000.0,
            ratio
        );

        assert_eq!(verified_bytes, raw_size);
    }

    // Hybrid per-chunk filter selection benchmark.
    println!();
    println!("Hybrid Per-Chunk Filter Selection");
    println!("=================================");

    let level = 3;
    let encode_start = Instant::now();

    let mut selected_counts = [0usize; 6];
    let mut raw_chunks = 0usize;

    // (compressed data, adaptive filters, fixed filter)
    let mut hybrid_chunks = Vec::with_capacity(chunks.len());
    let mut effective_size = 0usize;

    for chunk in &chunks {
        let mut best_size = chunk.len();
        let mut best_data = None;
        let mut best_fixed_filter = None;
        let mut best_adaptive_filters = None;
        let mut best_strategy = None;

        // Try all five fixed filters.
        for (filter_index, filter) in Filter::ALL.iter().enumerate() {
            let filtered = filter_chunk(chunk, row_bytes, *filter)?;
            let compressed = zstd::bulk::compress(&filtered, level)?;
            let candidate_size = compressed.len() + 1;

            if candidate_size < best_size {
                best_size = candidate_size;
                best_data = Some(compressed);
                best_fixed_filter = Some(*filter);
                best_adaptive_filters = None;
                best_strategy = Some(filter_index);
            }
        }

        // Try adaptive per-row filtering.
        let (filtered, filters) = filter_rows_adaptive(chunk, row_bytes)?;

        let compressed = zstd::bulk::compress(&filtered, level)?;
        let candidate_size = compressed.len() + filters.len();

        if candidate_size < best_size {
            best_size = candidate_size;
            best_data = Some(compressed);
            best_fixed_filter = None;
            best_adaptive_filters = Some(filters);
            best_strategy = Some(5);
        }

        effective_size += best_size;

        match best_data {
            Some(compressed) => {
                let strategy = best_strategy.unwrap();
                selected_counts[strategy] += 1;

                hybrid_chunks.push(Some((compressed, best_adaptive_filters, best_fixed_filter)));
            }
            None => {
                raw_chunks += 1;
                hybrid_chunks.push(None);
            }
        }
    }

    let encode_time = encode_start.elapsed();

    // Decode and verify.
    let decode_start = Instant::now();
    let mut verified_bytes = 0usize;

    for (index, original_chunk) in chunks.iter().enumerate() {
        let restored = match &hybrid_chunks[index] {
            Some((compressed, adaptive_filters, fixed_filter)) => {
                let filtered = zstd::bulk::decompress(compressed, original_chunk.len())?;

                match (adaptive_filters, fixed_filter) {
                    (Some(filters), None) => unfilter_rows_adaptive(&filtered, row_bytes, filters)?,
                    (None, Some(filter)) => unfilter_chunk(&filtered, row_bytes, *filter)?,
                    _ => return Err("Invalid hybrid filter metadata".into()),
                }
            }
            None => original_chunk.to_vec(),
        };

        if restored.as_slice() != *original_chunk {
            return Err(format!("Hybrid verification failed: chunk {}", index).into());
        }

        verified_bytes += restored.len();
    }

    let decode_time = decode_start.elapsed();
    let ratio = effective_size as f64 / raw_size as f64 * 100.0;

    println!("Zstd level:         {level}");
    println!("Effective size:     {effective_size} bytes");
    println!(
        "Encode time:        {:.2} ms",
        encode_time.as_secs_f64() * 1000.0
    );
    println!(
        "Decode time:        {:.2} ms",
        decode_time.as_secs_f64() * 1000.0
    );
    println!("Ratio:              {:.2}%", ratio);

    println!();
    println!("Selected strategies:");

    for (name, count) in ["None", "Sub", "Up", "Average", "Paeth", "Adaptive"]
        .iter()
        .zip(selected_counts)
    {
        println!("  {:<10} {}", name, count);
    }

    println!("  {:<10} {}", "Raw", raw_chunks);

    assert_eq!(verified_bytes, raw_size);

    // Per-chunk best fixed-filter oracle.
    println!();
    println!("Per-Chunk Best Fixed Filter (Oracle)");
    println!("====================================");

    let level = 3;
    let encode_start = Instant::now();

    // Some = (compressed bytes, selected filter).
    // None = raw original pixels.
    let mut stored_chunks: Vec<Option<(Vec<u8>, Filter)>> = Vec::with_capacity(chunks.len());

    let mut effective_size = 0usize;
    let mut filter_counts = [0usize; 5];
    let mut raw_chunks = 0usize;

    for chunk in &chunks {
        let mut best: Option<(Vec<u8>, Filter)> = None;

        for filter in Filter::ALL {
            let filtered = filter_chunk(chunk, row_bytes, filter)?;
            let compressed = zstd::bulk::compress(&filtered, level)?;

            let is_better = best
                .as_ref()
                .map_or(true, |(current, _)| compressed.len() < current.len());

            if is_better {
                best = Some((compressed, filter));
            }
        }

        match best {
            Some((compressed, filter)) if compressed.len() + 1 < chunk.len() => {
                // One byte per chunk for the selected filter ID.
                effective_size += compressed.len() + 1;
                stored_chunks.push(Some((compressed, filter)));
                filter_counts[Filter::ALL
                    .iter()
                    .position(|candidate| *candidate == filter)
                    .unwrap()] += 1;
            }
            _ => {
                effective_size += chunk.len();
                stored_chunks.push(None);
                raw_chunks += 1;
            }
        }
    }

    let encode_time = encode_start.elapsed();

    // Decode and verify every chunk.
    let decode_start = Instant::now();
    let mut verified_bytes = 0usize;

    for (index, original_chunk) in chunks.iter().enumerate() {
        let restored = match &stored_chunks[index] {
            Some((compressed, filter)) => {
                let filtered = zstd::bulk::decompress(compressed, original_chunk.len())?;

                unfilter_chunk(&filtered, row_bytes, *filter)?
            }
            None => original_chunk.to_vec(),
        };

        if restored.as_slice() != *original_chunk {
            return Err(format!("Oracle verification failed: chunk {}", index).into());
        }

        verified_bytes += restored.len();
    }

    let decode_time = decode_start.elapsed();
    let ratio = effective_size as f64 / raw_size as f64 * 100.0;

    println!("Zstd level:         {level}");
    println!("Effective size:     {effective_size} bytes");
    println!(
        "Encode time:        {:.2} ms",
        encode_time.as_secs_f64() * 1000.0
    );
    println!(
        "Decode time:        {:.2} ms",
        decode_time.as_secs_f64() * 1000.0
    );
    println!("Ratio:              {:.2}%", ratio);

    assert_eq!(verified_bytes, raw_size);

    println!();
    println!("Selected filters:");

    for (filter, count) in Filter::ALL.iter().zip(filter_counts) {
        println!("  {:<10} {}", filter.name(), count);
    }

    println!("  {:<10} {}", "Raw", raw_chunks);
    benchmark_rgb_hybrid(&pixels, width, height)?;
    println!();
    println!("All configurations passed byte-for-byte verification.");

    Ok(())
}

fn benchmark_rgb_hybrid(
    rgba_pixels: &[u8],
    width: usize,
    height: usize,
) -> Result<(), Box<dyn Error>> {
    use std::time::Instant;

    use hyalite_codec::chunking::CHUNK_SIZE;
    use hyalite_codec::filtering::{
        Filter, filter_chunk_with_bpp, filter_rows_adaptive_with_bpp, unfilter_chunk_with_bpp,
        unfilter_rows_adaptive_with_bpp,
    };

    let expected_rgba_size = width
        .checked_mul(height)
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or("RGBA size overflow")?;

    if rgba_pixels.len() != expected_rgba_size {
        return Err("Invalid RGBA input size".into());
    }

    // RGB8 is lossless only when every alpha value is 255.
    let fully_opaque = rgba_pixels.chunks_exact(4).all(|pixel| pixel[3] == 255);

    println!();
    println!("RGB-Only Hybrid Compression");
    println!("===========================");

    if !fully_opaque {
        println!("Pixel format:       RGBA8 required");
        println!("RGB8 eligibility:   SKIPPED");
        println!("Reason:             Image contains transparency");
        println!("Alpha preservation: REQUIRED");
        return Ok(());
    }

    let row_bytes = width.checked_mul(3).ok_or("RGB row size overflow")?;
    let raw_size = width
        .checked_mul(height)
        .and_then(|pixels| pixels.checked_mul(3))
        .ok_or("RGB size overflow")?;

    if row_bytes == 0 {
        return Err("RGB row size cannot be zero".into());
    }

    // Remove the fully opaque alpha channel.
    let mut rgb_pixels = Vec::with_capacity(raw_size);

    for pixel in rgba_pixels.chunks_exact(4) {
        rgb_pixels.extend_from_slice(&pixel[..3]);
    }

    let rows_per_chunk = (CHUNK_SIZE / row_bytes).max(1);
    let chunk_bytes = rows_per_chunk
        .checked_mul(row_bytes)
        .ok_or("RGB chunk size overflow")?;

    let chunks: Vec<&[u8]> = rgb_pixels.chunks(chunk_bytes).collect();

    println!("Pixel format:       RGB8");
    println!("Bytes per pixel:    3");
    println!("Raw RGB size:       {raw_size} bytes");
    println!("Raw RGBA size:      {} bytes", rgba_pixels.len());
    println!("Bytes eliminated:   {} bytes", rgba_pixels.len() - raw_size);
    println!("Rows per chunk:     {rows_per_chunk}");
    println!("Chunks:             {}", chunks.len());

    let level = 3;
    let encode_start = Instant::now();

    let mut selected_counts = [0usize; 6];
    let mut raw_chunks = 0usize;

    // (compressed data, adaptive filters, fixed filter)
    let mut stored_chunks = Vec::with_capacity(chunks.len());
    let mut effective_size = 0usize;

    for chunk in &chunks {
        let mut best_size = chunk.len();
        let mut best_data = None;
        let mut best_fixed_filter = None;
        let mut best_adaptive_filters = None;
        let mut best_strategy = None;

        // Five fixed predictors.
        for (filter_index, filter) in Filter::ALL.iter().enumerate() {
            let filtered = filter_chunk_with_bpp(chunk, row_bytes, 3, *filter)?;
            let compressed = zstd::bulk::compress(&filtered, level)?;
            let candidate_size = compressed.len() + 1;

            if candidate_size < best_size {
                best_size = candidate_size;
                best_data = Some(compressed);
                best_fixed_filter = Some(*filter);
                best_adaptive_filters = None;
                best_strategy = Some(filter_index);
            }
        }

        // Adaptive per-row predictor.
        let (filtered, filters) = filter_rows_adaptive_with_bpp(chunk, row_bytes, 3)?;
        let compressed = zstd::bulk::compress(&filtered, level)?;
        let candidate_size = compressed.len() + filters.len();

        if candidate_size < best_size {
            best_size = candidate_size;
            best_data = Some(compressed);
            best_fixed_filter = None;
            best_adaptive_filters = Some(filters);
            best_strategy = Some(5);
        }

        effective_size += best_size;

        match best_data {
            Some(compressed) => {
                selected_counts[best_strategy.unwrap()] += 1;
                stored_chunks.push(Some((compressed, best_adaptive_filters, best_fixed_filter)));
            }
            None => {
                raw_chunks += 1;
                stored_chunks.push(None);
            }
        }
    }

    let encode_time = encode_start.elapsed();

    // Decode RGB chunks.
    let decode_start = Instant::now();
    let mut restored_rgb = Vec::with_capacity(raw_size);

    for (index, original_chunk) in chunks.iter().enumerate() {
        let restored = match &stored_chunks[index] {
            Some((compressed, adaptive_filters, fixed_filter)) => {
                let filtered = zstd::bulk::decompress(compressed, original_chunk.len())?;

                match (adaptive_filters, fixed_filter) {
                    (Some(filters), None) => {
                        unfilter_rows_adaptive_with_bpp(&filtered, row_bytes, filters, 3)?
                    }
                    (None, Some(filter)) => {
                        unfilter_chunk_with_bpp(&filtered, row_bytes, 3, *filter)?
                    }
                    _ => return Err("Invalid RGB hybrid filter metadata".into()),
                }
            }
            None => original_chunk.to_vec(),
        };

        if restored.as_slice() != *original_chunk {
            return Err(format!("RGB verification failed: chunk {}", index).into());
        }

        restored_rgb.extend_from_slice(&restored);
    }

    // Reconstruct the original RGBA8 image.
    let mut reconstructed_rgba = Vec::with_capacity(rgba_pixels.len());

    for pixel in restored_rgb.chunks_exact(3) {
        reconstructed_rgba.extend_from_slice(pixel);
        reconstructed_rgba.push(255);
    }

    let decode_time = decode_start.elapsed();

    if reconstructed_rgba != rgba_pixels {
        return Err("RGB-to-RGBA reconstruction failed byte-for-byte verification".into());
    }

    let ratio = effective_size as f64 / raw_size as f64 * 100.0;

    println!();
    println!("Zstd level:         {level}");
    println!("Effective size:     {effective_size} bytes");
    println!(
        "Encode time:        {:.2} ms",
        encode_time.as_secs_f64() * 1000.0
    );
    println!(
        "Decode time:        {:.2} ms",
        decode_time.as_secs_f64() * 1000.0
    );
    println!("Ratio:              {:.2}%", ratio);

    println!();
    println!("Selected strategies:");

    for (name, count) in ["None", "Sub", "Up", "Average", "Paeth", "Adaptive"]
        .iter()
        .zip(selected_counts)
    {
        println!("  {:<10} {}", name, count);
    }

    println!("  {:<10} {}", "Raw", raw_chunks);

    println!();
    println!("RGBA reconstruction: BYTE-EXACT");
    println!(
        "Total reduction versus raw RGBA: {:.2}%",
        (1.0 - effective_size as f64 / rgba_pixels.len() as f64) * 100.0
    );

    Ok(())
}
