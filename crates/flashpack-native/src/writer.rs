use std::fs::{self, File};
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::time::Duration;

use flashpack_core::{
    CancellationToken, CreateArchiveOptions, EntryKind, FlashPackError, OperationKind,
    OperationPhase, OperationSummary, ProgressCallback, Result, SafetyLimits, ThrottledProgress,
    DEFAULT_CHUNK_SIZE, MAX_CHUNK_SIZE, MIN_CHUNK_SIZE,
};
use flashpack_extract::collect_source_entries;
use flashpack_integrity::blake3_bytes;
use rayon::prelude::*;

use crate::format::{
    encode_manifest, ChunkRecord, FpkFooter, FpkHeader, ManifestEntry, CODEC_RAW, CODEC_ZSTD,
    FLAG_ZSTD_ENABLED, FPK_VERSION_MAJOR, FPK_VERSION_MINOR, HEADER_SIZE,
};

struct RawChunkTask {
    entry_index: usize,
    raw_data: Vec<u8>,
}

struct CompressedChunkResult {
    entry_index: usize,
    payload: Vec<u8>,
    uncompressed_size: u64,
    codec: u16,
    blake3_uncompressed: [u8; 32],
}

fn build_worker_pool(max_workers: usize) -> Result<rayon::ThreadPool> {
    let default_threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    let workers = if max_workers == 0 {
        default_threads
    } else {
        max_workers.clamp(1, 64)
    };
    rayon::ThreadPoolBuilder::new()
        .num_threads(workers)
        .build()
        .map_err(|e| FlashPackError::InvalidOption {
            reason: format!("failed to create worker pool: {e}"),
        })
}

pub fn create_fpk(
    options: &CreateArchiveOptions,
    operation_id: &str,
    progress_cb: Option<ProgressCallback>,
    cancel: &CancellationToken,
) -> Result<OperationSummary> {
    let chunk_size = if options.chunk_size == 0 {
        DEFAULT_CHUNK_SIZE
    } else {
        options.chunk_size
    };
    if !(MIN_CHUNK_SIZE..=MAX_CHUNK_SIZE).contains(&chunk_size) {
        return Err(FlashPackError::InvalidOption {
            reason: format!(
                "chunk_size {chunk_size} must be between {MIN_CHUNK_SIZE} and {MAX_CHUNK_SIZE}"
            ),
        });
    }

    let progress = ThrottledProgress::new(operation_id, Duration::from_millis(60), progress_cb);
    progress.emit(OperationPhase::Scanning, 0, 0, 0, 0, None, true);

    let limits = SafetyLimits::default();
    let (staged, warnings) = collect_source_entries(&options.sources, &limits)?;
    cancel.check()?;

    if let Some(parent) = options.output_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }

    let level = options.compression_level.clamp(1, 19);
    let pool = build_worker_pool(options.max_workers)?;
    let worker_count = pool.current_num_threads().max(1);
    let max_batch_chunks = (worker_count * 2).clamp(2, 32);
    let max_batch_bytes = (32 * 1024 * 1024usize).max(chunk_size);

    let tmp_path = options.output_path.with_extension("fpk.fpktmp");
    let res = (|| -> Result<OperationSummary> {
        let out_file = File::create(&tmp_path)?;
        let mut writer = BufWriter::with_capacity(256 * 1024, out_file);
        // Reserve 64-byte header
        writer.write_all(&[0u8; HEADER_SIZE])?;

        let files_total = staged.iter().filter(|e| e.kind == EntryKind::File).count();
        let bytes_total: u64 = staged.iter().map(|e| e.size).sum();

        let mut manifest_entries: Vec<ManifestEntry> = staged
            .iter()
            .map(|s| ManifestEntry {
                kind: s.kind,
                modified_unix_secs: s.modified_unix_secs,
                path: s.archive_path.clone(),
                uncompressed_size: s.size,
                file_blake3: if s.kind == EntryKind::Directory {
                    [0u8; 32]
                } else {
                    blake3_bytes(&[])
                },
                chunk_indices: Vec::new(),
            })
            .collect();

        let mut chunk_records: Vec<ChunkRecord> = Vec::new();
        let mut current_offset = HEADER_SIZE as u64;
        let mut files_completed = 0usize;
        let mut bytes_processed = 0u64;

        let mut batch: Vec<RawChunkTask> = Vec::with_capacity(max_batch_chunks);
        let mut batch_bytes = 0usize;

        let flush_batch = |batch: &mut Vec<RawChunkTask>,
                           batch_bytes: &mut usize,
                           writer: &mut BufWriter<File>,
                           chunk_records: &mut Vec<ChunkRecord>,
                           manifest_entries: &mut [ManifestEntry],
                           current_offset: &mut u64|
         -> Result<()> {
            if batch.is_empty() {
                return Ok(());
            }
            let taken = std::mem::take(batch);
            *batch_bytes = 0;

            let compressed_results: Vec<Result<CompressedChunkResult>> = pool.install(|| {
                taken
                    .into_par_iter()
                    .map(|task| {
                        let raw_len = task.raw_data.len() as u64;
                        let digest = blake3_bytes(&task.raw_data);
                        let (payload, codec) = match zstd::bulk::compress(&task.raw_data, level) {
                            Ok(comp) if comp.len() < task.raw_data.len() => (comp, CODEC_ZSTD),
                            _ => (task.raw_data, CODEC_RAW),
                        };
                        Ok(CompressedChunkResult {
                            entry_index: task.entry_index,
                            payload,
                            uncompressed_size: raw_len,
                            codec,
                            blake3_uncompressed: digest,
                        })
                    })
                    .collect()
            });

            for item in compressed_results {
                let res = item?;
                let comp_len = res.payload.len() as u64;
                writer.write_all(&res.payload)?;
                let chunk_idx = u32::try_from(chunk_records.len()).map_err(|_| {
                    FlashPackError::MalformedArchive {
                        reason: "chunk count exceeded u32 limit".to_string(),
                    }
                })?;
                chunk_records.push(ChunkRecord {
                    payload_offset: *current_offset,
                    compressed_size: comp_len,
                    uncompressed_size: res.uncompressed_size,
                    codec: res.codec,
                    blake3_uncompressed: res.blake3_uncompressed,
                });
                manifest_entries[res.entry_index]
                    .chunk_indices
                    .push(chunk_idx);
                *current_offset += comp_len;
            }
            Ok(())
        };

        for (entry_idx, entry) in staged.iter().enumerate() {
            cancel.check()?;
            if entry.kind != EntryKind::File {
                continue;
            }

            let mut src = File::open(&entry.source_path)?;
            let mut file_hasher = blake3::Hasher::new();

            loop {
                cancel.check()?;
                let mut buf = vec![0u8; chunk_size];
                let mut filled = 0usize;
                while filled < chunk_size {
                    let n = src.read(&mut buf[filled..])?;
                    if n == 0 {
                        break;
                    }
                    filled += n;
                }
                if filled == 0 {
                    break;
                }
                buf.truncate(filled);
                file_hasher.update(&buf);
                bytes_processed += filled as u64;
                batch_bytes += filled;
                batch.push(RawChunkTask {
                    entry_index: entry_idx,
                    raw_data: buf,
                });

                progress.emit(
                    OperationPhase::Compressing,
                    files_completed,
                    files_total,
                    bytes_processed,
                    bytes_total,
                    Some(entry.archive_path.clone()),
                    false,
                );

                if batch.len() >= max_batch_chunks || batch_bytes >= max_batch_bytes {
                    flush_batch(
                        &mut batch,
                        &mut batch_bytes,
                        &mut writer,
                        &mut chunk_records,
                        &mut manifest_entries,
                        &mut current_offset,
                    )?;
                }
            }

            manifest_entries[entry_idx].file_blake3 = *file_hasher.finalize().as_bytes();
            files_completed += 1;
            progress.emit(
                OperationPhase::Compressing,
                files_completed,
                files_total,
                bytes_processed,
                bytes_total,
                Some(entry.archive_path.clone()),
                false,
            );
        }

        cancel.check()?;
        flush_batch(
            &mut batch,
            &mut batch_bytes,
            &mut writer,
            &mut chunk_records,
            &mut manifest_entries,
            &mut current_offset,
        )?;

        progress.emit(
            OperationPhase::WritingMetadata,
            files_completed,
            files_total,
            bytes_processed,
            bytes_total,
            None,
            true,
        );

        let chunk_table_offset = current_offset;
        let mut chunk_table_bytes = Vec::with_capacity(chunk_records.len() * 64);
        for rec in &chunk_records {
            chunk_table_bytes.extend_from_slice(&rec.to_bytes());
        }
        writer.write_all(&chunk_table_bytes)?;

        let manifest_offset = chunk_table_offset + chunk_table_bytes.len() as u64;
        let manifest_bytes = encode_manifest(&manifest_entries, level)?;
        writer.write_all(&manifest_bytes)?;

        let footer_offset = manifest_offset + manifest_bytes.len() as u64;
        let total_file_size = footer_offset + crate::format::FOOTER_SIZE as u64;

        let header = FpkHeader {
            version_major: FPK_VERSION_MAJOR,
            version_minor: FPK_VERSION_MINOR,
            flags: FLAG_ZSTD_ENABLED,
            chunk_size: chunk_size as u32,
            chunk_count: chunk_records.len() as u64,
            entry_count: manifest_entries.len() as u64,
            chunk_table_offset,
            manifest_offset,
            footer_offset,
        };
        let header_bytes = header.to_bytes();

        let mut meta_hasher = blake3::Hasher::new();
        meta_hasher.update(&header_bytes);
        meta_hasher.update(&chunk_table_bytes);
        meta_hasher.update(&manifest_bytes);
        let metadata_blake3 = *meta_hasher.finalize().as_bytes();

        let footer = FpkFooter {
            total_file_size,
            header_and_meta_len: (HEADER_SIZE + chunk_table_bytes.len() + manifest_bytes.len())
                as u64,
            metadata_blake3,
        };
        writer.write_all(&footer.to_bytes())?;
        writer.flush()?;

        // Seek to offset 0 to write the finalized header
        let mut raw_file = writer
            .into_inner()
            .map_err(|e| FlashPackError::Io(e.into_error()))?;
        raw_file.seek(SeekFrom::Start(0))?;
        raw_file.write_all(&header_bytes)?;
        raw_file.sync_all()?;
        drop(raw_file);

        if options.output_path.exists() {
            fs::remove_file(&options.output_path)?;
        }
        fs::rename(&tmp_path, &options.output_path)?;

        let output_bytes = fs::metadata(&options.output_path)?.len();
        let elapsed_ms = progress.elapsed_ms().max(1);
        let throughput_mb_s =
            (bytes_total as f64 / (1024.0 * 1024.0)) / (elapsed_ms as f64 / 1000.0);
        let compression_ratio = if bytes_total > 0 {
            output_bytes as f64 / bytes_total as f64
        } else {
            1.0
        };

        progress.emit(
            OperationPhase::Completed,
            files_completed,
            files_total,
            bytes_total,
            bytes_total,
            None,
            true,
        );

        Ok(OperationSummary {
            operation_id: operation_id.to_string(),
            operation_kind: OperationKind::Create,
            format: flashpack_core::ArchiveFormat::Fpk,
            archive_path: options.output_path.display().to_string(),
            destination_path: None,
            files_processed: files_completed,
            files_skipped: 0,
            files_failed: 0,
            input_bytes: bytes_total,
            output_bytes,
            compression_ratio,
            elapsed_ms,
            throughput_mb_s,
            integrity_verified: true,
            warnings,
        })
    })();

    if res.is_err() {
        let _ = fs::remove_file(&tmp_path);
    }
    res
}
