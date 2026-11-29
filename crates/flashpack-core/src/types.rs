use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::limits::{SafetyLimits, DEFAULT_CHUNK_SIZE};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ArchiveFormat {
    Zip,
    Fpk,
}

impl ArchiveFormat {
    pub fn extension(&self) -> &'static str {
        match self {
            Self::Zip => "zip",
            Self::Fpk => "fpk",
        }
    }

    pub fn detect_from_path(path: &std::path::Path) -> Option<Self> {
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        match ext.as_str() {
            "zip" => Some(Self::Zip),
            "fpk" => Some(Self::Fpk),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OverwritePolicy {
    Abort,
    Skip,
    Rename,
    Replace,
}

impl Default for OverwritePolicy {
    fn default() -> Self {
        Self::Abort
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryKind {
    File,
    Directory,
    Symlink,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArchiveEntryInfo {
    pub path: String,
    pub kind: EntryKind,
    pub uncompressed_size: u64,
    pub compressed_size: u64,
    pub modified_unix_secs: Option<i64>,
    pub chunk_count: usize,
    pub blake3_hex: Option<String>,
    pub crc32: Option<u32>,
    pub is_safe: bool,
    pub safety_warning: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArchiveInspection {
    pub path: String,
    pub format: ArchiveFormat,
    pub format_version: String,
    pub file_size: u64,
    pub total_uncompressed_size: u64,
    pub total_compressed_size: u64,
    pub entry_count: usize,
    pub chunk_count: usize,
    pub chunk_size: Option<u32>,
    pub metadata_verified: bool,
    pub warnings: Vec<String>,
    pub entries: Vec<ArchiveEntryInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateArchiveOptions {
    pub sources: Vec<PathBuf>,
    pub output_path: PathBuf,
    pub format: ArchiveFormat,
    #[serde(default = "default_compression_level")]
    pub compression_level: i32,
    #[serde(default = "default_chunk_size")]
    pub chunk_size: usize,
    #[serde(default)]
    pub max_workers: usize,
}

fn default_compression_level() -> i32 {
    3
}

fn default_chunk_size() -> usize {
    DEFAULT_CHUNK_SIZE
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractArchiveOptions {
    pub archive_path: PathBuf,
    pub destination_dir: PathBuf,
    #[serde(default)]
    pub selected_entries: Option<Vec<String>>,
    #[serde(default)]
    pub overwrite_policy: OverwritePolicy,
    #[serde(default = "default_true")]
    pub verify_integrity: bool,
    #[serde(default)]
    pub max_workers: usize,
    #[serde(default)]
    pub limits: SafetyLimits,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OperationPhase {
    Scanning,
    Compressing,
    WritingMetadata,
    Inspecting,
    Extracting,
    Verifying,
    CleaningUp,
    Completed,
    Cancelled,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OperationProgress {
    pub operation_id: String,
    pub phase: OperationPhase,
    pub files_completed: usize,
    pub files_total: usize,
    pub bytes_processed: u64,
    pub bytes_total: u64,
    pub current_path: Option<String>,
    pub elapsed_ms: u64,
    pub throughput_mb_s: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OperationKind {
    Create,
    Extract,
    Inspect,
    Benchmark,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OperationSummary {
    pub operation_id: String,
    pub operation_kind: OperationKind,
    pub format: ArchiveFormat,
    pub archive_path: String,
    pub destination_path: Option<String>,
    pub files_processed: usize,
    pub files_skipped: usize,
    pub files_failed: usize,
    pub input_bytes: u64,
    pub output_bytes: u64,
    pub compression_ratio: f64,
    pub elapsed_ms: u64,
    pub throughput_mb_s: f64,
    pub integrity_verified: bool,
    pub warnings: Vec<String>,
}
