use std::fs::{self, File};
use std::io::Write;
use std::sync::Arc;

use flashpack_core::{
    ArchiveFormat, CancellationToken, CreateArchiveOptions, ExtractArchiveOptions, FlashPackError,
    OverwritePolicy, SafetyLimits, DEFAULT_CHUNK_SIZE,
};
use flashpack_zip::{create_zip, extract_zip, inspect_zip};
use tempfile::tempdir;
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

#[test]
fn zip_round_trip_nested_unicode_and_selective_extract() {
    let dir = tempdir().unwrap();
    let src_dir = dir.path().join("project_αβ");
    fs::create_dir_all(src_dir.join("nested/deep")).unwrap();
    fs::write(src_dir.join("empty.txt"), b"").unwrap();
    fs::write(src_dir.join("hello_世界.txt"), "FlashPack Unicode test 🚀".as_bytes()).unwrap();
    fs::write(src_dir.join("nested/deep/data.bin"), vec![42u8; 150_000]).unwrap();

    let zip_path = dir.path().join("out.zip");
    let create_opts = CreateArchiveOptions {
        sources: vec![src_dir.clone()],
        output_path: zip_path.clone(),
        format: ArchiveFormat::Zip,
        compression_level: 6,
        chunk_size: DEFAULT_CHUNK_SIZE,
        max_workers: 2,
    };
    let cancel = CancellationToken::new();
    let summary = create_zip(&create_opts, "op-1", None, &cancel).unwrap();
    assert_eq!(summary.files_processed, 3);
    assert!(zip_path.exists());

    let inspection = inspect_zip(&zip_path, &SafetyLimits::default()).unwrap();
    assert!(inspection.entries.iter().all(|e| e.is_safe));
    assert!(inspection
        .entries
        .iter()
        .any(|e| e.path == "project_αβ/hello_世界.txt"));

    let dest_dir = dir.path().join("extract_sel");
    let ext_opts = ExtractArchiveOptions {
        archive_path: zip_path.clone(),
        destination_dir: dest_dir.clone(),
        selected_entries: Some(vec!["project_αβ/hello_世界.txt".to_string()]),
        overwrite_policy: OverwritePolicy::Abort,
        verify_integrity: true,
        max_workers: 2,
        limits: SafetyLimits::default(),
    };
    let ext_summary = extract_zip(&ext_opts, "op-2", None, &cancel).unwrap();
    assert_eq!(ext_summary.files_processed, 1);
    assert_eq!(
        fs::read_to_string(dest_dir.join("project_αβ/hello_世界.txt")).unwrap(),
        "FlashPack Unicode test 🚀"
    );
    assert!(!dest_dir.join("project_αβ/nested/deep/data.bin").exists());
}

#[test]
fn zip_blocks_traversal_drive_prefix_symlink_and_duplicate() {
    let dir = tempdir().unwrap();

    for evil_name in ["../escape.txt", "a/../../escape.txt", "/abs.txt", "C:\\win.txt"] {
        let evil_zip = dir.path().join("evil.zip");
        {
            let f = File::create(&evil_zip).unwrap();
            let mut zw = ZipWriter::new(f);
            zw.start_file(evil_name, SimpleFileOptions::default()).unwrap();
            zw.write_all(b"pwn").unwrap();
            zw.finish().unwrap();
        }
        let insp = inspect_zip(&evil_zip, &SafetyLimits::default()).unwrap();
        assert!(!insp.warnings.is_empty());
        assert!(!insp.entries[0].is_safe);

        let dest = dir.path().join("dest");
        let opts = ExtractArchiveOptions {
            archive_path: evil_zip,
            destination_dir: dest.clone(),
            selected_entries: None,
            overwrite_policy: OverwritePolicy::Abort,
            verify_integrity: true,
            max_workers: 1,
            limits: SafetyLimits::default(),
        };
        let err = extract_zip(&opts, "op-evil", None, &CancellationToken::new()).unwrap_err();
        assert!(matches!(err, FlashPackError::InvalidPath { .. }));
        assert!(!dir.path().join("escape.txt").exists());
    }

    // Symlink entry blocked
    let symlink_zip = dir.path().join("symlink.zip");
    {
        let f = File::create(&symlink_zip).unwrap();
        let mut zw = ZipWriter::new(f);
        let opts = SimpleFileOptions::default().unix_permissions(0o120777);
        zw.start_file("link_out", opts).unwrap();
        zw.write_all(b"../../etc/passwd").unwrap();
        zw.finish().unwrap();
    }
    let err = extract_zip(
        &ExtractArchiveOptions {
            archive_path: symlink_zip,
            destination_dir: dir.path().join("dest_sym"),
            selected_entries: None,
            overwrite_policy: OverwritePolicy::Abort,
            verify_integrity: true,
            max_workers: 1,
            limits: SafetyLimits::default(),
        },
        "op-sym",
        None,
        &CancellationToken::new(),
    )
    .unwrap_err();
    assert!(matches!(err, FlashPackError::SymlinkDisallowed { .. }));

    // Case-conflicting duplicate entry blocked
    let dup_zip = dir.path().join("dup.zip");
    {
        let f = File::create(&dup_zip).unwrap();
        let mut zw = ZipWriter::new(f);
        zw.start_file("Readme.txt", SimpleFileOptions::default()).unwrap();
        zw.write_all(b"one").unwrap();
        zw.start_file("readme.txt", SimpleFileOptions::default()).unwrap();
        zw.write_all(b"two").unwrap();
        zw.finish().unwrap();
    }
    let err = extract_zip(
        &ExtractArchiveOptions {
            archive_path: dup_zip,
            destination_dir: dir.path().join("dest_dup"),
            selected_entries: None,
            overwrite_policy: OverwritePolicy::Abort,
            verify_integrity: true,
            max_workers: 1,
            limits: SafetyLimits::default(),
        },
        "op-dup",
        None,
        &CancellationToken::new(),
    )
    .unwrap_err();
    assert!(matches!(err, FlashPackError::DuplicateEntry { .. }));
}

#[test]
fn zip_cancellation_cleans_partial_output() {
    let dir = tempdir().unwrap();
    let src = dir.path().join("big.bin");
    fs::write(&src, vec![0x5Au8; 2 * 1024 * 1024]).unwrap();

    let zip_path = dir.path().join("cancel.zip");
    let cancel = CancellationToken::new();
    cancel.cancel();

    let err = create_zip(
        &CreateArchiveOptions {
            sources: vec![src],
            output_path: zip_path.clone(),
            format: ArchiveFormat::Zip,
            compression_level: 3,
            chunk_size: DEFAULT_CHUNK_SIZE,
            max_workers: 1,
        },
        "op-cancel",
        Some(Arc::new(|_| {})),
        &cancel,
    )
    .unwrap_err();
    assert!(matches!(err, FlashPackError::Cancelled));
    assert!(!zip_path.exists());
    assert!(!zip_path.with_extension("zip.fpktmp").exists());
}
