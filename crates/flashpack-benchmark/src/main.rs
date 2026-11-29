use clap::Parser;
use flashpack_benchmark::{run_benchmarks, WorkloadKind};
use flashpack_core::{CancellationToken, DEFAULT_CHUNK_SIZE};

#[derive(Debug, Parser)]
#[command(name = "flashpack-benchmark", about = "FlashPack reproducible benchmark suite")]
struct Cli {
    #[arg(long, default_value = "all")]
    workloads: String,
    #[arg(long)]
    json: bool,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    let selected = if cli.workloads == "all" {
        WorkloadKind::all()
    } else {
        match cli.workloads.as_str() {
            "many_small_files" => vec![WorkloadKind::ManySmallFiles],
            "few_large_files" => vec![WorkloadKind::FewLargeFiles],
            "mixed_workspace" => vec![WorkloadKind::MixedWorkspace],
            "incompressible_media" => vec![WorkloadKind::IncompressibleMedia],
            "source_tree" => vec![WorkloadKind::SourceTree],
            "deep_tree" => vec![WorkloadKind::DeepTree],
            _ => WorkloadKind::all(),
        }
    };

    let report = run_benchmarks(&selected, DEFAULT_CHUNK_SIZE, &CancellationToken::new())?;
    if cli.json {
        println!("{}", serde_json::to_string_pretty(&report)?);
        return Ok(());
    }

    println!(
        "FlashPack Benchmark ({} / {}, {} logical CPUs) — finished in {} ms",
        report.host.os, report.host.arch, report.host.logical_cpus, report.total_duration_ms
    );
    println!(
        "{:<25} {:<18} {:>10} {:>10} {:>8} {:>10} {:>10}",
        "Workload", "Engine", "Input KiB", "Out KiB", "Ratio", "Pack MB/s", "Unpack MB/s"
    );
    for r in &report.results {
        println!(
            "{:<25} {:<18} {:>10} {:>10} {:>7.1}% {:>10.1} {:>10.1}",
            r.workload_label,
            r.engine_label,
            r.input_bytes / 1024,
            r.output_bytes / 1024,
            r.compression_ratio * 100.0,
            r.create_throughput_mb_s,
            r.extract_throughput_mb_s
        );
    }
    Ok(())
}
