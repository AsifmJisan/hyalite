# Hyalite v1 — Draft Specification

**Status:** Design draft; not yet frozen  
**Container extension:** `.hyl`  
**Byte order:** Little-endian for fixed-width integer fields  
**Magic:** `HYLT`

## 1. Goals

Hyalite v1 defines a single-file container that can hold one or more raster images.
It prioritises:

- random access to individual images and independently stored chunks;
- optional authenticated encryption;
- lossless preservation of canonical decoded pixel samples;
- content-based deduplication of identical chunks and images;
- extensible metadata and codec identifiers;
- streaming-friendly layout.

Hyalite v1 does not define lossy compression, animation semantics, layers, tiled
pyramids, or high-bit-depth pixel formats. The container reserves extension
points for future versions.

## 2. Terminology

- **Container:** The complete `.hyl` file.
- **Object:** A logical image stored in the container.
- **Chunk:** An independently compressed byte range referenced by one or more objects.
- **Directory:** The index describing objects, chunks, metadata, and storage locations.
- **Canonical pixel bytes:** The precisely defined pixel representation stored by v1.

## 3. V1 profile

- Pixel format: RGBA8, row-major, top-to-bottom, left-to-right.
- Colour interpretation: sRGB.
- Alpha: straight (unassociated) alpha.
- Compression: Zstandard frame per chunk, or raw storage when compression is not beneficial.
- Chunking: fixed 256 KiB segments of canonical pixel bytes, except the final segment.
- Hash: BLAKE3 over uncompressed chunk bytes.
- Directory serialization: CBOR.
- Encryption: optional AES-256-GCM.
- Password KDF: Argon2id.
- Key separation: HKDF-SHA256.

The exact image decoder behaviour, orientation normalisation, colour conversion,
and treatment of metadata must be specified by the implementation's conformance
tests before v1 is frozen.

## 4. File layout

A file consists of:

1. 128-byte public header;
2. chunk payload region;
3. directory region at the end of the file.

The header contains the directory offset and stored size, allowing a reader to
fetch the header and directory before fetching selected chunks. A writer MUST
write the final header only after the directory location and file size are known.

## 5. Public header

All offsets are byte offsets from the beginning of the file. All integers are
unsigned little-endian unless otherwise stated.

| Offset | Size | Field | Description |
|---:|---:|---|---|
| 0 | 4 | magic | ASCII `HYLT` |
| 4 | 2 | major | Major format version; v1 = 1 |
| 6 | 2 | minor | Minor format version; v1 initial draft = 0 |
| 8 | 4 | header_size | MUST be 128 for this profile |
| 12 | 4 | flags | Feature flags; unknown required flags MUST cause rejection |
| 16 | 8 | directory_offset | Absolute file offset of directory bytes |
| 24 | 8 | directory_size | Stored directory size, including GCM tag if encrypted |
| 32 | 8 | file_size | Total file size |
| 40 | 16 | file_id | Random identifier generated per container |
| 56 | 16 | kdf_salt | Random salt for encrypted containers; zero when unencrypted |
| 72 | 4 | kdf_id | 0 = none; 1 = Argon2id |
| 76 | 4 | kdf_memory_kib | Argon2id memory parameter |
| 80 | 4 | kdf_iterations | Argon2id time-cost parameter |
| 84 | 4 | kdf_parallelism | Argon2id parallelism parameter |
| 88 | 12 | directory_nonce | AES-GCM nonce; zero when unencrypted |
| 100 | 4 | header_crc32c | CRC32C over 128 header bytes with this field zeroed |
| 104 | 24 | reserved | MUST be zero in v1 |

The header is public and MUST NOT contain passwords or derived keys.

The CRC detects accidental damage; it is not a cryptographic authenticity check.
For encrypted containers, the complete final 128-byte header is also supplied as
AES-GCM additional authenticated data when encrypting/decrypting the directory.
Writers MUST calculate the CRC before directory encryption so the authenticated
header bytes are final and stable.

### 5.1 Flags

Draft assignments:

- bit 0: encryption enabled;
- bit 1: multiple image objects present;
- bits 2–31: reserved.

A reader MUST reject files that set unknown mandatory bits. The precise convention
for optional versus mandatory future flags must be fixed before v1 is frozen.

## 6. Directory

The directory is a CBOR map. It is plaintext when encryption is disabled and
AES-256-GCM ciphertext plus a 16-byte authentication tag when encryption is enabled.

The directory describes:

- container-level metadata;
- image objects;
- chunk records;
- references from each image to its ordered chunks;
- optional names and custom metadata.

### 6.1 Image identifiers

Every image has a required unsigned 64-bit numeric ID. IDs MUST be unique within
a container. Writers SHOULD allocate IDs starting at 0 and incrementing by 1.

An image MAY additionally have a human-readable UTF-8 name. Names are not
identifiers and MUST NOT be assumed unique. APIs may resolve a name only when
the match is unambiguous.

### 6.2 Image record

Each image record contains:

- numeric ID;
- optional name;
- width and height;
- pixel format identifier (RGBA8 in v1);
- ordered chunk references;
- standard metadata;
- optional custom metadata map.

### 6.3 Chunk record

Each chunk record contains:

- chunk ID;
- absolute file offset;
- stored size;
- uncompressed size;
- codec identifier (0 = raw, 1 = Zstandard);
- BLAKE3 hash of uncompressed bytes;
- encryption nonce when the container is encrypted.

Chunks MUST be independently decompressible. A reader MUST be able to retrieve
an image by reading only its directory record and the chunks it references.

For encrypted files, each chunk is independently AES-256-GCM encrypted. Each
nonce MUST be unique under its encryption key. Chunk authentication additional
data MUST bind at least the file ID, chunk ID, codec ID, and uncompressed size.

## 7. Chunking and deduplication

Canonical pixel bytes are concatenated in row-major order and divided into
256 KiB chunks. The final chunk may be shorter.

Writers MAY deduplicate chunks by matching both their BLAKE3 hash and their
uncompressed bytes. A hash match alone MUST NOT be treated as proof of equality.

Images with identical canonical pixel bytes naturally reference the same chunk
sequence and may be represented as separate image records referencing shared
chunks. This provides whole-image deduplication without a separate storage model.

The v1 fixed chunking profile is intentionally simple. Content-defined chunking
may be introduced by a future profile/version.

## 8. Compression

Each chunk is compressed independently. If compressed output is not smaller than
the raw chunk, the writer SHOULD store it using codec 0 (raw).

Codec 1 is a standard Zstandard frame. Decoders MUST enforce configured maximum
decompressed sizes and reject size mismatches to mitigate decompression bombs.

## 9. Encryption

Encryption is optional and applies to both the directory and every chunk payload.
The public header remains readable.

Password-based key derivation:

1. Generate a cryptographically random 16-byte salt.
2. Derive a 32-byte master key using Argon2id and the KDF parameters in the header.
3. Derive separate directory and chunk keys using HKDF-SHA256 with domain-separated
   context strings and the container file ID.

AES-256-GCM is used for directory and chunk encryption. Each encrypted object
uses a unique 96-bit nonce. The 16-byte GCM tag is stored with the ciphertext.

A writer MUST use a cryptographically secure random nonce source and MUST NOT
reuse a nonce with the same key. Readers MUST authenticate ciphertext before
releasing plaintext to callers.

KDF parameters are untrusted input. Readers MUST validate them against safe
implementation-defined minimum and maximum limits before performing derivation.

The directory's AES-GCM additional authenticated data is the complete 128-byte
header. Chunk additional authenticated data binds the chunk's identity and
interpretation fields. Exact byte encoding for chunk AAD must be fixed in the
frozen specification.

## 10. Random access and streaming

Readers MUST support:

- reading the fixed header;
- reading the directory independently;
- looking up an image by numeric ID;
- optionally looking up an image by unique name;
- fetching and decoding only referenced chunks.

The directory-at-end layout supports HTTP Range Requests. A remote reader can
fetch the header, then the directory, then selected chunks.

## 11. Metadata

Standard metadata includes image dimensions, pixel format, orientation-normalised
status, and optional descriptive fields such as creation time and ICC profile.

Custom metadata is an extensible CBOR map. Implementations MUST preserve unknown
custom metadata when copying or rewriting an object where practical.

For encrypted containers, all directory metadata is encrypted.

## 12. Error handling and validation

Readers MUST reject:

- invalid magic or unsupported major versions;
- invalid header size;
- out-of-file offsets or integer overflow;
- overlapping or out-of-bounds payload regions where prohibited;
- duplicate numeric image IDs;
- missing chunk references;
- invalid codec identifiers;
- decompressed-size mismatches;
- failed authentication tags;
- malformed CBOR;
- dimensions or allocation sizes exceeding configured limits.

Implementations SHOULD impose limits on image dimensions, object counts, directory
size, chunk count, and total decompressed bytes.

## 13. Compatibility and versioning

A reader for major version 1 MUST reject unsupported major versions. Minor-version
compatibility rules and extension handling must be finalised before the v1
specification is frozen.

This document is a draft. A stable release requires byte-level test vectors,
cryptographic test vectors, fuzzing, and at least two independent implementations
or a conformance suite capable of validating interoperability.
