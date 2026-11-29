use thiserror::Error;

pub type Result<T> = std::result::Result<T, FlashPackError>;

#[derive(Debug, Error)]
pub enum FlashPackError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Unsafe or invalid archive path '{path}': {reason}")]
    InvalidPath { path: String, reason: String },

    #[error("Symlink entry '{path}' is disallowed by extraction safety policy")]
    SymlinkDisallowed { path: String },

    #[error("Duplicate or case-conflicting archive path '{path}'")]
    DuplicateEntry { path: String },

    #[error("Unsupported archive format version {major}.{minor}")]
    UnsupportedVersion { major: u16, minor: u16 },

    #[error("Malformed archive: {reason}")]
    MalformedArchive { reason: String },

    #[error("Integrity check failed ({context})")]
    ChecksumMismatch { context: String },

    #[error("Safety limit exceeded ({limit}): {detail}")]
    SafetyLimitExceeded { limit: String, detail: String },

    #[error("Destination conflict at '{path}'")]
    Conflict { path: String },

    #[error("Operation cancelled by user")]
    Cancelled,

    #[error("Invalid option: {reason}")]
    InvalidOption { reason: String },

    #[error("ZIP engine error: {0}")]
    ZipError(String),
}

impl FlashPackError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Io(_) => "IO_ERROR",
            Self::InvalidPath { .. } => "INVALID_PATH",
            Self::SymlinkDisallowed { .. } => "SYMLINK_DISALLOWED",
            Self::DuplicateEntry { .. } => "DUPLICATE_ENTRY",
            Self::UnsupportedVersion { .. } => "UNSUPPORTED_VERSION",
            Self::MalformedArchive { .. } => "MALFORMED_ARCHIVE",
            Self::ChecksumMismatch { .. } => "CHECKSUM_MISMATCH",
            Self::SafetyLimitExceeded { .. } => "SAFETY_LIMIT_EXCEEDED",
            Self::Conflict { .. } => "DESTINATION_CONFLICT",
            Self::Cancelled => "CANCELLED",
            Self::InvalidOption { .. } => "INVALID_OPTION",
            Self::ZipError(_) => "ZIP_ERROR",
        }
    }
}
