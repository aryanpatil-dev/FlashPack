use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};

use flashpack_core::{
    ArchiveFormat, CancellationToken, CreateArchiveOptions, ExtractArchiveOptions, FlashPackError,
    OverwritePolicy, SafetyLimits, MIN_CHUNK_SIZE,
};
use flashpack_native::{create_fpk, extract_fpk, inspect_fpk};
use tempfile::tempdir;

#[test]
fn fpk_round_trip_multichunk_empty_unicode_and_selective_extraction() {
    let dir = tempdir().unwrap();
    let src = dir.path().join("workspace_📦");
    fs::create_dir_all(src.join("sub/dir")).unwrap();
    fs::write(src.join("empty.txt"), b"").unwrap();
    // 260 KiB payload across multiple 64 KiB chunks to exercise chunk boundaries & Rayon
    let big_payload: Vec<u8> = (0..260_000).map(|i| (i % 251) as u8).collect();
    fs::write(src.join("sub/dir/large_blob.bin"), &big_payload).unwrap();
    fs::write(src.join("notes_日本語.md"), "# FlashPack FPK\nVerified content.").unwrap();

    let archive_path = dir.path().join("test.fpk");
    let cancel = CancellationToken::new();

    let summary = create_fpk(
        &CreateArchiveOptions {
            sources: vec![src.clone()],
            output_path: archive_path.clone(),
            format: ArchiveFormat::Fpk,
            compression_level: 3,
            chunk_size: MIN_CHUNK_SIZE,
            max_workers: 4,
        },
        "fpk-create-1",
        None,
        &cancel,
    )
    .unwrap();
    assert_eq!(summary.files_processed, 3);
    assert!(summary.integrity_verified);

    let insp = inspect_fpk(&archive_path, &SafetyLimits::default()).unwrap();
    assert!(insp.metadata_verified);
    assert!(insp.chunk_count >= 5);
    assert_eq!(insp.format_version, "FPK v1.0");

    // Selective extraction of only large_blob.bin
    let sel_dest = dir.path().join("sel_out");
    let sel_sum = extract_fpk(
        &ExtractArchiveOptions {
            archive_path: archive_path.clone(),
            destination_dir: sel_dest.clone(),
            selected_entries: Some(vec!["workspace_📦/sub/dir/large_blob.bin".to_string()]),
            overwrite_policy: OverwritePolicy::Abort,
            verify_integrity: true,
            max_workers: 4,
            limits: SafetyLimits::default(),
        },
        "fpk-ext-sel",
        None,
        &cancel,
    )
    .unwrap();
    assert_eq!(sel_sum.files_processed, 1);
    assert_eq!(
        fs::read(sel_dest.join("workspace_📦/sub/dir/large_blob.bin")).unwrap(),
        big_payload
    );
    assert!(!sel_dest.join("workspace_📦/empty.txt").exists());

    // Full extraction + overwrite policy tests
    let full_dest = dir.path().join("full_out");
    extract_fpk(
        &ExtractArchiveOptions {
            archive_path: archive_path.clone(),
            destination_dir: full_dest.clone(),
            selected_entries: None,
            overwrite_policy: OverwritePolicy::Abort,
            verify_integrity: true,
            max_workers: 2,
            limits: SafetyLimits::default(),
        },
        "fpk-ext-full",
        None,
        &cancel,
    )
    .unwrap();
    assert_eq!(
        fs::read(full_dest.join("workspace_📦/empty.txt")).unwrap(),
        b""
    );

    // Abort on second run
    let abort_err = extract_fpk(
        &ExtractArchiveOptions {
            archive_path: archive_path.clone(),
            destination_dir: full_dest.clone(),
            selected_entries: None,
            overwrite_policy: OverwritePolicy::Abort,
            verify_integrity: true,
            max_workers: 2,
            limits: SafetyLimits::default(),
        },
        "fpk-ext-abort",
        None,
        &cancel,
    )
    .unwrap_err();
    assert!(matches!(abort_err, FlashPackError::Conflict { .. }));

    // Skip on existing
    let skip_sum = extract_fpk(
        &ExtractArchiveOptions {
            archive_path: archive_path.clone(),
            destination_dir: full_dest.clone(),
            selected_entries: None,
            overwrite_policy: OverwritePolicy::Skip,
            verify_integrity: true,
            max_workers: 2,
            limits: SafetyLimits::default(),
        },
        "fpk-ext-skip",
        None,
        &cancel,
    )
    .unwrap();
    assert_eq!(skip_sum.files_skipped, 3);

    // Rename on existing
    let rename_sum = extract_fpk(
        &ExtractArchiveOptions {
            archive_path,
            destination_dir: full_dest.clone(),
            selected_entries: None,
            overwrite_policy: OverwritePolicy::Rename,
            verify_integrity: true,
            max_workers: 2,
            limits: SafetyLimits::default(),
        },
        "fpk-ext-rename",
        None,
        &cancel,
    )
    .unwrap();
    assert_eq!(rename_sum.files_processed, 3);
    assert!(full_dest.join("workspace_📦/empty (1).txt").exists());
}

#[test]
fn fpk_rejects_unsupported_version_truncated_and_corrupted_payload() {
    let dir = tempdir().unwrap();
    let src = dir.path().join("sample.txt");
    fs::write(&src, b"Hello integrity world repeated several times! ".repeat(200)).unwrap();

    let archive_path = dir.path().join("valid.fpk");
    create_fpk(
        &CreateArchiveOptions {
            sources: vec![src],
            output_path: archive_path.clone(),
            format: ArchiveFormat::Fpk,
            compression_level: 3,
            chunk_size: MIN_CHUNK_SIZE,
            max_workers: 1,
        },
        "fpk-create",
        None,
        &CancellationToken::new(),
    )
    .unwrap();

    let original_bytes = fs::read(&archive_path).unwrap();

    // 1. Unsupported version (major = 99)
    let mut bad_ver = original_bytes.clone();
    bad_ver[8..10].copy_from_slice(&99u16.to_le_bytes());
    let bad_ver_path = dir.path().join("bad_ver.fpk");
    fs::write(&bad_ver_path, &bad_ver).unwrap();
    let err = inspect_fpk(&bad_ver_path, &SafetyLimits::default()).unwrap_err();
    assert!(matches!(err, FlashPackError::UnsupportedVersion { major: 99, .. }));

    // 2. Truncated archive
    let trunc_path = dir.path().join("trunc.fpk");
    fs::write(&trunc_path, &original_bytes[..original_bytes.len() - 20]).unwrap();
    let err = inspect_fpk(&trunc_path, &SafetyLimits::default()).unwrap_err();
    assert!(matches!(err, FlashPackError::MalformedArchive { .. }));

    // 3. Corrupted payload byte -> BLAKE3 mismatch on extraction
    let mut corrupt = original_bytes.clone();
    corrupt[70] ^= 0xAA;
    let corrupt_path = dir.path().join("corrupt.fpk");
    {
        let mut f = fs::File::create(&corrupt_path).unwrap();
        f.write_all(&corrupt).unwrap();
    }
    let dest = dir.path().join("corrupt_out");
    let err = extract_fpk(
        &ExtractArchiveOptions {
            archive_path: corrupt_path,
            destination_dir: dest.clone(),
            selected_entries: None,
            overwrite_policy: OverwritePolicy::Abort,
            verify_integrity: true,
            max_workers: 1,
            limits: SafetyLimits::default(),
        },
        "fpk-corrupt",
        None,
        &CancellationToken::new(),
    )
    .unwrap_err();
    assert!(matches!(
        err,
        FlashPackError::ChecksumMismatch { .. } | FlashPackError::MalformedArchive { .. }
    ));
    // Partial output must be cleaned up on failure
    assert!(!dest.join("sample.txt").exists());
}

#[test]
fn fpk_rejects_inflated_entry_count_before_allocation() {
    let dir = tempdir().unwrap();
    let src = dir.path().join("tiny.txt");
    fs::write(&src, b"tiny").unwrap();

    let archive_path = dir.path().join("tiny.fpk");
    create_fpk(
        &CreateArchiveOptions {
            sources: vec![src],
            output_path: archive_path.clone(),
            format: ArchiveFormat::Fpk,
            compression_level: 1,
            chunk_size: MIN_CHUNK_SIZE,
            max_workers: 1,
        },
        "fpk-tiny",
        None,
        &CancellationToken::new(),
    )
    .unwrap();

    let mut f = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&archive_path)
        .unwrap();
    let mut buf = Vec::new();
    f.read_to_end(&mut buf).unwrap();
    // Corrupt entry_count to huge value; header metadata BLAKE3 or safety check catches it safely
    f.seek(SeekFrom::Start(32)).unwrap();
    f.write_all(&u64::MAX.to_le_bytes()).unwrap();
    drop(f);

    let err = inspect_fpk(&archive_path, &SafetyLimits::default()).unwrap_err();
    assert!(matches!(
        err,
        FlashPackError::ChecksumMismatch { .. } | FlashPackError::SafetyLimitExceeded { .. }
    ));
}
