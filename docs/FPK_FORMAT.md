# FlashPack Native Archive Format (`.fpk`) Specification

**Version:** `1` (`u16` major = `1`, `u16` minor = `0`)  
**Status:** Draft V1 implementation specification  
**Byte order:** Little-endian for all multi-byte integers

---

## 1. Design Goals

1. **Explicit identification & versioning:** Unambiguous 8-byte magic header + format version so unsupported or non-FPK files fail immediately.
2. **Bounded memory & allocation safety:** Every section offset, entry count, path length, and chunk size is bounds-checked against the actual file length and configurable safety limits before any buffer allocation.
3. **Independently decompressible chunks:** Large files are split into fixed-size raw chunks (default 1 MiB, configurable 64 KiB – 16 MiB). Each chunk is compressed independently with Zstandard (`zstd`) and hashed with BLAKE3, enabling parallel compression/decompression via Rayon and selective single-file extraction without reading unrelated payloads.
4. **Metadata separated from payloads:** File manifest and chunk table live in well-bounded sections so inspection (`inspect_archive`) reads only header, manifest, and chunk table without decompressing payloads.
5. **Strong integrity:** Every chunk stores a 32-byte BLAKE3 digest of its uncompressed payload, every file stores its total uncompressed BLAKE3 digest, and the footer stores a BLAKE3 digest over the header + chunk table + manifest.

---

## 2. Binary Layout

```text
+-------------------------------------------------------+  offset 0
| Header (64 bytes, fixed)                              |
+-------------------------------------------------------+  offset 64
| Compressed Chunk Payloads (variable, sequential)      |
|   [Chunk 0 bytes] [Chunk 1 bytes] ... [Chunk N-1]     |
+-------------------------------------------------------+  chunk_table_offset
| Chunk Table (N * 64 bytes, fixed per entry)           |
+-------------------------------------------------------+  manifest_offset
| File Manifest (serialized entry records)              |
+-------------------------------------------------------+  footer_offset
| Footer (56 bytes, fixed)                              |
+-------------------------------------------------------+  EOF
```

*Note on streaming single-pass writing:* Placing compressed chunk payloads immediately after the 64-byte header allows the writer to stream chunks sequentially to disk (even in parallel out-of-order completion written to known offsets or ordered queue) without buffering the entire archive in RAM, and then write the Chunk Table, Manifest, and Footer at the end!

---

## 3. Section Definitions

### 3.1 Header (64 bytes, fixed)

| Offset | Size | Type | Field | Description |
|---:|---:|---|---|---|
| 0 | 8 | `[u8; 8]` | `magic` | ASCII `FPKARCH\0` (`[0x46, 0x50, 0x4B, 0x41, 0x52, 0x43, 0x48, 0x00]`) |
| 8 | 2 | `u16` | `version_major` | Must be `1` |
| 10 | 2 | `u16` | `version_minor` | `0` for V1 |
| 12 | 4 | `u32` | `flags` | Bitflags (bit 0: zstd compression enabled; remaining bits reserved, must be `0`) |
| 16 | 4 | `u32` | `chunk_size` | Nominal uncompressed chunk size in bytes (65,536 to 16,777,216) |
| 20 | 4 | `u32` | `reserved` | Must be `0` |
| 24 | 8 | `u64` | `chunk_count` | Number of entries in the Chunk Table |
| 32 | 8 | `u64` | `entry_count` | Number of entries in the File Manifest |
| 40 | 8 | `u64` | `chunk_table_offset` | Absolute byte offset of Chunk Table |
| 48 | 8 | `u64` | `manifest_offset` | Absolute byte offset of File Manifest |
| 56 | 8 | `u64` | `footer_offset` | Absolute byte offset of Footer |

### 3.2 Chunk Table (`chunk_count * 64` bytes)

Each `ChunkRecord` is 64 bytes:

| Offset | Size | Type | Field | Description |
|---:|---:|---|---|---|
| 0 | 8 | `u64` | `payload_offset` | Absolute file offset of chunk payload (`>= 64`) |
| 8 | 8 | `u64` | `compressed_size` | Stored byte length in archive |
| 16 | 8 | `u64` | `uncompressed_size` | Original byte length (`<= chunk_size`) |
| 24 | 2 | `u16` | `codec` | `0` = raw (stored), `1` = Zstandard (`zstd`) |
| 26 | 2 | `u16` | `flags` | Reserved (`0`) |
| 28 | 4 | `u32` | `reserved` | Reserved (`0`) |
| 32 | 32 | `[u8; 32]` | `blake3_uncompressed` | BLAKE3 digest of the uncompressed chunk bytes |

*Fallback rule:* If Zstandard output is larger than or equal to raw input (e.g., already-compressed media), the writer may store `codec = 0` (raw) with `compressed_size == uncompressed_size`.

### 3.3 File Manifest

Starts with a 4-byte `u32` `manifest_codec` (`0` = raw binary, `1` = zstd-compressed binary) and `u32` `manifest_uncompressed_len`, followed by sequential `EntryRecord` items (`entry_count` items total).

Each decoded `EntryRecord`:
- `kind`: `u8` (`0` = regular file, `1` = directory)
- `flags`: `u8` (bit `0`: has modified timestamp)
- `permissions`: `u32` (POSIX mode or normalized permissions; `0` if unused)
- `modified_unix_secs`: `i64` (seconds since Unix epoch, `0` if unset)
- `path_len`: `u16` (UTF-8 relative path bytes; forward slashes `/` only; `1..=4096`)
- `path`: `[u8; path_len]` (must pass strict relative path validation; no `..`, no leading `/`, no drive letters, no NUL bytes)
- `uncompressed_size`: `u64` (`0` for directories and empty files)
- `file_blake3`: `[u8; 32]` (BLAKE3 digest of full uncompressed file; all-zero for directories)
- `chunk_span_count`: `u32` (`0` for directories and empty files)
- `chunk_indices`: `[u32; chunk_span_count]` (indices into the Chunk Table; every index `< chunk_count`)

### 3.4 Footer (56 bytes, fixed, at EOF)

| Offset | Size | Type | Field | Description |
|---:|---:|---|---|---|
| 0 | 8 | `[u8; 8]` | `footer_magic` | ASCII `FPKEND!\0` |
| 8 | 8 | `u64` | `total_file_size` | Expected total archive size in bytes (must equal actual EOF) |
| 16 | 8 | `u64` | `header_and_meta_len` | Byte length covered (`EOF - 56 - 64` metadata + header) |
| 24 | 32 | `[u8; 32]` | `metadata_blake3` | BLAKE3 over `[Header (64B) || Chunk Table bytes || Manifest bytes]` |

---

## 4. Validation Rules (Mandatory Before Allocation or Extraction)

1. Check actual file length `>= 64 + 56` (120 bytes minimum).
2. Verify `Header.magic == b"FPKARCH\0"` and `Footer.footer_magic == b"FPKEND!\0"`.
3. Verify `version_major == 1` (reject any other major version cleanly as `UnsupportedVersion`).
4. Verify `Footer.total_file_size == actual_file_len`.
5. Verify monotonic, non-overlapping section offsets:
   `64 <= chunk_table_offset <= manifest_offset <= footer_offset == actual_file_len - 56`.
6. Verify `chunk_count * 64 == manifest_offset - chunk_table_offset` using checked arithmetic.
7. Enforce `SafetyLimits` (`max_entries`, `max_path_len`, `max_total_uncompressed_size`, `max_single_file_size`, `max_compression_ratio`, `chunk_size` bounds) *before* allocating manifest vectors or decompression buffers.
8. Verify `Footer.metadata_blake3` against `Header || ChunkTable || Manifest` before trusting any entry metadata.
9. Validate every manifest path via `flashpack-core::validate_relative_path` and reject duplicate/case-conflicting normalized paths.
10. During extraction, verify every chunk's uncompressed length and `blake3_uncompressed`, and verify each file's full `file_blake3` before finalizing.
