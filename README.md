# Hyalite

![Hyalite](assets/branding/hyalite-logo-original.jpeg)

**A next-generation image container built around flexibility, random access, and efficient lossless compression.**

Hyalite is an experimental image format designed to go beyond storing a single compressed image. Its long-term goal is to provide a flexible container for multiple images, animation, layers, metadata, and optional encryption.

The project is currently focused on its binary format, lossless pixel storage, chunk-based architecture, and predictive compression.

> **Status: Experimental — under active development.**
>
> The format and its compression strategies are not yet finalized. Compatibility and performance guarantees should not be expected.

## Goals

Hyalite aims to provide:

- **Flexible containers:** Support multiple images and, eventually, animation, layers, thumbnails, and metadata.
- **Random access:** Retrieve individual images and chunks without decoding the entire file.
- **Lossless storage:** Preserve original decoded pixel data exactly.
- **Efficient compression:** Explore predictive filtering and adaptive compression strategies.
- **Optional encryption:** Protect image data with modern cryptographic techniques.
- **Developer-friendly tooling:** Provide libraries, command-line tools, and integrations across programming languages.

## Current Implementation

The project is written in Rust and organized as a Cargo workspace.

| Component | Purpose |
|---|---|
| `hyalite-format` | Binary format structures, headers, directories, and validation |
| `hyalite-codec` | Pixel handling, chunking, compression, filtering, and deduplication |
| `hyalite-core` | Container reading and writing |
| `hyalite-crypto` | Cryptographic implementation groundwork |
| `hyalite-cli` | Command-line interface |
| `hyalite-viewer` | Desktop image viewer with viewport-based AI upscaling |

### Implemented

- Fixed-size binary header with validation and CRC32C.
- CBOR-based image directory.
- Chunk-based image storage.
- Zstandard compression with raw-data fallback.
- BLAKE3 chunk hashing and deduplication groundwork.
- Lossless image decoding and reconstruction.
- Image listing, inspection, extraction, and verification.
- Predictive filters: None, Sub, Up, Average, and Paeth.
- Adaptive per-row filtering.
- Experimental hybrid per-chunk filter selection.
- RGB8 optimization for fully opaque images.
- Desktop image viewer with zooming, panning, and fit-to-window support.
- Viewport-based AI image enhancement using Real-ESRGAN.
- Tile-based enhancement with background processing and progress reporting.
- Bundled Windows Real-ESRGAN runtime and model.

### Under Investigation

- Improved compression strategies and color transforms.
- Automatic pixel representation selection.
- Chunk-size optimization.
- Compression performance across diverse image categories.
- Optional encryption and key management.
- Multi-image workflows and advanced container features.

## Desktop Viewer

Hyalite includes a native desktop image viewer built with Rust and egui.

### Features

- Image loading and viewing.
- Zooming, panning, and fit-to-window display.
- Viewport-based AI image enhancement.
- Tile-based 4× upscaling using Real-ESRGAN.
- Background processing with progress reporting.
- Bundled Windows AI upscaling runtime.

AI enhancement is an optional viewer feature. It does not alter Hyalite's underlying image container format.

### Running the Viewer

```bash
cargo run --release -p hyalite-viewer

## Compression Research

Hyalite uses independently compressed chunks as its underlying compression primitive.

The current experimental encoder evaluates multiple predictive filtering strategies and selects the most effective candidate for each chunk.

Supported predictors:

- None
- Sub
- Up
- Average
- Paeth
- Adaptive per-row filtering

The current experiments use Zstandard compression.

### Opaque Image Optimization

Opaque RGBA images do not need an alpha channel. Hyalite's experimental RGB8 path removes that redundant channel and reconstructs alpha as 255 during decoding.

In initial experiments, RGB8 hybrid compression produced smaller outputs than the corresponding RGBA hybrid implementation across three test images.

| Image | RGBA hybrid | RGB8 hybrid | Size improvement |
|---|---:|---:|---:|
| test.png | 1,775,995 B | 1,619,220 B | 8.82% |
| test1.png | 24,188,066 B | 21,789,960 B | 9.92% |
| test2.png | 533,621 B | 478,494 B | 10.33% |

All three RGB8 results passed byte-for-byte reconstruction checks.

These are preliminary results from a small test corpus, not universal compression guarantees or comparisons against established image formats.

## Building

Requirements:

- Rust toolchain
- Cargo

Clone the repository:

```bash
git clone <repository-url>
cd hyalite
```

Build:

```bash
cargo build --release
```

Run the CLI help:

```bash
cargo run --release -p hyalite -- --help
```

Run the test suite:

```bash
cargo test --workspace
```

## Benchmarking

Run the experimental predictive filtering benchmark:

```bash
cargo run --release -p hyalite -- benchmark ./test.png
```

The benchmark evaluates multiple filters and compression configurations, measures encoding and decoding performance, and verifies lossless reconstruction.

## Roadmap

- [x] Initial binary container architecture
- [x] Header and directory structures
- [x] Basic lossless reader and writer
- [x] Zstandard chunk compression
- [x] Predictive filtering implementation
- [x] Experimental hybrid chunk selection
- [x] Initial RGB8 compression experiments
- [ ] Broader image benchmark corpus
- [ ] Transparency edge-case validation
- [ ] Comparisons against established lossless image formats
- [ ] Production-oriented compression strategy
- [ ] Stable format specification
- [ ] Encryption implementation
- [ ] Multi-image container support
- [ ] Animation and layer support
- [ ] SDKs and browser integration

## Design Philosophy

Hyalite is being developed with a container-first approach.

Compression is important, but it is only one part of the format. The underlying architecture is intended to make image data accessible, extensible, and independently manageable.

The priority is correctness and a well-defined format before optimization and ecosystem expansion.

### Powered by Real-ESRGAN

Hyalite's AI upscaling functionality uses
[Real-ESRGAN-ncnn-vulkan](https://github.com/xinntao/Real-ESRGAN-ncnn-vulkan),
developed by Xintao Wang.

This project provides an ncnn-based Vulkan implementation of
[Real-ESRGAN](https://github.com/xinntao/Real-ESRGAN),
building substantially upon
[realsr-ncnn-vulkan](https://github.com/nihui/realsr-ncnn-vulkan)
by nihui.

Hyalite currently bundles the Windows portable runtime from
[Real-ESRGAN v0.2.5.0](https://github.com/xinntao/Real-ESRGAN/releases/tag/v0.2.5.0).

Hyalite's own contribution includes the Rust integration,
viewport-based tile processing, background execution,
progress reporting, and desktop viewer interface.

**Hyalite is an independent project and is not affiliated with
or endorsed by the Real-ESRGAN developers.**

See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)
and the `LICENSES/` directory for third-party acknowledgements
and applicable license texts.

## License

To be determined.

