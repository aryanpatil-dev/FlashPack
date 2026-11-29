use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use flashpack_core::{
    normalize_case_key, validate_relative_path, EntryKind, FlashPackError, OverwritePolicy,
    Result, SafetyLimits,
};
use walkdir::WalkDir;

#[derive(Debug, Clone)]
pub struct StagedSourceEntry {
    pub archive_path: String,
    pub source_path: PathBuf,
    pub kind: EntryKind,
    pub size: u64,
    pub modified_unix_secs: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConflictResolution {
    Write(PathBuf),
    Skip,
}

/// Ensures destination directory exists and returns its canonical path.
pub fn prepare_destination_root(destination_dir: &Path) -> Result<PathBuf> {
    if destination_dir.exists() && !destination_dir.is_dir() {
        return Err(FlashPackError::InvalidOption {
            reason: format!(
                "destination '{}' exists and is not a directory",
                destination_dir.display()
            ),
        });
    }
    fs::create_dir_all(destination_dir)?;
    let canonical = fs::canonicalize(destination_dir)?;
    Ok(canonical)
}

/// Validates a relative path and maps it safely inside `canonical_root`,
/// verifying that existing parent directories do not escape via symlinks/junctions.
pub fn resolve_safe_destination_path(
    canonical_root: &Path,
    raw_entry_path: &str,
    limits: &SafetyLimits,
) -> Result<(String, PathBuf)> {
    let normalized = validate_relative_path(raw_entry_path, limits.max_path_bytes)?;
    let mut current = canonical_root.to_path_buf();
    let segments: Vec<&str> = normalized.split('/').collect();

    for (idx, seg) in segments.iter().enumerate() {
        current.push(seg);
        let is_last = idx + 1 == segments.len();
        if current.exists() {
            let meta = fs::symlink_metadata(&current)?;
            if meta.file_type().is_symlink() {
                return Err(FlashPackError::SymlinkDisallowed {
                    path: normalized.clone(),
                });
            }
            if !is_last || meta.is_dir() {
                let canon = fs::canonicalize(&current)?;
                if !canon.starts_with(canonical_root) {
                    return Err(FlashPackError::InvalidPath {
                        path: normalized,
                        reason: "resolved path escapes destination root".to_string(),
                    });
                }
            }
        }
    }

    // Final prefix check on logical path under canonical_root
    if !current.starts_with(canonical_root) {
        return Err(FlashPackError::InvalidPath {
            path: normalized,
            reason: "target path escapes destination root".to_string(),
        });
    }

    Ok((normalized, current))
}

/// Resolves an existing file conflict according to `OverwritePolicy`.
pub fn resolve_file_conflict(
    target: &Path,
    policy: OverwritePolicy,
) -> Result<ConflictResolution> {
    if !target.exists() {
        return Ok(ConflictResolution::Write(target.to_path_buf()));
    }
    let meta = fs::symlink_metadata(target)?;
    if meta.file_type().is_symlink() {
        return Err(FlashPackError::SymlinkDisallowed {
            path: target.display().to_string(),
        });
    }
    if meta.is_dir() {
        return Err(FlashPackError::Conflict {
            path: target.display().to_string(),
        });
    }

    match policy {
        OverwritePolicy::Abort => Err(FlashPackError::Conflict {
            path: target.display().to_string(),
        }),
        OverwritePolicy::Skip => Ok(ConflictResolution::Skip),
        OverwritePolicy::Replace => Ok(ConflictResolution::Write(target.to_path_buf())),
        OverwritePolicy::Rename => {
            let parent = target.parent().ok_or_else(|| FlashPackError::InvalidPath {
                path: target.display().to_string(),
                reason: "missing parent directory".to_string(),
            })?;
            let stem = target
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("file");
            let ext = target.extension().and_then(|e| e.to_str());

            for index in 1..=10_000u32 {
                let candidate_name = match ext {
                    Some(e) if !e.is_empty() => format!("{stem} ({index}).{e}"),
                    _ => format!("{stem} ({index})"),
                };
                let candidate = parent.join(candidate_name);
                if !candidate.exists() {
                    return Ok(ConflictResolution::Write(candidate));
                }
            }
            Err(FlashPackError::Conflict {
                path: target.display().to_string(),
            })
        }
    }
}

/// Collects and validates source files/directories for archiving.
pub fn collect_source_entries(
    sources: &[PathBuf],
    limits: &SafetyLimits,
) -> Result<(Vec<StagedSourceEntry>, Vec<String>)> {
    if sources.is_empty() {
        return Err(FlashPackError::InvalidOption {
            reason: "at least one source file or folder is required".to_string(),
        });
    }

    let mut entries = Vec::new();
    let mut warnings = Vec::new();
    let mut seen_case_keys = HashSet::new();

    for source in sources {
        if !source.exists() {
            return Err(FlashPackError::InvalidOption {
                reason: format!("source path '{}' does not exist", source.display()),
            });
        }
        let meta = fs::symlink_metadata(source)?;
        if meta.file_type().is_symlink() {
            warnings.push(format!(
                "Skipped symlink source '{}'",
                source.display()
            ));
            continue;
        }

        let base_name = source
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| FlashPackError::InvalidOption {
                reason: format!("invalid UTF-8 source name '{}'", source.display()),
            })?
            .to_string();

        if meta.is_file() {
            let rel = validate_relative_path(&base_name, limits.max_path_bytes)?;
            let key = normalize_case_key(&rel);
            if !seen_case_keys.insert(key) {
                return Err(FlashPackError::DuplicateEntry { path: rel });
            }
            let modified = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64);
            entries.push(StagedSourceEntry {
                archive_path: rel,
                source_path: source.clone(),
                kind: EntryKind::File,
                size: meta.len(),
                modified_unix_secs: modified,
            });
            continue;
        }

        for item in WalkDir::new(source).follow_links(false).sort_by_file_name() {
            let item = item.map_err(|e| FlashPackError::Io(std::io::Error::other(e.to_string())))?;
            if item.file_type().is_symlink() {
                warnings.push(format!("Skipped symlink '{}'", item.path().display()));
                continue;
            }
            let rel_from_source = item
                .path()
                .strip_prefix(source)
                .map_err(|e| FlashPackError::InvalidOption {
                    reason: e.to_string(),
                })?;

            let raw_rel = if rel_from_source.as_os_str().is_empty() {
                base_name.clone()
            } else {
                let mut joined = PathBuf::from(&base_name);
                joined.push(rel_from_source);
                joined.to_string_lossy().replace('\\', "/")
            };

            let rel = validate_relative_path(&raw_rel, limits.max_path_bytes)?;
            let key = normalize_case_key(&rel);
            if !seen_case_keys.insert(key) {
                return Err(FlashPackError::DuplicateEntry { path: rel });
            }

            if entries.len() >= limits.max_entries {
                return Err(FlashPackError::SafetyLimitExceeded {
                    limit: "max_entries".to_string(),
                    detail: format!("source entry count exceeds {}", limits.max_entries),
                });
            }

            let item_meta = item.metadata().map_err(|e| FlashPackError::Io(std::io::Error::other(e.to_string())))?;
            let modified = item_meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64);

            if item_meta.is_dir() {
                entries.push(StagedSourceEntry {
                    archive_path: rel,
                    source_path: item.path().to_path_buf(),
                    kind: EntryKind::Directory,
                    size: 0,
                    modified_unix_secs: modified,
                });
            } else if item_meta.is_file() {
                entries.push(StagedSourceEntry {
                    archive_path: rel,
                    source_path: item.path().to_path_buf(),
                    kind: EntryKind::File,
                    size: item_meta.len(),
                    modified_unix_secs: modified,
                });
            }
        }
    }

    Ok((entries, warnings))
}

pub fn cleanup_partial_paths(paths: &[PathBuf]) {
    for path in paths.iter().rev() {
        if path.is_file() {
            let _ = fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn conflict_policies_work_as_expected() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("report.txt");
        fs::write(&file, b"hello").unwrap();

        assert!(resolve_file_conflict(&file, OverwritePolicy::Abort).is_err());
        assert_eq!(
            resolve_file_conflict(&file, OverwritePolicy::Skip).unwrap(),
            ConflictResolution::Skip
        );
        assert_eq!(
            resolve_file_conflict(&file, OverwritePolicy::Replace).unwrap(),
            ConflictResolution::Write(file.clone())
        );
        assert_eq!(
            resolve_file_conflict(&file, OverwritePolicy::Rename).unwrap(),
            ConflictResolution::Write(dir.path().join("report (1).txt"))
        );
    }

    #[test]
    fn safe_destination_blocks_traversal() {
        let dir = tempdir().unwrap();
        let root = prepare_destination_root(dir.path()).unwrap();
        let limits = SafetyLimits::default();
        assert!(resolve_safe_destination_path(&root, "../escape.txt", &limits).is_err());
        assert!(resolve_safe_destination_path(&root, "C:\\escape.txt", &limits).is_err());
        let (rel, resolved) =
            resolve_safe_destination_path(&root, "nested/file.txt", &limits).unwrap();
        assert_eq!(rel, "nested/file.txt");
        assert!(resolved.starts_with(&root));
    }
}
