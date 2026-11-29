import { XCircle } from "@phosphor-icons/react";
import {
  formatBytes,
  formatDurationMs,
  formatPhaseLabel,
} from "../lib/formatters";
import type { OperationProgress } from "../types/flashpack";

interface OperationBannerProps {
  progress: OperationProgress | null;
  title: string;
  onCancel: () => void;
}

export function OperationBanner({
  progress,
  title,
  onCancel,
}: OperationBannerProps) {
  const bytesTotal = progress?.bytes_total ?? 0;
  const bytesProcessed = progress?.bytes_processed ?? 0;
  const pct =
    bytesTotal > 0
      ? Math.min(100, Math.round((bytesProcessed / bytesTotal) * 100))
      : null;

  return (
    <section
      aria-live="polite"
      className="rounded-xl border border-[var(--fp-border-strong)] bg-[var(--fp-surface)] p-4"
    >
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="min-w-0">
          <div className="flex items-center gap-2.5">
            <span
              className="inline-block h-2 w-2 rounded-full bg-[var(--fp-primary)] animate-pulse"
              aria-hidden="true"
            />
            <h2 className="text-[14px] font-semibold text-[var(--fp-text)]">
              {title}
            </h2>
            {progress && (
              <span className="rounded-md bg-[var(--fp-primary-soft)] px-2 py-0.5 text-[11px] font-medium text-[var(--fp-primary)]">
                {formatPhaseLabel(progress.phase)}
              </span>
            )}
          </div>
          <p className="mt-1 truncate text-[12px] text-[var(--fp-text-secondary)]">
            {progress?.current_path
              ? progress.current_path
              : "Initializing Rust worker pipeline..."}
          </p>
        </div>

        <button
          type="button"
          onClick={onCancel}
          className="inline-flex h-8 shrink-0 items-center gap-1.5 rounded-lg border border-[color-mix(in_srgb,var(--fp-danger)_40%,transparent)] bg-[var(--fp-danger-soft)] px-3 text-[12px] font-medium text-[var(--fp-danger)] transition-colors hover:bg-[color-mix(in_srgb,var(--fp-danger)_20%,transparent)] active:scale-[0.98]"
        >
          <XCircle size={15} weight="bold" />
          <span>Cancel</span>
        </button>
      </div>

      <div className="mt-3.5 h-2 w-full overflow-hidden rounded-full bg-[var(--fp-inset)]">
        {pct !== null ? (
          <div
            className="h-full rounded-full bg-[var(--fp-primary)] transition-[width] duration-150 ease-out"
            style={{ width: `${pct}%` }}
          />
        ) : (
          <div className="h-full w-1/3 rounded-full bg-[var(--fp-primary)] animate-pulse" />
        )}
      </div>

      <div className="mt-2.5 flex flex-wrap items-center justify-between gap-3 text-[12px] text-[var(--fp-text-secondary)] font-mono-tabular">
        <div className="flex flex-wrap items-center gap-4">
          <span>
            {pct !== null ? `${pct}%` : "Preparing"}
          </span>
          {progress && progress.files_total > 0 && (
            <span>
              {progress.files_completed} / {progress.files_total} files
            </span>
          )}
          {bytesTotal > 0 && (
            <span>
              {formatBytes(bytesProcessed)} / {formatBytes(bytesTotal)}
            </span>
          )}
        </div>
        {progress && (
          <div className="flex items-center gap-4">
            <span>{progress.throughput_mb_s.toFixed(1)} MiB/s</span>
            <span>{formatDurationMs(progress.elapsed_ms)}</span>
          </div>
        )}
      </div>
    </section>
  );
}
