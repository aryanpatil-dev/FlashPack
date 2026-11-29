use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use flashpack_core::{
    normalize_case_key, validate_relative_path, ArchiveEntryInfo, ArchiveFormat, ArchiveInspection,
    CancellationToken, CreateArchiveOptions, EntryKind, ExtractArchiveOptions, FlashPackError,
    OperationKind, OperationPhase, OperationSummary, ProgressCallback, Result, SafetyLimits,
    ThrottledProgress,
};
use flashpack_extract::{
    cleanup_partial_paths, collect_source_entries, prepare_destination_root, resolve_file_conflict,
    resolve_safe_destination_path, ConflictResolution,
};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipArchive, ZipWriter};

fn is_zip_symlink(unix_mode: Option<u32>) -> bool {
    match unix_mode {
        Some(mode) => (mode & 0o170000) == 0o120000,
        None => false,
    }
}

fn unix_secs_to_zip_datetime(secs: Option<i64>) -> DateTime {
    let Some(s) = secs else {
        return DateTime::default();
    };
    // Approximate UTC conversion via simple calendar math using std/zip defaults if out of range
    // zip::DateTime supports years 1980..=2107
    let days_since_epoch = s.div_euclid(86_400);
    let secs_of_day = s.rem_euclid(86_400) as u32;
    let hour = (secs_of_day / 3600) as u8;
    let minute = ((secs_of_day % 3600) / 60) as u8;
    let second = (secs_of_day % 60) as u8;

    // Howard Hinnant civil-from-days algorithm
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u8;
    let year = (y + if m <= 2 { 1 } else { 0 }) as i64;

    if !(1980..=2107).contains(&year) {
        return DateTime::default();
    }
    DateTime::from_date_and_time(year as u16, m, d, hour, minute, second).unwrap_or_default()
}

pub fn inspect_zip(path: &Path, limits: &SafetyLimits) -> Result<ArchiveInspection> {
    let meta = fs::metadata(path)?;
    let file = File::open(path)?;
    let mut archive =
        ZipArchive::new(BufReader::new(file)).map_err(|e| FlashPackError::ZipError(e.to_string()))?;

    let count = archive.len();
    if count > limits.max_entries {
        return Err(FlashPackError::SafetyLimitExceeded {
            limit: "max_entries".to_string(),
            detail: format!("archive contains {count} entries, limit is {}", limits.max_entries),
        });
    }

    let mut entries = Vec::with_capacity(count);
    let mut warnings = Vec::new();
    let mut seen_keys = HashSet::new();
    let mut total_uncompressed = 0u64;
    let mut total_compressed = 0u64;

    for i in 0..count {
        let entry = archive
            .by_index_raw(i)
            .map_err(|e| FlashPackError::ZipError(e.to_string()))?;
        let raw_name = entry.name().to_string();
        let symlink = is_zip_symlink(entry.unix_mode());
        let kind = if symlink {
            EntryKind::Symlink
        } else if entry.is_dir() {
            EntryKind::Directory
        } else {
            EntryKind::File
        };

        let mut is_safe = true;
        let mut safety_warning = None;
        let display_path = match validate_relative_path(&raw_name, limits.max_path_bytes) {
            Ok(clean) => {
                let key = normalize_case_key(&clean);
                if !seen_keys.insert(key) {
                    is_safe = false;
                    let msg = format!("Duplicate or case-conflicting entry '{clean}'");
                    warnings.push(msg.clone());
                    safety_warning = Some(msg);
                }
                clean
            }
            Err(err) => {
                is_safe = false;
                let msg = err.to_string();
                warnings.push(msg.clone());
                safety_warning = Some(msg);
                raw_name.clone()
            }
        };

        if symlink && !limits.allow_symlinks {
            is_safe = false;
            let msg = format!("Symlink entry '{display_path}' blocked by safety policy");
            warnings.push(msg.clone());
            safety_warning.get_or_insert(msg);
        }

        let uncomp = entry.size();
        let comp = entry.compressed_size();
        if let Err(err) = limits.check_compression_ratio(comp, uncomp, &display_path) {
            is_safe = false;
            let msg = err.to_string();
            warnings.push(msg.clone());
            safety_warning.get_or_insert(msg);
        }

        total_uncompressed = total_uncompressed.saturating_add(uncomp);
        total_compressed = total_compressed.saturating_add(comp);

        entries.push(ArchiveEntryInfo {
            path: display_path,
            kind,
            uncompressed_size: uncomp,
            compressed_size: comp,
            modified_unix_secs: None,
            chunk_count: 1,
            blake3_hex: None,
            crc32: Some(entry.crc32()),
            is_safe,
            safety_warning,
        });
    }

    Ok(ArchiveInspection {
        path: path.display().to_string(),
        format: ArchiveFormat::Zip,
        format_version: "ZIP / ZIP64".to_string(),
        file_size: meta.len(),
        total_uncompressed_size: total_uncompressed,
        total_compressed_size: total_compressed,
        entry_count: entries.len(),
        chunk_count: entries.len(),
        chunk_size: None,
        metadata_verified: true,
        warnings,
        entries,
    })
}

pub fn create_zip(
    options: &CreateArchiveOptions,
    operation_id: &str,
    progress_cb: Option<ProgressCallback>,
    cancel: &CancellationToken,
) -> Result<OperationSummary> {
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

    let tmp_path = options.output_path.with_extension("zip.fpktmp");
    let result = (|| -> Result<OperationSummary> {
        let out_file = File::create(&tmp_path)?;
        let mut writer = ZipWriter::new(BufWriter::with_capacity(256 * 1024, out_file));

        let files_total = staged.iter().filter(|e| e.kind == EntryKind::File).count();
        let bytes_total: u64 = staged.iter().map(|e| e.size).sum();
        let level = options.compression_level.clamp(0, 9) as i64;
        let method = if level == 0 {
            CompressionMethod::Stored
        } else {
            CompressionMethod::Deflated
        };

        let mut files_completed = 0usize;
        let mut bytes_processed = 0u64;
        let mut buf = vec![0u8; 64 * 1024];

        for entry in &staged {
            cancel.check()?;
            let mut file_opts = SimpleFileOptions::default()
                .compression_method(method)
                .last_modified_time(unix_secs_to_zip_datetime(entry.modified_unix_secs));
            if level > 0 {
                file_opts = file_opts.compression_level(Some(level));
            }
            if entry.size >= u32::MAX as u64 {
                file_opts = file_opts.large_file(true);
            }

            match entry.kind {
                EntryKind::Directory => {
                    let dir_name = format!("{}/", entry.archive_path);
                    writer
                        .add_directory(dir_name, file_opts)
                        .map_err(|e| FlashPackError::ZipError(e.to_string()))?;
                }
                EntryKind::File => {
                    writer
                        .start_file(&entry.archive_path, file_opts)
                        .map_err(|e| FlashPackError::ZipError(e.to_string()))?;
                    let mut src = File::open(&entry.source_path)?;
                    loop {
                        cancel.check()?;
                        let n = src.read(&mut buf)?;
                        if n == 0 {
                            break;
                        }
                        writer.write_all(&buf[..n])?;
                        bytes_processed += n as u64;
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
                EntryKind::Symlink => {}
            }
        }

        progress.emit(
            OperationPhase::WritingMetadata,
            files_completed,
            files_total,
            bytes_processed,
            bytes_total,
            None,
            true,
        );
        let finished = writer
            .finish()
            .map_err(|e| FlashPackError::ZipError(e.to_string()))?;
        drop(finished);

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
            format: ArchiveFormat::Zip,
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

    if result.is_err() {
        let _ = fs::remove_file(&tmp_path);
    }
    result
}

pub fn extract_zip(
    options: &ExtractArchiveOptions,
    operation_id: &str,
    progress_cb: Option<ProgressCallback>,
    cancel: &CancellationToken,
) -> Result<OperationSummary> {
    let progress = ThrottledProgress::new(operation_id, Duration::from_millis(60), progress_cb);
    progress.emit(OperationPhase::Inspecting, 0, 0, 0, 0, None, true);

    let limits = &options.limits;
    let canonical_root = prepare_destination_root(&options.destination_dir)?;

    let file = File::open(&options.archive_path)?;
    let archive_file_size = file.metadata()?.len();
    let mut archive =
        ZipArchive::new(BufReader::new(file)).map_err(|e| FlashPackError::ZipError(e.to_string()))?;

    let total_entries = archive.len();
    if total_entries > limits.max_entries {
        return Err(FlashPackError::SafetyLimitExceeded {
            limit: "max_entries".to_string(),
            detail: format!("archive contains {total_entries} entries, limit {}", limits.max_entries),
        });
    }

    let selected_set: Option<HashSet<String>> = options
        .selected_entries
        .as_ref()
        .map(|items| items.iter().cloned().collect());

    // First pass: strict validation of all selected (or all) entries before extracting
    let mut validated_indices = Vec::new();
    let mut seen_case_keys = HashSet::new();
    let mut declared_total_bytes = 0u64;
    let mut files_total = 0usize;
    let mut warnings = Vec::new();

    for idx in 0..total_entries {
        cancel.check()?;
        let entry = archive
            .by_index_raw(idx)
            .map_err(|e| FlashPackError::ZipError(e.to_string()))?;
        let raw_name = entry.name().to_string();
        let clean = validate_relative_path(&raw_name, limits.max_path_bytes)?;
        let key = normalize_case_key(&clean);
        if !seen_case_keys.insert(key) {
            return Err(FlashPackError::DuplicateEntry { path: clean });
        }

        if is_zip_symlink(entry.unix_mode()) {
            if !limits.allow_symlinks {
                return Err(FlashPackError::SymlinkDisallowed { path: clean });
            }
            warnings.push(format!("Skipped symlink '{clean}'"));
            continue;
        }

        if let Some(sel) = &selected_set {
            if !sel.contains(&clean) {
                continue;
            }
        }

        let uncomp = entry.size();
        if uncomp > limits.max_single_file_bytes {
            return Err(FlashPackError::SafetyLimitExceeded {
                limit: "max_single_file_bytes".to_string(),
                detail: format!("'{clean}' size {uncomp} exceeds {}", limits.max_single_file_bytes),
            });
        }
        declared_total_bytes = declared_total_bytes.saturating_add(uncomp);
        if declared_total_bytes > limits.max_total_uncompressed_bytes {
            return Err(FlashPackError::SafetyLimitExceeded {
                limit: "max_total_uncompressed_bytes".to_string(),
                detail: format!(
                    "total uncompressed size {declared_total_bytes} exceeds {}",
                    limits.max_total_uncompressed_bytes
                ),
            });
        }
        limits.check_compression_ratio(entry.compressed_size(), uncomp, &clean)?;

        if !entry.is_dir() {
            files_total += 1;
        }
        validated_indices.push((idx, clean, entry.is_dir(), uncomp));
    }

    let mut written_paths: Vec<PathBuf> = Vec::new();
    let mut files_processed = 0usize;
    let mut files_skipped = 0usize;
    let mut bytes_processed = 0u64;
    let mut buf = vec![0u8; 64 * 1024];

    let extract_res = (|| -> Result<()> {
        for (idx, clean_rel, is_dir, _declared_size) in validated_indices {
            cancel.check()?;
            let (_, target_path) =
                resolve_safe_destination_path(&canonical_root, &clean_rel, limits)?;

            if is_dir {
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

            let mut entry = archive
                .by_index(idx)
                .map_err(|e| FlashPackError::ZipError(e.to_string()))?;

            let out = File::create(&resolved_target)?;
            written_paths.push(resolved_target.clone());
            let mut out_writer = BufWriter::with_capacity(128 * 1024, out);
            let mut single_written = 0u64;

            loop {
                cancel.check()?;
                let n = entry.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                single_written += n as u64;
                if single_written > limits.max_single_file_bytes {
                    return Err(FlashPackError::SafetyLimitExceeded {
                        limit: "max_single_file_bytes".to_string(),
                        detail: format!("'{clean_rel}' stream exceeded max_single_file_bytes"),
                    });
                }
                bytes_processed += n as u64;
                if bytes_processed > limits.max_total_uncompressed_bytes {
                    return Err(FlashPackError::SafetyLimitExceeded {
                        limit: "max_total_uncompressed_bytes".to_string(),
                        detail: "extracted stream exceeded max_total_uncompressed_bytes".to_string(),
                    });
                }
                out_writer.write_all(&buf[..n])?;
                progress.emit(
                    OperationPhase::Extracting,
                    files_processed,
                    files_total,
                    bytes_processed,
                    declared_total_bytes,
                    Some(clean_rel.clone()),
                    false,
                );
            }
            out_writer.flush()?;
            files_processed += 1;
            progress.emit(
                OperationPhase::Extracting,
                files_processed,
                files_total,
                bytes_processed,
                declared_total_bytes,
                Some(clean_rel),
                false,
            );
        }
        Ok(())
    })();

    if let Err(err) = extract_res {
        if matches!(err, FlashPackError::Cancelled) {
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
        }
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
        format: ArchiveFormat::Zip,
        archive_path: options.archive_path.display().to_string(),
        destination_path: Some(canonical_root.display().to_string()),
        files_processed,
        files_skipped,
        files_failed: 0,
        input_bytes: archive_file_size,
        output_bytes: bytes_processed,
        compression_ratio: if bytes_processed > 0 {
            archive_file_size as f64 / bytes_processed as f64
        } else {
            1.0
        },
        elapsed_ms,
        throughput_mb_s,
        integrity_verified: true,
        warnings,
    })
}
