# FlashPack Architecture

## Workspace Structure

```text
FlashPack/
├── Cargo.toml                  # Workspace root
├── docs/
│   ├── ARCHITECTURE.md         # System boundaries and command/event flow
│   ├── FPK_FORMAT.md           # Versioned .fpk binary specification
│   ├── SECURITY.md             # Threat model and extraction guards
│   └── BENCHMARKS.md           # Benchmark methodology and reproducibility
├── crates/
│   ├── flashpack-core/         # Shared domain models, errors, limits, path validation, cancellation
│   ├── flashpack-integrity/    # BLAKE3 & CRC32 streaming hash helpers
│   ├── flashpack-extract/      # Safe destination canonicalization, conflict resolution, atomic/clean writes
│   ├── flashpack-zip/          # ZIP/ZIP64 inspect, create, extract engine
│   ├── flashpack-native/       # .fpk binary reader/writer, Rayon chunk pipeline, selective extraction
│   └── flashpack-benchmark/    # Deterministic workload generator & benchmark runner library/CLI
└── apps/
    └── desktop/
        ├── package.json        # React 19 + TypeScript + Vite + Tailwind v4
        ├── src/                # Pure UI presentation + typed Tauri IPC client
        └── src-tauri/          # Tauri 2 Rust host, state registry, command/event handlers
```

## Architectural Invariant

**Rust owns all archive logic.** React never parses archive bytes, validates paths, computes checksums, or touches the filesystem directly.

- Frontend issues typed commands (`get_app_info`, `inspect_archive`, `create_archive`, `extract_archive`, `run_benchmark`, `cancel_operation`, `get_operation_status`, `open_in_file_manager`, `get_recent_activity`).
- Backend spawns work onto Tokio/Rayon pools with bounded worker counts and an atomic `CancellationToken`, emits throttled events (`operation_started`, `operation_progress`, `operation_warning`, `operation_completed`, `operation_failed`), and cleans up partial outputs if cancelled or failed.
