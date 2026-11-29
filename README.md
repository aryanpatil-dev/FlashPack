# FlashPack

A Rust-powered desktop archiving application with a compatibility-first **ZIP/ZIP64** engine and a purpose-built **`.fpk`** format engineered around independently Zstandard-compressed chunks, parallel Rayon processing, BLAKE3 integrity verification, strict path safety, and measurable local benchmarks.

## Architecture

- **Rust Core Workspace (`crates/`):**
  - `flashpack-core` — Domain types, options, safety limits, path validation, cancellation tokens, and typed errors.
  - `flashpack-integrity` — Streaming BLAKE3 and CRC32 hashing utilities.
  - `flashpack-extract` — Safe destination canonicalization, conflict resolution (`Abort`, `Skip`, `Rename`, `Replace`), and partial-output cleanup.
  - `flashpack-zip` — ZIP/ZIP64 inspection, creation, and selective safe extraction.
  - `flashpack-native` — `.fpk` v1 binary reader/writer, bounded Rayon chunk pipeline, BLAKE3 verification, and selective extraction.
  - `flashpack-benchmark` — Reproducible multi-workload benchmark suite comparing ZIP vs. `.fpk` (serial and parallel).
- **Desktop Shell (`apps/desktop/`):**
  - **Tauri 2** Rust host exposing a typed command & throttled event API.
  - **React + TypeScript + Vite + Tailwind CSS v4** frontend workbench.

## Documentation

- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)
- [docs/FPK_FORMAT.md](docs/FPK_FORMAT.md)
- [docs/SECURITY.md](docs/SECURITY.md)
- [docs/BENCHMARKS.md](docs/BENCHMARKS.md)

## Quick Start

```bash
# Run all Rust unit, integration, and security tests
cargo test --workspace

# Run reproducible CLI benchmarks (release build recommended)
cargo run --release -p flashpack-benchmark -- --workloads all

# Run the desktop app (from apps/desktop)
npm install
npm run tauri dev
```
