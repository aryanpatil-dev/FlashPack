# FlashPack Security Model

Security is enforced inside the Rust core (`flashpack-core`, `flashpack-extract`, `flashpack-zip`, `flashpack-native`) regardless of UI input.

## Protections

1. **Path Traversal & ZIP Slip Prevention**
   - Reject any entry containing `..`, `.` traversal anomalies, leading `/` or `\`, Windows drive prefixes (`C:\`, `C:`), UNC prefixes (`\\server\share`), NUL bytes, or Windows-invalid control characters.
   - Normalize separators to `/` internally; rebuild safe OS paths segment-by-segment under the canonicalized destination root.
   - Verify after resolving parent directories that the target path stays strictly inside the canonical destination root (never following pre-existing symlinks or junctions out of root).
2. **Symlink Policy**
   - Default policy rejects/skips symlink entries inside archives rather than creating or following links that could escape the destination directory.
3. **Duplicate & Case-Conflicting Entries**
   - Track normalized case-folded path sets during inspection and extraction so case-insensitive filesystems (Windows/macOS) cannot be tricked into silent overwrites.
4. **Archive Bomb & Allocation Guards (`SafetyLimits`)**
   - Configurable limits enforced before allocation and during streaming decompression:
     - `max_entries` (default 100,000)
     - `max_path_bytes` (default 4,096)
     - `max_single_file_bytes` (default 16 GiB)
     - `max_total_uncompressed_bytes` (default 64 GiB)
     - `max_compression_ratio` (default 1000x, with small-file floor)
   - Reading stops immediately if decoded bytes exceed declared sizes or limits.
5. **Overwrite Policies**
   - Never silently overwrite user files by default.
   - Explicit modes: `Abort` (fail before/on conflict), `Skip`, `Rename` (auto-suffix ` (1)`), `Replace`.
6. **Cancellation & Partial Cleanup**
   - Operations check a shared cancellation flag between chunks/entries and remove temporary or partial output files cleanly on abort.
