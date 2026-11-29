use std::collections::HashSet;

use flashpack_core::{
    normalize_case_key, validate_relative_path, EntryKind, FlashPackError, Result, SafetyLimits,
    MIN_CHUNK_SIZE, MAX_CHUNK_SIZE,
};

pub const FPK_MAGIC: [u8; 8] = *b"FPKARCH\0";
pub const FPK_FOOTER_MAGIC: [u8; 8] = *b"FPKEND!\0";
pub const FPK_VERSION_MAJOR: u16 = 1;
pub const FPK_VERSION_MINOR: u16 = 0;

pub const HEADER_SIZE: usize = 64;
pub const CHUNK_RECORD_SIZE: usize = 64;
pub const FOOTER_SIZE: usize = 56;

pub const FLAG_ZSTD_ENABLED: u32 = 1 << 0;
pub const CODEC_RAW: u16 = 0;
pub const CODEC_ZSTD: u16 = 1;

pub const MAX_MANIFEST_BYTES: usize = 128 * 1024 * 1024; // 128 MiB cap

#[derive(Debug, Clone)]
pub struct FpkHeader {
    pub version_major: u16,
    pub version_minor: u16,
    pub flags: u32,
    pub chunk_size: u32,
    pub chunk_count: u64,
    pub entry_count: u64,
    pub chunk_table_offset: u64,
    pub manifest_offset: u64,
    pub footer_offset: u64,
}

impl FpkHeader {
    pub fn to_bytes(&self) -> [u8; HEADER_SIZE] {
        let mut out = [0u8; HEADER_SIZE];
        out[0..8].copy_from_slice(&FPK_MAGIC);
        out[8..10].copy_from_slice(&self.version_major.to_le_bytes());
        out[10..12].copy_from_slice(&self.version_minor.to_le_bytes());
        out[12..16].copy_from_slice(&self.flags.to_le_bytes());
        out[16..20].copy_from_slice(&self.chunk_size.to_le_bytes());
        // 20..24 reserved = 0
        out[24..32].copy_from_slice(&self.chunk_count.to_le_bytes());
        out[32..40].copy_from_slice(&self.entry_count.to_le_bytes());
        out[40..48].copy_from_slice(&self.chunk_table_offset.to_le_bytes());
        out[48..56].copy_from_slice(&self.manifest_offset.to_le_bytes());
        out[56..64].copy_from_slice(&self.footer_offset.to_le_bytes());
        out
    }

    pub fn from_bytes(buf: &[u8; HEADER_SIZE]) -> Result<Self> {
        if buf[0..8] != FPK_MAGIC {
            return Err(FlashPackError::MalformedArchive {
                reason: "invalid FPK magic header".to_string(),
            });
        }
        let version_major = u16::from_le_bytes([buf[8], buf[9]]);
        let version_minor = u16::from_le_bytes([buf[10], buf[11]]);
        if version_major != FPK_VERSION_MAJOR {
            return Err(FlashPackError::UnsupportedVersion {
                major: version_major,
                minor: version_minor,
            });
        }
        let flags = u32::from_le_bytes(buf[12..16].try_into().unwrap());
        if (flags & !FLAG_ZSTD_ENABLED) != 0 {
            return Err(FlashPackError::MalformedArchive {
                reason: format!("unsupported header flags 0x{flags:08x}"),
            });
        }
        let chunk_size = u32::from_le_bytes(buf[16..20].try_into().unwrap());
        if (chunk_size as usize) < MIN_CHUNK_SIZE || (chunk_size as usize) > MAX_CHUNK_SIZE {
            return Err(FlashPackError::MalformedArchive {
                reason: format!("invalid chunk_size {chunk_size}"),
            });
        }
        let reserved = u32::from_le_bytes(buf[20..24].try_into().unwrap());
        if reserved != 0 {
            return Err(FlashPackError::MalformedArchive {
                reason: "non-zero reserved field in header".to_string(),
            });
        }
        Ok(Self {
            version_major,
            version_minor,
            flags,
            chunk_size,
            chunk_count: u64::from_le_bytes(buf[24..32].try_into().unwrap()),
            entry_count: u64::from_le_bytes(buf[32..40].try_into().unwrap()),
            chunk_table_offset: u64::from_le_bytes(buf[40..48].try_into().unwrap()),
            manifest_offset: u64::from_le_bytes(buf[48..56].try_into().unwrap()),
            footer_offset: u64::from_le_bytes(buf[56..64].try_into().unwrap()),
        })
    }
}

#[derive(Debug, Clone)]
pub struct ChunkRecord {
    pub payload_offset: u64,
    pub compressed_size: u64,
    pub uncompressed_size: u64,
    pub codec: u16,
    pub blake3_uncompressed: [u8; 32],
}

impl ChunkRecord {
    pub fn to_bytes(&self) -> [u8; CHUNK_RECORD_SIZE] {
        let mut out = [0u8; CHUNK_RECORD_SIZE];
        out[0..8].copy_from_slice(&self.payload_offset.to_le_bytes());
        out[8..16].copy_from_slice(&self.compressed_size.to_le_bytes());
        out[16..24].copy_from_slice(&self.uncompressed_size.to_le_bytes());
        out[24..26].copy_from_slice(&self.codec.to_le_bytes());
        // 26..32 flags + reserved = 0
        out[32..64].copy_from_slice(&self.blake3_uncompressed);
        out
    }

    pub fn from_bytes(buf: &[u8; CHUNK_RECORD_SIZE]) -> Result<Self> {
        let codec = u16::from_le_bytes([buf[24], buf[25]]);
        if codec != CODEC_RAW && codec != CODEC_ZSTD {
            return Err(FlashPackError::MalformedArchive {
                reason: format!("unknown chunk codec {codec}"),
            });
        }
        let mut blake3_uncompressed = [0u8; 32];
        blake3_uncompressed.copy_from_slice(&buf[32..64]);
        Ok(Self {
            payload_offset: u64::from_le_bytes(buf[0..8].try_into().unwrap()),
            compressed_size: u64::from_le_bytes(buf[8..16].try_into().unwrap()),
            uncompressed_size: u64::from_le_bytes(buf[16..24].try_into().unwrap()),
            codec,
            blake3_uncompressed,
        })
    }
}

#[derive(Debug, Clone)]
pub struct FpkFooter {
    pub total_file_size: u64,
    pub header_and_meta_len: u64,
    pub metadata_blake3: [u8; 32],
}

impl FpkFooter {
    pub fn to_bytes(&self) -> [u8; FOOTER_SIZE] {
        let mut out = [0u8; FOOTER_SIZE];
        out[0..8].copy_from_slice(&FPK_FOOTER_MAGIC);
        out[8..16].copy_from_slice(&self.total_file_size.to_le_bytes());
        out[16..24].copy_from_slice(&self.header_and_meta_len.to_le_bytes());
        out[24..56].copy_from_slice(&self.metadata_blake3);
        out
    }

    pub fn from_bytes(buf: &[u8; FOOTER_SIZE]) -> Result<Self> {
        if buf[0..8] != FPK_FOOTER_MAGIC {
            return Err(FlashPackError::MalformedArchive {
                reason: "invalid or truncated FPK footer".to_string(),
            });
        }
        let mut metadata_blake3 = [0u8; 32];
        metadata_blake3.copy_from_slice(&buf[24..56]);
        Ok(Self {
            total_file_size: u64::from_le_bytes(buf[8..16].try_into().unwrap()),
            header_and_meta_len: u64::from_le_bytes(buf[16..24].try_into().unwrap()),
            metadata_blake3,
        })
    }
}

#[derive(Debug, Clone)]
pub struct ManifestEntry {
    pub kind: EntryKind,
    pub modified_unix_secs: Option<i64>,
    pub path: String,
    pub uncompressed_size: u64,
    pub file_blake3: [u8; 32],
    pub chunk_indices: Vec<u32>,
}

pub fn encode_manifest(entries: &[ManifestEntry], compression_level: i32) -> Result<Vec<u8>> {
    let mut raw = Vec::new();
    for entry in entries {
        let kind_byte: u8 = match entry.kind {
            EntryKind::File => 0,
            EntryKind::Directory => 1,
            EntryKind::Symlink => {
                return Err(FlashPackError::SymlinkDisallowed {
                    path: entry.path.clone(),
                })
            }
        };
        let (flags, mtime) = match entry.modified_unix_secs {
            Some(ts) => (1u8, ts),
            None => (0u8, 0i64),
        };
        let path_bytes = entry.path.as_bytes();
        let path_len = u16::try_from(path_bytes.len()).map_err(|_| {
            FlashPackError::SafetyLimitExceeded {
                limit: "max_path_bytes".to_string(),
                detail: "path exceeds u16 length".to_string(),
            }
        })?;
        let chunk_count = u32::try_from(entry.chunk_indices.len()).map_err(|_| {
            FlashPackError::MalformedArchive {
                reason: "entry chunk count exceeds u32".to_string(),
            }
        })?;

        raw.push(kind_byte);
        raw.push(flags);
        raw.extend_from_slice(&0u32.to_le_bytes()); // permissions placeholder
        raw.extend_from_slice(&mtime.to_le_bytes());
        raw.extend_from_slice(&path_len.to_le_bytes());
        raw.extend_from_slice(path_bytes);
        raw.extend_from_slice(&entry.uncompressed_size.to_le_bytes());
        raw.extend_from_slice(&entry.file_blake3);
        raw.extend_from_slice(&chunk_count.to_le_bytes());
        for idx in &entry.chunk_indices {
            raw.extend_from_slice(&idx.to_le_bytes());
        }
    }

    let raw_len = u32::try_from(raw.len()).map_err(|_| FlashPackError::MalformedArchive {
        reason: "manifest exceeds 4 GiB".to_string(),
    })?;

    let mut out = Vec::new();
    if raw.len() > 256 {
        if let Ok(compressed) = zstd::bulk::compress(&raw, compression_level) {
            if compressed.len() < raw.len() {
                out.extend_from_slice(&(CODEC_ZSTD as u32).to_le_bytes());
                out.extend_from_slice(&raw_len.to_le_bytes());
                out.extend_from_slice(&compressed);
                return Ok(out);
            }
        }
    }

    out.extend_from_slice(&(CODEC_RAW as u32).to_le_bytes());
    out.extend_from_slice(&raw_len.to_le_bytes());
    out.extend_from_slice(&raw);
    Ok(out)
}

struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn read_exact(&mut self, len: usize) -> Result<&'a [u8]> {
        let end = self
            .pos
            .checked_add(len)
            .ok_or_else(|| FlashPackError::MalformedArchive {
                reason: "manifest cursor overflow".to_string(),
            })?;
        if end > self.data.len() {
            return Err(FlashPackError::MalformedArchive {
                reason: "unexpected end of manifest".to_string(),
            });
        }
        let slice = &self.data[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn read_u8(&mut self) -> Result<u8> {
        Ok(self.read_exact(1)?[0])
    }

    fn read_u16(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.read_exact(2)?.try_into().unwrap()))
    }

    fn read_u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.read_exact(4)?.try_into().unwrap()))
    }

    fn read_u64(&mut self) -> Result<u64> {
        Ok(u64::from_le_bytes(self.read_exact(8)?.try_into().unwrap()))
    }

    fn read_i64(&mut self) -> Result<i64> {
        Ok(i64::from_le_bytes(self.read_exact(8)?.try_into().unwrap()))
    }
}

pub fn decode_manifest(
    section: &[u8],
    expected_entries: u64,
    chunk_count: u64,
    limits: &SafetyLimits,
) -> Result<Vec<ManifestEntry>> {
    if expected_entries > limits.max_entries as u64 {
        return Err(FlashPackError::SafetyLimitExceeded {
            limit: "max_entries".to_string(),
            detail: format!("manifest declares {expected_entries} entries, limit {}", limits.max_entries),
        });
    }
    if section.len() < 8 {
        return Err(FlashPackError::MalformedArchive {
            reason: "manifest header truncated".to_string(),
        });
    }

    let codec = u32::from_le_bytes(section[0..4].try_into().unwrap());
    let uncomp_len = u32::from_le_bytes(section[4..8].try_into().unwrap()) as usize;
    if uncomp_len > MAX_MANIFEST_BYTES {
        return Err(FlashPackError::SafetyLimitExceeded {
            limit: "max_manifest_bytes".to_string(),
            detail: format!("manifest size {uncomp_len} exceeds {MAX_MANIFEST_BYTES}"),
        });
    }

    let payload = &section[8..];
    let raw_owned;
    let raw: &[u8] = match codec as u16 {
        CODEC_RAW => {
            if payload.len() != uncomp_len {
                return Err(FlashPackError::MalformedArchive {
                    reason: "raw manifest length mismatch".to_string(),
                });
            }
            payload
        }
        CODEC_ZSTD => {
            raw_owned = zstd::bulk::decompress(payload, uncomp_len).map_err(|e| {
                FlashPackError::MalformedArchive {
                    reason: format!("corrupt compressed manifest: {e}"),
                }
            })?;
            if raw_owned.len() != uncomp_len {
                return Err(FlashPackError::MalformedArchive {
                    reason: "decompressed manifest length mismatch".to_string(),
                });
            }
            &raw_owned
        }
        other => {
            return Err(FlashPackError::MalformedArchive {
                reason: format!("unknown manifest codec {other}"),
            })
        }
    };

    let mut cursor = Cursor::new(raw);
    let mut entries = Vec::with_capacity(expected_entries as usize);
    let mut seen_case_keys = HashSet::new();

    for _ in 0..expected_entries {
        let kind = match cursor.read_u8()? {
            0 => EntryKind::File,
            1 => EntryKind::Directory,
            other => {
                return Err(FlashPackError::MalformedArchive {
                    reason: format!("unknown manifest entry kind {other}"),
                })
            }
        };
        let flags = cursor.read_u8()?;
        let _permissions = cursor.read_u32()?;
        let mtime_raw = cursor.read_i64()?;
        let modified_unix_secs = if (flags & 1) != 0 {
            Some(mtime_raw)
        } else {
            None
        };

        let path_len = cursor.read_u16()? as usize;
        if path_len == 0 || path_len > limits.max_path_bytes {
            return Err(FlashPackError::SafetyLimitExceeded {
                limit: "max_path_bytes".to_string(),
                detail: format!("manifest path length {path_len} out of bounds"),
            });
        }
        let path_bytes = cursor.read_exact(path_len)?;
        let raw_path = std::str::from_utf8(path_bytes).map_err(|_| {
            FlashPackError::MalformedArchive {
                reason: "manifest path is not valid UTF-8".to_string(),
            }
        })?;
        let clean_path = validate_relative_path(raw_path, limits.max_path_bytes)?;
        let case_key = normalize_case_key(&clean_path);
        if !seen_case_keys.insert(case_key) {
            return Err(FlashPackError::DuplicateEntry { path: clean_path });
        }

        let uncompressed_size = cursor.read_u64()?;
        let mut file_blake3 = [0u8; 32];
        file_blake3.copy_from_slice(cursor.read_exact(32)?);
        let span_count = cursor.read_u32()? as usize;

        // Prevent huge allocation before checking remaining cursor bytes
        let needed_bytes = span_count.checked_mul(4).ok_or_else(|| {
            FlashPackError::MalformedArchive {
                reason: "chunk span byte count overflow".to_string(),
            }
        })?;
        if cursor.pos + needed_bytes > cursor.data.len() {
            return Err(FlashPackError::MalformedArchive {
                reason: "chunk span exceeds manifest buffer".to_string(),
            });
        }

        let mut chunk_indices = Vec::with_capacity(span_count);
        for _ in 0..span_count {
            let idx = cursor.read_u32()?;
            if (idx as u64) >= chunk_count {
                return Err(FlashPackError::MalformedArchive {
                    reason: format!("chunk index {idx} out of bounds ({chunk_count})"),
                });
            }
            chunk_indices.push(idx);
        }

        entries.push(ManifestEntry {
            kind,
            modified_unix_secs,
            path: clean_path,
            uncompressed_size,
            file_blake3,
            chunk_indices,
        });
    }

    if cursor.pos != cursor.data.len() {
        return Err(FlashPackError::MalformedArchive {
            reason: "trailing bytes inside manifest".to_string(),
        });
    }

    Ok(entries)
}
