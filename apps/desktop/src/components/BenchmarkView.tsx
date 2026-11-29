import {
  CheckSquare,
  DownloadSimple,
  Gauge,
  Play,
  Square,
  WarningCircle,
} from "@phosphor-icons/react";
import { formatBytes, formatDurationMs } from "../lib/formatters";
import type {
  BenchmarkReport,
  OperationProgress,
  UiError,
  WorkloadKind,
} from "../types/flashpack";
import { OperationBanner } from "./OperationBanner";

interface BenchmarkViewProps {
  selectedWorkloads: WorkloadKind[];
  chunkSize: number;
  isBusy: boolean;
  progress: OperationProgress | null;
  report: BenchmarkReport | null;
  error: UiError | null;
  onToggleWorkload: (w: WorkloadKind) => void;
  onChunkSizeChange: (bytes: number) => void;
  onRunBenchmark: () => void;
  onCancel: () => void;
}

const WORKLOAD_CATALOG: { id: WorkloadKind; label: string; detail: string }[] = [
  {
    id: "many_small_files",
    label: "Many Small Files",
    detail: "300 JSON files across 10 folders",
  },
  {
    id: "few_large_files",
    label: "Few Large Files",
    detail: "3 x 4 MiB structured log streams",
  },
  {
    id: "mixed_workspace",
    label: "Mixed Workspace",
    detail: "Source files + 2 MiB binary asset",
  },
  {
    id: "incompressible_media",
    label: "Already-Compressed Media",
    detail: "4 x 1.5 MiB incompressible payloads",
  },
  {
    id: "source_tree",
    label: "Source Code Tree",
    detail: "72 Rust modules across nested crates",
  },
  {
    id: "deep_tree",
    label: "Deep Directory Tree",
    detail: "18-level nested path hierarchy",
  },
];

export function BenchmarkView({
  selectedWorkloads,
  chunkSize,
  isBusy,
  progress,
  report,
  error,
  onToggleWorkload,
  onChunkSizeChange,
  onRunBenchmark,
  onCancel,
}: BenchmarkViewProps) {
  const maxThroughput = report
    ? Math.max(
        1,
        ...report.results.map((r) =>
          Math.max(r.create_throughput_mb_s, r.extract_throughput_mb_s)
        )
      )
    : 1;

  const handleExportJson = () => {
    if (!report) return;
    const blob = new Blob([JSON.stringify(report, null, 2)], {
      type: "application/json",
    });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `flashpack-benchmark-${Date.now()}.json`;
    a.click();
    URL.revokeObjectURL(url);
  };

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-[20px] font-semibold tracking-[-0.02em] text-[var(--fp-text)]">
            Benchmark Suite
          </h1>
          <p className="mt-1 text-[13px] text-[var(--fp-text-secondary)]">
            Measure real local ZIP vs. FPK serial and FPK parallel throughput on identical deterministic fixtures.
          </p>
        </div>

        <div className="flex items-center gap-2.5">
          {report && (
            <button
              type="button"
              onClick={handleExportJson}
              className="inline-flex h-9 items-center gap-1.5 rounded-lg border border-[var(--fp-border-strong)] bg-[var(--fp-elevated)] px-3 text-[12px] font-medium text-[var(--fp-text)] hover:border-[var(--fp-primary)]"
            >
              <DownloadSimple size={15} />
              <span>Export JSON</span>
            </button>
          )}
          <button
            type="button"
            disabled={isBusy || selectedWorkloads.length === 0}
            onClick={onRunBenchmark}
            className="inline-flex h-9 items-center gap-2 rounded-lg bg-[var(--fp-primary)] px-4 text-[13px] font-semibold text-white transition-colors hover:bg-[var(--fp-primary-hover)] active:scale-[0.98] disabled:opacity-45"
          >
            <Play size={15} weight="fill" />
            <span>Run Local Benchmark</span>
          </button>
        </div>
      </div>

      {isBusy && (
        <OperationBanner
          progress={progress}
          title="Running local ZIP vs. FPK benchmark suite"
          onCancel={onCancel}
        />
      )}

      {error && (
        <div
          role="alert"
          className="flex items-start gap-3 rounded-xl border border-[color-mix(in_srgb,var(--fp-danger)_40%,transparent)] bg-[var(--fp-danger-soft)] p-4"
        >
          <WarningCircle
            size={18}
            className="mt-0.5 shrink-0 text-[var(--fp-danger)]"
          />
          <div className="text-[13px]">
            <p className="font-semibold text-[var(--fp-text)]">{error.code}</p>
            <p className="mt-0.5 text-[var(--fp-text-secondary)]">
              {error.message}
            </p>
          </div>
        </div>
      )}

      {/* Workload & Parameter Controls */}
      <section className="rounded-xl border border-[var(--fp-border)] bg-[var(--fp-surface)] p-4 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <h2 className="text-[14px] font-semibold text-[var(--fp-text)]">
            Workloads ({selectedWorkloads.length} selected)
          </h2>
          <div className="flex items-center gap-2">
            <label
              htmlFor="bench-chunk-size"
              className="text-[12px] text-[var(--fp-text-secondary)]"
            >
              FPK Chunk Size
            </label>
            <select
              id="bench-chunk-size"
              value={chunkSize}
              disabled={isBusy}
              onChange={(e) => onChunkSizeChange(Number(e.target.value))}
              className="h-8 rounded-lg border border-[var(--fp-border)] bg-[var(--fp-inset)] px-2.5 text-[12px] text-[var(--fp-text)] disabled:opacity-50"
            >
              <option value={256 * 1024}>256 KiB</option>
              <option value={1024 * 1024}>1 MiB</option>
              <option value={4 * 1024 * 1024}>4 MiB</option>
            </select>
          </div>
        </div>

        <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2 lg:grid-cols-3">
          {WORKLOAD_CATALOG.map((w) => {
            const active = selectedWorkloads.includes(w.id);
            return (
              <button
                key={w.id}
                type="button"
                disabled={isBusy}
                onClick={() => onToggleWorkload(w.id)}
                className={`flex items-start gap-2.5 rounded-lg border p-3 text-left transition-colors disabled:opacity-50 ${
                  active
                    ? "border-[var(--fp-primary)] bg-[var(--fp-primary-soft)]"
                    : "border-[var(--fp-border)] bg-[var(--fp-inset)] hover:border-[var(--fp-border-strong)]"
                }`}
              >
                {active ? (
                  <CheckSquare
                    size={16}
                    weight="fill"
                    className="mt-0.5 shrink-0 text-[var(--fp-primary)]"
                  />
                ) : (
                  <Square
                    size={16}
                    className="mt-0.5 shrink-0 text-[var(--fp-text-secondary)]"
                  />
                )}
                <div className="min-w-0">
                  <span className="block text-[12px] font-semibold text-[var(--fp-text)]">
                    {w.label}
                  </span>
                  <span className="mt-0.5 block text-[11px] text-[var(--fp-text-secondary)]">
                    {w.detail}
                  </span>
                </div>
              </button>
            );
          })}
        </div>
      </section>

      {!report && !isBusy && (
        <div className="rounded-xl border border-[var(--fp-border)] bg-[var(--fp-surface)] px-6 py-14 text-center">
          <Gauge size={30} className="mx-auto text-[var(--fp-text-secondary)]" />
          <p className="mt-3 text-[14px] font-medium text-[var(--fp-text)]">
            No local benchmark measurements yet
          </p>
          <p className="mt-1 text-[12px] text-[var(--fp-text-secondary)] max-w-[48ch] mx-auto">
            FlashPack never displays fabricated speedups. Run the suite above to measure real compression ratios and MiB/s throughput on your hardware.
          </p>
        </div>
      )}

      {report && (
        <div className="space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-[var(--fp-border)] bg-[var(--fp-surface)] px-4 py-3 text-[12px] font-mono-tabular text-[var(--fp-text-secondary)]">
            <span>
              Host: {report.host.os} / {report.host.arch} ·{" "}
              {report.host.logical_cpus} logical CPUs
            </span>
            <span>
              Total suite time: {formatDurationMs(report.total_duration_ms)}
            </span>
          </div>

          <section className="rounded-xl border border-[var(--fp-border)] bg-[var(--fp-surface)] overflow-hidden">
            <div className="overflow-x-auto">
              <table className="w-full border-collapse text-left text-[12px]">
                <thead className="border-b border-[var(--fp-border)] bg-[var(--fp-elevated)] text-[11px] font-medium text-[var(--fp-text-secondary)]">
                  <tr>
                    <th className="px-4 py-2.5">Workload</th>
                    <th className="px-4 py-2.5">Engine</th>
                    <th className="px-4 py-2.5 text-right">Input</th>
                    <th className="px-4 py-2.5 text-right">Output</th>
                    <th className="px-4 py-2.5 text-right">Ratio</th>
                    <th className="px-4 py-2.5 min-w-[170px]">Pack (MiB/s)</th>
                    <th className="px-4 py-2.5 min-w-[170px]">Unpack (MiB/s)</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-[var(--fp-border)]">
                  {report.results.map((r, idx) => {
                    const packPct = Math.max(
                      4,
                      Math.round((r.create_throughput_mb_s / maxThroughput) * 100)
                    );
                    const unpackPct = Math.max(
                      4,
                      Math.round((r.extract_throughput_mb_s / maxThroughput) * 100)
                    );
                    return (
                      <tr
                        key={`${r.workload}-${r.engine_label}-${idx}`}
                        className="hover:bg-[var(--fp-elevated)]"
                      >
                        <td className="px-4 py-2.5 font-medium text-[var(--fp-text)]">
                          {r.workload_label}
                        </td>
                        <td className="px-4 py-2.5 font-mono-tabular text-[var(--fp-text-secondary)]">
                          {r.engine_label}
                        </td>
                        <td className="px-4 py-2.5 text-right font-mono-tabular text-[var(--fp-text-secondary)]">
                          {formatBytes(r.input_bytes)}
                        </td>
                        <td className="px-4 py-2.5 text-right font-mono-tabular text-[var(--fp-text-secondary)]">
                          {formatBytes(r.output_bytes)}
                        </td>
                        <td className="px-4 py-2.5 text-right font-mono-tabular text-[var(--fp-text)]">
                          {(r.compression_ratio * 100).toFixed(1)}%
                        </td>
                        <td className="px-4 py-2.5">
                          <div className="flex items-center gap-2 font-mono-tabular">
                            <div className="h-2 flex-1 rounded-full bg-[var(--fp-inset)] overflow-hidden">
                              <div
                                className="h-full rounded-full bg-[var(--fp-primary)]"
                                style={{ width: `${packPct}%` }}
                              />
                            </div>
                            <span className="w-16 text-right text-[var(--fp-text)]">
                              {r.create_throughput_mb_s.toFixed(1)}
                            </span>
                          </div>
                        </td>
                        <td className="px-4 py-2.5">
                          <div className="flex items-center gap-2 font-mono-tabular">
                            <div className="h-2 flex-1 rounded-full bg-[var(--fp-inset)] overflow-hidden">
                              <div
                                className="h-full rounded-full bg-[var(--fp-success)]"
                                style={{ width: `${unpackPct}%` }}
                              />
                            </div>
                            <span className="w-16 text-right text-[var(--fp-text)]">
                              {r.extract_throughput_mb_s.toFixed(1)}
                            </span>
                          </div>
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          </section>
        </div>
      )}
    </div>
  );
}
