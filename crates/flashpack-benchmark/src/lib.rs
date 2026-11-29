use std::fs;
use std::path::Path;
use std::time::Instant;

use flashpack_core::{
    ArchiveFormat, CancellationToken, CreateArchiveOptions, ExtractArchiveOptions, OverwritePolicy,
    Result, SafetyLimits, DEFAULT_CHUNK_SIZE,
};
use flashpack_native::{create_fpk, extract_fpk};
use flashpack_zip::{create_zip, extract_zip};
use serde::{Deserialize, Serialize};
use tempfile::tempdir;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkloadKind {
    ManySmallFiles,
    FewLargeFiles,
    MixedWorkspace,
    IncompressibleMedia,
    SourceTree,
    DeepTree,
}

impl WorkloadKind {
    pub fn all() -> Vec<Self> {
        vec![
            Self::ManySmallFiles,
            Self::FewLargeFiles,
            Self::MixedWorkspace,
            Self::IncompressibleMedia,
            Self::SourceTree,
            Self::DeepTree,
        ]
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::ManySmallFiles => "Many Small Files",
            Self::FewLargeFiles => "Few Large Files",
            Self::MixedWorkspace => "Mixed Workspace",
            Self::IncompressibleMedia => "Already-Compressed Media",
            Self::SourceTree => "Source Code Tree",
            Self::DeepTree => "Deep Directory Tree",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchmarkEntryResult {
    pub workload: WorkloadKind,
    pub workload_label: String,
    pub engine_label: String,
    pub format: ArchiveFormat,
    pub workers: usize,
    pub compression_level: i32,
    pub chunk_size: usize,
    pub input_bytes: u64,
    pub file_count: usize,
    pub output_bytes: u64,
    pub compression_ratio: f64,
    pub create_ms: u64,
    pub create_throughput_mb_s: f64,
    pub extract_ms: u64,
    pub extract_throughput_mb_s: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostEnvironmentInfo {
    pub os: String,
    pub arch: String,
    pub logical_cpus: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchmarkReport {
    pub host: HostEnvironmentInfo,
    pub results: Vec<BenchmarkEntryResult>,
    pub total_duration_ms: u64,
}

fn deterministic_pseudo_random(seed: u64, len: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(len);
    let mut state = seed ^ 0x9E37_79B9_7F4A_7C15;
    while out.len() < len {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        out.extend_from_slice(&state.to_le_bytes());
    }
    out.truncate(len);
    out
}

fn generate_workload_fixture(root: &Path, kind: WorkloadKind) -> Result<(u64, usize)> {
    let mut total_bytes = 0u64;
    let mut files = 0usize;

    match kind {
        WorkloadKind::ManySmallFiles => {
            for i in 0..300 {
                let sub = root.join(format!("pkg_{}", i / 30));
                fs::create_dir_all(&sub)?;
                let body = format!(
                    "{{\"id\":{i},\"module\":\"flashpack_mod_{i}\",\"payload\":\"{}\"}}\n",
                    "repeat-json-token-".repeat(24)
                );
                total_bytes += body.len() as u64;
                fs::write(sub.join(format!("item_{i:03}.json")), body)?;
                files += 1;
            }
        }
        WorkloadKind::FewLargeFiles => {
            for i in 0..3 {
                let mut data = Vec::with_capacity(4 * 1024 * 1024);
                let pattern = format!("FLASHPACK_LOG_RECORD_{i}_STATUS_OK_BYTES_4096\n");
                while data.len() < 4 * 1024 * 1024 {
                    data.extend_from_slice(pattern.as_bytes());
                }
                data.truncate(4 * 1024 * 1024);
                total_bytes += data.len() as u64;
                fs::write(root.join(format!("stream_{i}.log")), data)?;
                files += 1;
            }
        }
        WorkloadKind::MixedWorkspace => {
            for i in 0..40 {
                let code = format!(
                    "pub fn handle_{i}(input: &[u8]) -> usize {{ input.iter().filter(|&&b| b != 0).count() }}\n"
                )
                .repeat(40);
                total_bytes += code.len() as u64;
                fs::write(root.join(format!("mod_{i}.rs")), code)?;
                files += 1;
            }
            let bin = deterministic_pseudo_random(42, 2 * 1024 * 1024);
            total_bytes += bin.len() as u64;
            fs::write(root.join("asset_bundle.bin"), bin)?;
            files += 1;
        }
        WorkloadKind::IncompressibleMedia => {
            for i in 0..4 {
                let media = deterministic_pseudo_random(1000 + i as u64, 1536 * 1024);
                total_bytes += media.len() as u64;
                fs::write(root.join(format!("clip_{i}.mp4")), media)?;
                files += 1;
            }
        }
        WorkloadKind::SourceTree => {
            for d in 0..6 {
                let dir = root.join(format!("crates/mod_{d}/src"));
                fs::create_dir_all(&dir)?;
                for f in 0..12 {
                    let src = format!(
                        "// Module {d} file {f}\npub struct Record{f} {{ pub id: u64, pub label: String }}\n"
                    )
                    .repeat(85);
                    total_bytes += src.len() as u64;
                    fs::write(dir.join(format!("file_{f}.rs")), src)?;
                    files += 1;
                }
            }
        }
        WorkloadKind::DeepTree => {
            let mut cur = root.to_path_buf();
            for depth in 0..18 {
                cur = cur.join(format!("level_{depth:02}"));
                fs::create_dir_all(&cur)?;
                let content = format!("depth {depth} verification payload\n").repeat(64);
                total_bytes += content.len() as u64;
                fs::write(cur.join("leaf.txt"), content)?;
                files += 1;
            }
        }
    }

    Ok((total_bytes, files))
}

fn mb_per_sec(bytes: u64, ms: u64) -> f64 {
    if ms == 0 {
        return 0.0;
    }
    (bytes as f64 / (1024.0 * 1024.0)) / (ms as f64 / 1000.0)
}

pub fn run_benchmarks(
    workloads: &[WorkloadKind],
    chunk_size: usize,
    cancel: &CancellationToken,
) -> Result<BenchmarkReport> {
    let started = Instant::now();
    let logical_cpus = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    let parallel_workers = logical_cpus.clamp(2, 16);

    let host = HostEnvironmentInfo {
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        logical_cpus,
    };

    let tmp = tempdir()?;
    let mut results = Vec::new();
    let effective_chunk = if chunk_size == 0 {
        DEFAULT_CHUNK_SIZE
    } else {
        chunk_size
    };

    for &workload in workloads {
        cancel.check()?;
        let src_dir = tmp.path().join(format!("{:?}_src", workload));
        fs::create_dir_all(&src_dir)?;
        let (input_bytes, file_count) = generate_workload_fixture(&src_dir, workload)?;

        // 1. ZIP (Deflate level 3)
        let zip_out = tmp.path().join(format!("{:?}.zip", workload));
        let zip_ext = tmp.path().join(format!("{:?}_zip_ext", workload));
        let t0 = Instant::now();
        create_zip(
            &CreateArchiveOptions {
                sources: vec![src_dir.clone()],
                output_path: zip_out.clone(),
                format: ArchiveFormat::Zip,
                compression_level: 3,
                chunk_size: effective_chunk,
                max_workers: 1,
            },
            "bench-zip-c",
            None,
            cancel,
        )?;
        let zip_create_ms = t0.elapsed().as_millis().max(1) as u64;
        let zip_size = fs::metadata(&zip_out)?.len();

        let t1 = Instant::now();
        extract_zip(
            &ExtractArchiveOptions {
                archive_path: zip_out,
                destination_dir: zip_ext,
                selected_entries: None,
                overwrite_policy: OverwritePolicy::Replace,
                verify_integrity: true,
                max_workers: 1,
                limits: SafetyLimits::default(),
            },
            "bench-zip-e",
            None,
            cancel,
        )?;
        let zip_extract_ms = t1.elapsed().as_millis().max(1) as u64;

        results.push(BenchmarkEntryResult {
            workload,
            workload_label: workload.label().to_string(),
            engine_label: "ZIP (Deflate)".to_string(),
            format: ArchiveFormat::Zip,
            workers: 1,
            compression_level: 3,
            chunk_size: effective_chunk,
            input_bytes,
            file_count,
            output_bytes: zip_size,
            compression_ratio: zip_size as f64 / input_bytes.max(1) as f64,
            create_ms: zip_create_ms,
            create_throughput_mb_s: mb_per_sec(input_bytes, zip_create_ms),
            extract_ms: zip_extract_ms,
            extract_throughput_mb_s: mb_per_sec(input_bytes, zip_extract_ms),
        });

        // 2. FPK Serial (1 worker, Zstd level 3)
        // 3. FPK Parallel (N workers, Zstd level 3)
        for (workers, label) in [
            (1usize, "FPK Serial (1T)".to_string()),
            (parallel_workers, format!("FPK Parallel ({parallel_workers}T)")),
        ] {
            cancel.check()?;
            let fpk_out = tmp.path().join(format!("{:?}_{workers}.fpk", workload));
            let fpk_ext = tmp.path().join(format!("{:?}_{workers}_ext", workload));

            let tc = Instant::now();
            create_fpk(
                &CreateArchiveOptions {
                    sources: vec![src_dir.clone()],
                    output_path: fpk_out.clone(),
                    format: ArchiveFormat::Fpk,
                    compression_level: 3,
                    chunk_size: effective_chunk,
                    max_workers: workers,
                },
                "bench-fpk-c",
                None,
                cancel,
            )?;
            let fpk_create_ms = tc.elapsed().as_millis().max(1) as u64;
            let fpk_size = fs::metadata(&fpk_out)?.len();

            let te = Instant::now();
            extract_fpk(
                &ExtractArchiveOptions {
                    archive_path: fpk_out,
                    destination_dir: fpk_ext,
                    selected_entries: None,
                    overwrite_policy: OverwritePolicy::Replace,
                    verify_integrity: true,
                    max_workers: workers,
                    limits: SafetyLimits::default(),
                },
                "bench-fpk-e",
                None,
                cancel,
            )?;
            let fpk_extract_ms = te.elapsed().as_millis().max(1) as u64;

            results.push(BenchmarkEntryResult {
                workload,
                workload_label: workload.label().to_string(),
                engine_label: label,
                format: ArchiveFormat::Fpk,
                workers,
                compression_level: 3,
                chunk_size: effective_chunk,
                input_bytes,
                file_count,
                output_bytes: fpk_size,
                compression_ratio: fpk_size as f64 / input_bytes.max(1) as f64,
                create_ms: fpk_create_ms,
                create_throughput_mb_s: mb_per_sec(input_bytes, fpk_create_ms),
                extract_ms: fpk_extract_ms,
                extract_throughput_mb_s: mb_per_sec(input_bytes, fpk_extract_ms),
            });
        }
    }

    Ok(BenchmarkReport {
        host,
        results,
        total_duration_ms: started.elapsed().as_millis() as u64,
    })
}
