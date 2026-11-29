use serde::{Deserialize, Serialize};

pub const MIN_CHUNK_SIZE: usize = 64 * 1024; // 64 KiB
pub const DEFAULT_CHUNK_SIZE: usize = 1024 * 1024; // 1 MiB
pub const MAX_CHUNK_SIZE: usize = 16 * 1024 * 1024; // 16 MiB

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SafetyLimits {
    pub max_entries: usize,
    pub max_path_bytes: usize,
    pub max_single_file_bytes: u64,
    pub max_total_uncompressed_bytes: u64,
    pub max_compression_ratio: u64,
    pub ratio_check_min_bytes: u64,
    pub allow_symlinks: bool,
}

impl Default for SafetyLimits {
    fn default() -> Self {
        Self {
            max_entries: 100_000,
            max_path_bytes: 4096,
            max_single_file_bytes: 16 * 1024 * 1024 * 1024, // 16 GiB
            max_total_uncompressed_bytes: 64 * 1024 * 1024 * 1024, // 64 GiB
            max_compression_ratio: 1000,
            ratio_check_min_bytes: 1024 * 1024, // 1 MiB floor before ratio triggers
            allow_symlinks: false,
        }
    }
}

impl SafetyLimits {
    pub fn check_compression_ratio(
        &self,
        compressed_bytes: u64,
        uncompressed_bytes: u64,
        context: &str,
    ) -> crate::Result<()> {
        if uncompressed_bytes < self.ratio_check_min_bytes {
            return Ok(());
        }
        if compressed_bytes == 0 {
            return Err(crate::FlashPackError::SafetyLimitExceeded {
                limit: "max_compression_ratio".to_string(),
                detail: format!("{context}: non-empty payload claims 0 compressed bytes"),
            });
        }
        let ratio = uncompressed_bytes / compressed_bytes;
        if ratio > self.max_compression_ratio {
            return Err(crate::FlashPackError::SafetyLimitExceeded {
                limit: "max_compression_ratio".to_string(),
                detail: format!(
                    "{context}: ratio {ratio}x exceeds limit {}x",
                    self.max_compression_ratio
                ),
            });
        }
        Ok(())
    }
}
