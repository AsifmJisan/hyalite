# Hyalite Architecture

The format is separated from the application.

- `hyalite-format`: parse and validate fixed header and CBOR directory types.
- `hyalite-codec`: canonical pixels, deterministic chunking, Zstandard, BLAKE3 dedup.
- `hyalite-crypto`: Argon2id, HKDF key separation, AES-GCM envelopes.
- `hyalite-core`: file reader/writer, random access, pool APIs.
- `hyalite-cli`: conversion, packing, listing, extraction, inspection, preview, verify.

Keep format parsing defensive. Never trust offsets, dimensions, KDF parameters,
decompressed lengths, or counts from an input file.
