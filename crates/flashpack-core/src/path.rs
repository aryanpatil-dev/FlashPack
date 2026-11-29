use crate::{FlashPackError, Result};

/// Validates an archive entry relative path and returns its normalized forward-slash form.
/// Rejects path traversal, absolute paths, drive prefixes, UNC paths, NUL/control characters,
/// and reserved Windows path characters.
pub fn validate_relative_path(raw: &str, max_bytes: usize) -> Result<String> {
    if raw.is_empty() {
        return Err(FlashPackError::InvalidPath {
            path: raw.to_string(),
            reason: "empty path".to_string(),
        });
    }
    if raw.len() > max_bytes {
        return Err(FlashPackError::SafetyLimitExceeded {
            limit: "max_path_bytes".to_string(),
            detail: format!("path length {} exceeds {max_bytes}", raw.len()),
        });
    }
    if raw.bytes().any(|b| b == 0 || b < 0x20) {
        return Err(FlashPackError::InvalidPath {
            path: raw.to_string(),
            reason: "contains NUL or ASCII control characters".to_string(),
        });
    }

    // Reject absolute prefixes, UNC paths, and Windows drive prefixes (e.g. C:, C:\, \foo, /foo)
    if raw.starts_with('/') || raw.starts_with('\\') {
        return Err(FlashPackError::InvalidPath {
            path: raw.to_string(),
            reason: "absolute path is forbidden".to_string(),
        });
    }
    let bytes = raw.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return Err(FlashPackError::InvalidPath {
            path: raw.to_string(),
            reason: "drive letter prefix is forbidden".to_string(),
        });
    }

    let unified = raw.replace('\\', "/");
    let trimmed = unified.trim_end_matches('/');
    if trimmed.is_empty() {
        return Err(FlashPackError::InvalidPath {
            path: raw.to_string(),
            reason: "path resolves to root".to_string(),
        });
    }

    let mut clean_segments = Vec::new();
    for segment in trimmed.split('/') {
        if segment.is_empty() {
            return Err(FlashPackError::InvalidPath {
                path: raw.to_string(),
                reason: "contains empty path segment".to_string(),
            });
        }
        if segment == "." || segment == ".." {
            return Err(FlashPackError::InvalidPath {
                path: raw.to_string(),
                reason: format!("traversal segment '{segment}' is forbidden"),
            });
        }
        if segment.chars().any(|c| matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*')) {
            return Err(FlashPackError::InvalidPath {
                path: raw.to_string(),
                reason: format!("segment '{segment}' contains forbidden characters"),
            });
        }
        clean_segments.push(segment);
    }

    Ok(clean_segments.join("/"))
}

pub fn normalize_case_key(normalized_path: &str) -> String {
    normalized_path.to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_nested_paths() {
        assert_eq!(
            validate_relative_path("src/main.rs", 4096).unwrap(),
            "src/main.rs"
        );
        assert_eq!(
            validate_relative_path("docs/nested/readme.md", 4096).unwrap(),
            "docs/nested/readme.md"
        );
        assert_eq!(
            validate_relative_path("assets\\logo.png", 4096).unwrap(),
            "assets/logo.png"
        );
        assert_eq!(validate_relative_path("dir/", 4096).unwrap(), "dir");
    }

    #[test]
    fn rejects_traversal_and_absolute_paths() {
        assert!(validate_relative_path("../secret.txt", 4096).is_err());
        assert!(validate_relative_path("a/../../secret.txt", 4096).is_err());
        assert!(validate_relative_path("/etc/passwd", 4096).is_err());
        assert!(validate_relative_path("\\Windows\\System32", 4096).is_err());
        assert!(validate_relative_path("C:\\Users\\test.txt", 4096).is_err());
        assert!(validate_relative_path("C:relative.txt", 4096).is_err());
        assert!(validate_relative_path("\\\\server\\share\\file", 4096).is_err());
        assert!(validate_relative_path("foo\0bar", 4096).is_err());
        assert!(validate_relative_path("./dot", 4096).is_err());
        assert!(validate_relative_path("a//b", 4096).is_err());
    }
}
