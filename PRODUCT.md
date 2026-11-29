# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

Developers and power users on desktop (Windows primary, cross-platform Tauri 2 target) who regularly package, inspect, verify, and extract source trees, build artifacts, datasets, and mixed project folders, and who care about extraction safety and measurable ZIP vs. `.fpk` throughput.

## Product Purpose

FlashPack is a Rust-powered desktop archiving application combining a compatibility-first ZIP/ZIP64 engine with a native `.fpk` archive format built around independently Zstandard-compressed chunks, parallel Rayon processing, BLAKE3 integrity verification, and strict path-safety validation. Success means users can create, inspect, selectively extract, verify, and benchmark `.zip` and `.fpk` archives reliably through a clean desktop interface without ever placing archive parsing or filesystem safety in the frontend.

## Positioning

Unlike opaque legacy archivers or marketing-heavy utilities, FlashPack separates interoperability (`.zip`) from a documented, chunk-addressable native format (`.fpk`) with selective chunk extraction, BLAKE3 verification, defensive path canonicalization against traversal/ZIP Slip/archive bombs, and honest, reproducible local benchmarks.

## Operating Context

- Desktop window (Tauri 2 + React + TypeScript + Vite) invoked locally on developer workstations; supports drag-and-drop of files, folders, and existing archives.
- Core workflows:
  1. **Create archive** (choose source files/folders, select `.zip` or `.fpk`, configure format-relevant options such as compression level / chunk size / worker limit, track real backend progress, cancel cleanly, open destination).
  2. **Inspect & Extract archive** (open `.zip` or `.fpk`, inspect tree/entries, metadata, sizes, compression ratio, and integrity status; select all or specific entries; configure destination, overwrite policy, and safety limits; run verified extraction with per-entry outcome summary).
  3. **Benchmarks & Integrity** (run reproducible local workloads comparing `.zip` vs `.fpk` serial/parallel throughput, ratio, and timing on the user's actual hardware without fabricated metrics).
  4. **Recent Activity** (local session/app history of created, inspected, and extracted archives).

## Capabilities and Constraints

- **Architecture invariant:** Rust owns 100% of archive parsing, compression, decompression, path canonicalization, integrity hashing, and filesystem writes. React communicates exclusively via typed Tauri 2 commands and throttled events.
- **ZIP engine:** Create, inspect, and selectively extract `.zip` (with ZIP64 support via maintained Rust `zip` crate), CRC32 verification, path traversal & symlink protection.
- **Native `.fpk` engine:** Versioned, documented binary format (`docs/FPK_FORMAT.md`) with magic bytes, fixed-width little-endian fields, separated header/manifest/chunk-table/payloads/footer, Zstandard (`zstd`) independent chunks, BLAKE3 per-chunk & archive digests, selective extraction without decompressing unrelated chunks, and Rayon bounded-worker parallelism.
- **Safety:** Reject `../`, absolute paths, Windows drive prefixes, symlink escapes, duplicate/conflicting entries, integer overflows, invalid offsets, truncated payloads, and archive bombs (configurable max entries, max path length, max extracted size, max single file size, max compression ratio). Explicit overwrite policies: Ask/Abort, Skip, Rename, Replace. Clean up partial outputs on cancellation.
- **Non-goals for V1:** Custom cryptography, cloud sync/accounts, replacing every niche archive format (7z/RAR/TAR), or publishing unmeasured speedup claims.

## Brand Commitments

- **Product name:** FlashPack
- **Core principle:** Correctness first, safety always, performance measured.

## Evidence on Hand

- Product specification: `FlashPack_Vibecoding_Blueprint.md` (local reference, gitignored).
- Format, architecture, security, and benchmark docs will live under `docs/` (`ARCHITECTURE.md`, `FPK_FORMAT.md`, `SECURITY.md`, `BENCHMARKS.md`).
- No fabricated testimonials, external customer logos, or pre-computed benchmark numbers; all benchmark numbers shown in the UI come from actual local runs.

## Product Principles

1. **Correctness & Safety First:** Never trust archive metadata, offsets, or paths; verify BLAKE3/CRC32 digests and canonicalize destination paths before writing.
2. **Rust Core, Thin UI:** Keep all archive logic in tested Rust workspace crates; expose a minimal typed Tauri command/event bridge.
3. **Measured Performance:** Bounded Rayon parallelism and streaming I/O; measure and display real throughput and compression ratios on local runs.
4. **Clarity Under Load:** Real progress, explicit conflict/overwrite policies, non-destructive defaults, and immediate cancellation with cleanup.

## Accessibility & Inclusion

- Keyboard-navigable desktop workflows (focus management, visible focus rings, accessible labels for icon controls, WCAG AA contrast across states, reduced-motion support).
