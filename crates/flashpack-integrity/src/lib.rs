use std::io::Read;

use flashpack_core::{FlashPackError, Result};

pub fn blake3_bytes(data: &[u8]) -> [u8; 32] {
    *blake3::hash(data).as_bytes()
}

pub fn blake3_hex(digest: &[u8; 32]) -> String {
    blake3::Hash::from_bytes(*digest).to_hex().to_string()
}

pub fn verify_blake3_bytes(data: &[u8], expected: &[u8; 32], context: &str) -> Result<()> {
    let actual = blake3_bytes(data);
    if &actual != expected {
        return Err(FlashPackError::ChecksumMismatch {
            context: context.to_string(),
        });
    }
    Ok(())
}

pub fn hash_reader_blake3<R: Read>(mut reader: R) -> Result<([u8; 32], u64)> {
    let mut hasher = blake3::Hasher::new();
    let mut buf = [0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        total += n as u64;
    }
    Ok((*hasher.finalize().as_bytes(), total))
}

pub fn crc32_bytes(data: &[u8]) -> u32 {
    let mut hasher = crc32fast::Hasher::new();
    hasher.update(data);
    hasher.finalize()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blake3_round_trip_and_mismatch() {
        let data = b"flashpack integrity test";
        let digest = blake3_bytes(data);
        assert!(verify_blake3_bytes(data, &digest, "test").is_ok());

        let mut bad = digest;
        bad[0] ^= 0xff;
        assert!(verify_blake3_bytes(data, &bad, "test").is_err());
    }
}
