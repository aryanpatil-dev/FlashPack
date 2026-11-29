# FlashPack Benchmarks

FlashPack never claims unmeasured speedups. All measurements are produced locally by `flashpack-benchmark` using identical input fixtures and equivalent settings.

## Workloads

1. `many_small_files` — hundreds of small source/config files (tests metadata & task scheduling overhead)
2. `few_large_files` — multi-megabyte compressible files (tests chunked Rayon parallelism)
3. `mixed_workspace` — realistic repository mix of code, JSON, binaries, and docs
4. `incompressible_media` — pseudo-random / pre-compressed payloads (tests fallback raw-chunk storage)
5. `source_tree` — repetitive text/source-code tree (tests Zstd vs Deflate ratio and throughput)
6. `deep_tree` — nested directory hierarchy (tests path validation and directory creation)

## Metrics Recorded

- Input size (bytes) and file count
- Output archive size (bytes) and compression ratio
- Create duration (ms) and throughput (MiB/s)
- Extract duration (ms) and throughput (MiB/s)
- Worker thread configuration, chunk size, compression level
- Host OS, architecture, and logical CPU count

## Running CLI Benchmarks

```bash
cargo run --release -p flashpack-benchmark -- --workloads all
```
