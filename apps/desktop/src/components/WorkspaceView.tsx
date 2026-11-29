import {
  Archive,
  ArrowRight,
  CheckCircle,
  FolderOpen,
  FolderPlus,
  Gauge,
  Package,
  ShieldCheck,
  Trash,
  Warning,
} from "@phosphor-icons/react";
import {
  basename,
  formatBytes,
  formatDurationMs,
  formatSavingsPercent,
} from "../lib/formatters";
import type { OperationSummary } from "../types/flashpack";

interface WorkspaceViewProps {
  recentActivity: OperationSummary[];
  isDraggingOver: boolean;
  onStartCreateWithFiles: () => void;
  onStartCreateWithFolder: () => void;
  onOpenArchiveToInspect: () => void;
  onNavigateBenchmarks: () => void;
  onInspectPath: (path: string) => void;
  onOpenInFolder: (path: string) => void;
  onClearHistory: () => void;
}

export function WorkspaceView({
  recentActivity,
  isDraggingOver,
  onStartCreateWithFiles,
  onStartCreateWithFolder,
  onOpenArchiveToInspect,
  onNavigateBenchmarks,
  onInspectPath,
  onOpenInFolder,
  onClearHistory,
}: WorkspaceViewProps) {
  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-[20px] font-semibold tracking-[-0.02em] text-[var(--fp-text)]">
            Workspace
          </h1>
          <p className="mt-1 text-[13px] text-[var(--fp-text-secondary)] max-w-[65ch]">
            Drop files, folders, or an archive anywhere in this window to package or safely inspect and extract.
          </p>
        </div>
        <button
          type="button"
          onClick={onNavigateBenchmarks}
          className="inline-flex h-9 items-center gap-2 rounded-lg border border-[var(--fp-border-strong)] bg-[var(--fp-elevated)] px-3.5 text-[13px] font-medium text-[var(--fp-text)] transition-colors hover:border-[var(--fp-primary)] active:scale-[0.98]"
        >
          <Gauge size={16} />
          <span>Run ZIP vs. FPK Benchmark</span>
        </button>
      </div>

      {/* Primary Two-Action Floor */}
      <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
        <div
          className={`flex flex-col justify-between rounded-xl border p-5 transition-colors ${
            isDraggingOver
              ? "border-[var(--fp-primary)] bg-[var(--fp-primary-soft)]"
              : "border-[var(--fp-border)] bg-[var(--fp-surface)]"
          }`}
        >
          <div>
            <div className="flex items-center justify-between gap-3">
              <div className="inline-flex h-9 w-9 items-center justify-center rounded-lg border border-[var(--fp-border-strong)] bg-[var(--fp-elevated)] text-[var(--fp-primary)]">
                <Package size={18} />
              </div>
              <span className="rounded-md border border-[var(--fp-border)] bg-[var(--fp-inset)] px-2 py-0.5 text-[11px] font-medium text-[var(--fp-text-secondary)] font-mono-tabular">
                .fpk · .zip
              </span>
            </div>
            <h2 className="mt-4 text-[15px] font-semibold text-[var(--fp-text)]">
              Create Archive
            </h2>
            <p className="mt-1 text-[13px] text-[var(--fp-text-secondary)] leading-relaxed">
              Package files and directories into chunked Zstd + BLAKE3{" "}
              <code className="font-mono-tabular text-[12px] text-[var(--fp-text)]">.fpk</code>{" "}
              or interoperable{" "}
              <code className="font-mono-tabular text-[12px] text-[var(--fp-text)]">.zip</code>.
            </p>
          </div>

          <div className="mt-5 flex flex-wrap items-center gap-2.5">
            <button
              type="button"
              onClick={onStartCreateWithFolder}
              className="inline-flex h-9 items-center gap-2 rounded-lg bg-[var(--fp-primary)] px-4 text-[13px] font-medium text-white transition-colors hover:bg-[var(--fp-primary-hover)] active:scale-[0.98]"
            >
              <FolderPlus size={16} />
              <span>Select Folder</span>
            </button>
            <button
              type="button"
              onClick={onStartCreateWithFiles}
              className="inline-flex h-9 items-center gap-2 rounded-lg border border-[var(--fp-border-strong)] bg-[var(--fp-elevated)] px-3.5 text-[13px] font-medium text-[var(--fp-text)] transition-colors hover:border-[var(--fp-primary)] active:scale-[0.98]"
            >
              <span>Select Files</span>
            </button>
          </div>
        </div>

        <div
          className={`flex flex-col justify-between rounded-xl border p-5 transition-colors ${
            isDraggingOver
              ? "border-[var(--fp-primary)] bg-[var(--fp-primary-soft)]"
              : "border-[var(--fp-border)] bg-[var(--fp-surface)]"
          }`}
        >
          <div>
            <div className="flex items-center justify-between gap-3">
              <div className="inline-flex h-9 w-9 items-center justify-center rounded-lg border border-[var(--fp-border-strong)] bg-[var(--fp-elevated)] text-[var(--fp-success)]">
                <ShieldCheck size={18} />
              </div>
              <span className="rounded-md border border-[var(--fp-border)] bg-[var(--fp-inset)] px-2 py-0.5 text-[11px] font-medium text-[var(--fp-text-secondary)]">
                Path-safe · Verified
              </span>
            </div>
            <h2 className="mt-4 text-[15px] font-semibold text-[var(--fp-text)]">
              Inspect & Extract
            </h2>
            <p className="mt-1 text-[13px] text-[var(--fp-text-secondary)] leading-relaxed">
              Preview entries, verify metadata digests, detect unsafe paths before writing, and extract full or selected files.
            </p>
          </div>

          <div className="mt-5 flex flex-wrap items-center gap-2.5">
            <button
              type="button"
              onClick={onOpenArchiveToInspect}
              className="inline-flex h-9 items-center gap-2 rounded-lg border border-[var(--fp-border-strong)] bg-[var(--fp-elevated)] px-4 text-[13px] font-medium text-[var(--fp-text)] transition-colors hover:border-[var(--fp-primary)] active:scale-[0.98]"
            >
              <Archive size={16} />
              <span>Open Archive</span>
              <ArrowRight size={14} className="text-[var(--fp-text-secondary)]" />
            </button>
          </div>
        </div>
      </div>

      {/* Recent Activity */}
      <section className="rounded-xl border border-[var(--fp-border)] bg-[var(--fp-surface)]">
        <div className="flex items-center justify-between border-b border-[var(--fp-border)] px-4 py-3">
          <div className="flex items-center gap-2">
            <h2 className="text-[14px] font-semibold text-[var(--fp-text)]">
              Recent Activity
            </h2>
            <span className="rounded-md bg-[var(--fp-inset)] px-2 py-0.5 text-[11px] text-[var(--fp-text-secondary)] font-mono-tabular">
              {recentActivity.length}
            </span>
          </div>
          {recentActivity.length > 0 && (
            <button
              type="button"
              onClick={onClearHistory}
              className="inline-flex h-7 items-center gap-1.5 rounded-md px-2 text-[12px] text-[var(--fp-text-secondary)] transition-colors hover:bg-[var(--fp-elevated)] hover:text-[var(--fp-text)]"
            >
              <Trash size={14} />
              <span>Clear</span>
            </button>
          )}
        </div>

        {recentActivity.length === 0 ? (
          <div className="px-6 py-10 text-center">
            <p className="text-[13px] font-medium text-[var(--fp-text)]">
              No operations recorded yet
            </p>
            <p className="mt-1 text-[12px] text-[var(--fp-text-secondary)]">
              Created or extracted archives appear here with real compression savings, elapsed duration, and throughput.
            </p>
          </div>
        ) : (
          <div className="divide-y divide-[var(--fp-border)]">
            {recentActivity.map((item) => {
              const targetFolder = item.destination_path ?? item.archive_path;
              return (
                <div
                  key={item.operation_id}
                  className="flex flex-wrap items-center justify-between gap-4 px-4 py-3 transition-colors hover:bg-[var(--fp-elevated)]"
                >
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2">
                      {item.warnings.length > 0 ? (
                        <Warning
                          size={15}
                          className="shrink-0 text-[var(--fp-warning)]"
                        />
                      ) : (
                        <CheckCircle
                          size={15}
                          className="shrink-0 text-[var(--fp-success)]"
                        />
                      )}
                      <span className="truncate text-[13px] font-medium text-[var(--fp-text)]">
                        {basename(item.archive_path)}
                      </span>
                      <span className="rounded bg-[var(--fp-inset)] px-1.5 py-0.5 text-[11px] uppercase text-[var(--fp-text-secondary)] font-mono-tabular">
                        {item.format}
                      </span>
                      <span className="rounded bg-[var(--fp-primary-soft)] px-1.5 py-0.5 text-[11px] capitalize text-[var(--fp-primary)]">
                        {item.operation_kind}
                      </span>
                    </div>
                    <p className="mt-0.5 truncate text-[12px] text-[var(--fp-text-secondary)] font-mono-tabular">
                      {item.files_processed} files · {formatBytes(item.input_bytes)} →{" "}
                      {formatBytes(item.output_bytes)} (
                      {item.operation_kind === "create"
                        ? formatSavingsPercent(item.input_bytes, item.output_bytes)
                        : "extracted"}
                      ) · {item.throughput_mb_s.toFixed(1)} MiB/s ·{" "}
                      {formatDurationMs(item.elapsed_ms)}
                    </p>
                  </div>

                  <div className="flex shrink-0 items-center gap-2">
                    <button
                      type="button"
                      onClick={() => onInspectPath(item.archive_path)}
                      className="inline-flex h-8 items-center rounded-md border border-[var(--fp-border)] bg-[var(--fp-inset)] px-2.5 text-[12px] font-medium text-[var(--fp-text)] transition-colors hover:border-[var(--fp-primary)]"
                    >
                      Inspect
                    </button>
                    <button
                      type="button"
                      onClick={() => onOpenInFolder(targetFolder)}
                      title="Open in File Manager"
                      className="inline-flex h-8 items-center gap-1.5 rounded-md border border-[var(--fp-border)] bg-[var(--fp-inset)] px-2.5 text-[12px] text-[var(--fp-text-secondary)] transition-colors hover:border-[var(--fp-primary)] hover:text-[var(--fp-text)]"
                    >
                      <FolderOpen size={14} />
                      <span>Reveal</span>
                    </button>
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </section>
    </div>
  );
}
