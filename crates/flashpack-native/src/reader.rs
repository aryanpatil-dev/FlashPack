use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use flashpack_core::{
    ArchiveEntryInfo, ArchiveFormat, ArchiveInspection, CancellationToken, EntryKind,
    ExtractArchiveOptions, FlashPackError, OperationKind, OperationPhase, OperationSummary,
    ProgressCallback, Result, SafetyLimits, ThrottledProgress,
};
use flashpack_extract::{
    cleanup_partial_paths, prepare_destination_root, resolve_file_conflict,
    resolve_safe_destination_path, ConflictResolution,
};
use flashpack_integrity::{blake3_hex, verify_blake3_bytes};
use rayon::prelude::*;

use crate::format::{
    decode_manifest, ChunkRecord, FpkFooter, FpkHeader, ManifestEntry, CHUNK_RECORD_SIZE,
    CODEC_RAW, CODEC_ZSTD, FOOTER_SIZE, HEADER_SIZE, MAX_MANIFEST_BYTES,
};

struct ParsedFpk {
    file_size: u64,
    header: FpkHeader,
    chunks: Vec<ChunkRecord>,
    entries: Vec<ManifestEntry>,
}

fn parse_and_verify_metadata(path: &Path, limits: &SafetyLimits) -> Result<ParsedFpk> {
    let mut file = File::open(path)?;
    let file_size = file.metadata()?.len();
    if file_size < (HEADER_SIZE + FOOTER_SIZE) as u64 {
        return Err(FlashPackError::MalformedArchive {
            reason: "file is smaller than minimum FPK header + footer".to_string(),
        });
    }

    let mut header_bytes = [0u8; HEADER_SIZE];
    file.read_exact(&mut header_bytes)?;
    let header = FpkHeader::from_bytes(&header_bytes)?;

    let mut footer_bytes = [0u8; FOOTER_SIZE];
    file.seek(SeekFrom::Start(file_size - FOOTER_SIZE as u64))?;
    file.read_exact(&mut footer_bytes)?;
    let footer = FpkFooter::from_bytes(&footer_bytes)?;

    if footer.total_file_size != file_size {
        return Err(FlashPackError::MalformedArchive {
            reason: format!(
                "footer total_file_size {} does not match actual file size {file_size}",
                footer.total_file_size
            ),
        });
    }

    let expected_footer_offset = file_size - FOOTER_SIZE as u64;
    if header.footer_offset != expected_footer_offset {
        return Err(FlashPackError::MalformedArchive {
            reason: "header footer_offset mismatch".to_string(),
        });
    }
    if header.chunk_table_offset < HEADER_SIZE as u64
        || header.manifest_offset < header.chunk_table_offset
        || header.footer_offset < header.manifest_offset
    {
        return Err(FlashPackError::MalformedArchive {
            reason: "invalid or overlapping section offsets".to_string(),
        });
    }

    let chunk_table_len = header.manifest_offset - header.chunk_table_offset;
    let expected_chunk_table_len = header
        .chunk_count
        .checked_mul(CHUNK_RECORD_SIZE as u64)
        .ok_or_else(|| FlashPackError::MalformedArchive {
            reason: "chunk_count overflow".to_string(),
        })?;
    if chunk_table_len != expected_chunk_table_len {
        return Err(FlashPackError::MalformedArchive {
            reason: "chunk table byte length mismatch".to_string(),
        });
    }

    let max_chunk_table_bytes = (limits.max_entries as u64).saturating_mul(64 * 1024);
    if chunk_table_len > max_chunk_table_bytes.max(128 * 1024 * 1024) {
        return Err(FlashPackError::SafetyLimitExceeded {
            limit: "max_chunk_table_bytes".to_string(),
            detail: "chunk table exceeds safe bounds".to_string(),
        });
    }

    let manifest_len = header.footer_offset - header.manifest_offset;
    if manifest_len > MAX_MANIFEST_BYTES as u64 {
        return Err(FlashPackError::SafetyLimitExceeded {
            limit: "max_manifest_bytes".to_string(),
            detail: format!("manifest size {manifest_len} exceeds {MAX_MANIFEST_BYTES}"),
        });
    }

    let mut chunk_table_bytes = vec![0u8; chunk_table_len as usize];
    file.seek(SeekFrom::Start(header.chunk_table_offset))?;
    file.read_exact(&mut chunk_table_bytes)?;

    let mut manifest_bytes = vec![0u8; manifest_len as usize];
    file.read_exact(&mut manifest_bytes)?;

    let mut meta_hasher = blake3::Hasher::new();
    meta_hasher.update(&header_bytes);
    meta_hasher.update(&chunk_table_bytes);
    meta_hasher.update(&manifest_bytes);
    let actual_meta_hash = *meta_hasher.finalize().as_bytes();
    if actual_meta_hash != footer.metadata_blake3 {
        return Err(FlashPackError::ChecksumMismatch {
            context: "FPK metadata BLAKE3 verification".to_string(),
        });
    }

    let mut chunks = Vec::with_capacity(header.chunk_count as usize);
    for slice in chunk_table_bytes.chunks_exact(CHUNK_RECORD_SIZE) {
        let rec = ChunkRecord::from_bytes(slice.try_into().unwrap())?;
        let end = rec
            .payload_offset
            .checked_add(rec.compressed_size)
            .ok_or_else(|| FlashPackError::MalformedArchive {
                reason: "chunk payload end overflow".to_string(),
            })?;
        if rec.payload_offset < HEADER_SIZE as u64 || end > header.chunk_table_offset {
            return Err(FlashPackError::MalformedArchive {
                reason: "chunk payload offset out of payload bounds".to_string(),
            });
        }
        if rec.uncompressed_size > header.chunk_size as u64 {
            return Err(FlashPackError::MalformedArchive {
                reason: "chunk uncompressed_size exceeds header chunk_size".to_string(),
            });
        }
        chunks.push(rec);
    }

    let entries = decode_manifest(&manifest_bytes, header.entry_count, header.chunk_count, limits)?;

    Ok(ParsedFpk {
        file_size,
        header,
        chunks,
        entries,
    })
}

pub fn inspect_fpk(path: &Path, limits: &SafetyLimits) -> Result<ArchiveInspection> {
    let parsed = parse_and_verify_metadata(path, limits)?;
    let mut warnings = Vec::new();
    let mut total_uncompressed = 0u64;
    let mut total_compressed = 0u64;
    let mut entry_infos = Vec::with_capacity(parsed.entries.len());

    for entry in &parsed.entries {
        let comp_sum: u64 = entry
            .chunk_indices
            .iter()
            .map(|&idx| parsed.chunks[idx as usize].compressed_size)
            .sum();

        let mut is_safe = true;
        let mut safety_warning = None;
        if let Err(err) = limits.check_compression_ratio(comp_sum, entry.uncompressed_size, &entry.path) {
            is_safe = false;
            let msg = err.to_string();
            warnings.push(msg.clone());
            safety_warning = Some(msg);
        }

        total_uncompressed = total_uncompressed.saturating_add(entry.uncompressed_size);
        total_compressed = total_compressed.saturating_add(comp_sum);

        entry_infos.push(ArchiveEntryInfo {
            path: entry.path.clone(),
            kind: entry.kind,
            uncompressed_size: entry.uncompressed_size,
            compressed_size: comp_sum,
            modified_unix_secs: entry.modified_unix_secs,
            chunk_count: entry.chunk_indices.len(),
            blake3_hex: if entry.kind == EntryKind::File {
                Some(blake3_hex(&entry.file_blake3))
            } else {
                None
            },
            crc32: None,
            is_safe,
            safety_warning,
        });
    }

    Ok(ArchiveInspection {
        path: path.display().to_string(),
        format: ArchiveFormat::Fpk,
        format_version: format!(
            "FPK v{}.{}",
            parsed.header.version_major, parsed.header.version_minor
        ),
        file_size: parsed.file_size,
        total_uncompressed_size: total_uncompressed,
        total_compressed_size: total_compressed,
        entry_count: entry_infos.len(),
        chunk_count: parsed.chunks.len(),
        chunk_size: Some(parsed.header.chunk_size),
        metadata_verified: true,
        warnings,
        entries: entry_infos,
    })
}

pub fn extract_fpk(
    options: &ExtractArchiveOptions,
    operation_id: &str,
    progress_cb: Option<ProgressCallback>,
    cancel: &CancellationToken,
) -> Result<OperationSummary> {
    let progress = ThrottledProgress::new(operation_id, Duration::from_millis(60), progress_cb);
    progress.emit(OperationPhase::Inspecting, 0, 0, 0, 0, None, true);

    let limits = &options.limits;
    let canonical_root = prepare_destination_root(&options.destination_dir)?;
    let parsed = parse_and_verify_metadata(&options.archive_path, limits)?;

    let selected_set: Option<HashSet<String>> = options
        .selected_entries
        .as_ref()
        .map(|items| items.iter().cloned().collect());

    let mut target_entries = Vec::new();
    let mut declared_total_bytes = 0u64;
    let mut files_total = 0usize;

    for entry in &parsed.entries {
        cancel.check()?;
        if let Some(sel) = &selected_set {
            if !sel.contains(&entry.path) {
                continue;
            }
        }
        if entry.uncompressed_size > limits.max_single_file_bytes {
            return Err(FlashPackError::SafetyLimitExceeded {
                limit: "max_single_file_bytes".to_string(),
                detail: format!("'{}' exceeds max_single_file_bytes", entry.path),
            });
        }
        declared_total_bytes = declared_total_bytes.saturating_add(entry.uncompressed_size);
        if declared_total_bytes > limits.max_total_uncompressed_bytes {
            return Err(FlashPackError::SafetyLimitExceeded {
                limit: "max_total_uncompressed_bytes".to_string(),
                detail: "total uncompressed size exceeds limit".to_string(),
            });
        }
        let comp_sum: u64 = entry
            .chunk_indices
            .iter()
            .map(|&idx| parsed.chunks[idx as usize].compressed_size)
            .sum();
        limits.check_compression_ratio(comp_sum, entry.uncompressed_size, &entry.path)?;

        if entry.kind == EntryKind::File {
            files_total += 1;
        }
        target_entries.push(entry);
    }

    let workers = if options.max_workers == 0 {
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4)
    } else {
        options.max_workers.clamp(1, 64)
    };
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(workers)
        .build()
        .map_err(|e| FlashPackError::InvalidOption {
            reason: format!("failed to build worker pool: {e}"),
        })?;
    let batch_chunks = (workers * 2).clamp(2, 32);

    let mut archive_reader = File::open(&options.archive_path)?;
    let mut written_paths: Vec<PathBuf> = Vec::new();
    let mut files_processed = 0usize;
    let mut files_skipped = 0usize;
    let mut bytes_processed = 0u64;

    let extract_res = (|| -> Result<()> {
        for entry in target_entries {
            cancel.check()?;
            let (_, target_path) =
                resolve_safe_destination_path(&canonical_root, &entry.path, limits)?;

            if entry.kind == EntryKind::Directory {
                fs::create_dir_all(&target_path)?;
                continue;
            }
            if let Some(parent) = target_path.parent() {
                fs::create_dir_all(parent)?;
            }

            let resolved_target = match resolve_file_conflict(&target_path, options.overwrite_policy)? {
                ConflictResolution::Skip => {
                    files_skipped += 1;
                    continue;
                }
                ConflictResolution::Write(p) => p,
            };

            let out_file = File::create(&resolved_target)?;
            written_paths.push(resolved_target.clone());
            let mut out_writer = BufWriter::with_capacity(256 * 1024, out_file);
            let mut file_hasher = blake3::Hasher::new();
            let mut file_written = 0u64;

            for chunk_batch in entry.chunk_indices.chunks(batch_chunks) {
                cancel.check()?;
                let mut raw_compressed_batch = Vec::with_capacity(chunk_batch.len());
                for &idx in chunk_batch {
                    let rec = &parsed.chunks[idx as usize];
                    archive_reader.seek(SeekFrom::Start(rec.payload_offset))?;
                    let mut comp_buf = vec![0u8; rec.compressed_size as usize];
                    archive_reader.read_exact(&mut comp_buf)?;
                    raw_compressed_batch.push((rec, comp_buf));
                }

                let verify = options.verify_integrity;
                let decompressed_batch: Vec<Result<Vec<u8>>> = pool.install(|| {
                    raw_compressed_batch
                        .into_par_iter()
                        .map(|(rec, comp_buf)| {
                            let raw = match rec.codec {
                                CODEC_RAW => {
                                    if comp_buf.len() as u64 != rec.uncompressed_size {
                                        return Err(FlashPackError::MalformedArchive {
                                            reason: "raw chunk size mismatch".to_string(),
                                        });
                                    }
                                    comp_buf
                                }
                                CODEC_ZSTD => {
                                    let dec = zstd::bulk::decompress(
                                        &comp_buf,
                                        rec.uncompressed_size as usize,
                                    )
                                    .map_err(|e| FlashPackError::MalformedArchive {
                                        reason: format!("zstd chunk decompression failed: {e}"),
                                    })?;
                                    if dec.len() as u64 != rec.uncompressed_size {
                                        return Err(FlashPackError::MalformedArchive {
                                            reason: "decompressed chunk size mismatch".to_string(),
                                        });
                                    }
                                    dec
                                }
                                _ => {
                                    return Err(FlashPackError::MalformedArchive {
                                        reason: "invalid chunk codec".to_string(),
                                    })
                                }
                            };
                            if verify {
                                verify_blake3_bytes(
                                    &raw,
                                    &rec.blake3_uncompressed,
                                    "chunk BLAKE3 digest",
                                )?;
                            }
                            Ok(raw)
                        })
                        .collect()
                });

                for chunk_res in decompressed_batch {
                    let raw = chunk_res?;
                    file_written += raw.len() as u64;
                    if file_written > entry.uncompressed_size || file_written > limits.max_single_file_bytes {
                        return Err(FlashPackError::MalformedArchive {
                            reason: format!("'{}' decoded bytes exceed declared size", entry.path),
                        });
                    }
                    if options.verify_integrity {
                        file_hasher.update(&raw);
                    }
                    out_writer.write_all(&raw)?;
                    bytes_processed += raw.len() as u64;
                    progress.emit(
                        OperationPhase::Extracting,
                        files_processed,
                        files_total,
                        bytes_processed,
                        declared_total_bytes,
                        Some(entry.path.clone()),
                        false,
                    );
                }
            }

            out_writer.flush()?;

            if file_written != entry.uncompressed_size {
                return Err(FlashPackError::MalformedArchive {
                    reason: format!(
                        "'{}' extracted {} bytes, expected {}",
                        entry.path, file_written, entry.uncompressed_size
                    ),
                });
            }

            if options.verify_integrity {
                let actual_file_hash = *file_hasher.finalize().as_bytes();
                if actual_file_hash != entry.file_blake3 {
                    return Err(FlashPackError::ChecksumMismatch {
                        context: format!("file '{}'", entry.path),
                    });
                }
            }

            files_processed += 1;
            progress.emit(
                OperationPhase::Extracting,
                files_processed,
                files_total,
                bytes_processed,
                declared_total_bytes,
                Some(entry.path.clone()),
                false,
            );
        }
        Ok(())
    })();

    if let Err(err) = extract_res {
        progress.emit(
            OperationPhase::CleaningUp,
            files_processed,
            files_total,
            bytes_processed,
            declared_total_bytes,
            None,
            true,
        );
        cleanup_partial_paths(&written_paths);
        return Err(err);
    }

    let elapsed_ms = progress.elapsed_ms().max(1);
    let throughput_mb_s =
        (bytes_processed as f64 / (1024.0 * 1024.0)) / (elapsed_ms as f64 / 1000.0);

    progress.emit(
        OperationPhase::Completed,
        files_processed,
        files_total,
        bytes_processed,
        declared_total_bytes,
        None,
        true,
    );

    Ok(OperationSummary {
        operation_id: operation_id.to_string(),
        operation_kind: OperationKind::Extract,
        format: ArchiveFormat::Fpk,
        archive_path: options.archive_path.display().to_string(),
        destination_path: Some(canonical_root.display().to_string()),
        files_processed,
        files_skipped,
        files_failed: 0,
        input_bytes: parsed.file_size,
        output_bytes: bytes_processed,
        compression_ratio: if bytes_processed > 0 {
            parsed.file_size as f64 / bytes_processed as f64
        } else {
            1.0
        },
        elapsed_ms,
        throughput_mb_s,
        integrity_verified: options.verify_integrity,
        warnings: Vec::new(),
    })
}
