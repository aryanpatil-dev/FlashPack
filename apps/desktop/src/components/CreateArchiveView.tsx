import {
  CheckCircle,
  File as FileIcon,
  Folder,
  FolderOpen,
  FolderPlus,
  MagnifyingGlass,
  Plus,
  Trash,
  WarningCircle,
} from "@phosphor-icons/react";
import {
  basename,
  formatBytes,
  formatDurationMs,
  formatSavingsPercent,
} from "../lib/formatters";
import type {
  ArchiveFormat,
  OperationProgress,
  OperationSummary,
  StagedPathMeta,
  UiError,
} from "../types/flashpack";
import { OperationBanner } from "./OperationBanner";

interface CreateArchiveViewProps {
  sources: string[];
  sourceMeta: Record<string, StagedPathMeta>;
  format: ArchiveFormat;
  outputPath: string;
  compressionLevel: number;
  chunkSize: number;
  maxWorkers: number;
  logicalCpus: number;
  isBusy: boolean;
  progress: OperationProgress | null;
  lastSummary: OperationSummary | null;
  error: UiError | null;
  isDraggingOver: boolean;
  onAddFiles: () => void;
  onAddFolder: () => void;
  onRemoveSource: (path: string) => void;
  onClearSources: () => void;
  onFormatChange: (fmt: ArchiveFormat) => void;
  onOutputPathChange: (path: string) => void;
  onBrowseOutputPath: () => void;
  onCompressionLevelChange: (level: number) => void;
  onChunkSizeChange: (bytes: number) => void;
  onMaxWorkersChange: (workers: number) => void;
  onStartCreate: () => void;
  onCancel: () => void;
  onOpenDestinationFolder: (path: string) => void;
  onInspectCreated: (path: string) => void;
}

const CHUNK_OPTIONS = [
  { label: "64 KiB", value: 64 * 1024 },
  { label: "256 KiB", value: 256 * 1024 },
  { label: "1 MiB (Default)", value: 1024 * 1024 },
  { label: "4 MiB", value: 4 * 1024 * 1024 },
  { label: "16 MiB", value: 16 * 1024 * 1024 },
];

export function CreateArchiveView({
  sources,
  sourceMeta,
  format,
  outputPath,
  compressionLevel,
  chunkSize,
  maxWorkers,
  logicalCpus,
  isBusy,
  progress,
  lastSummary,
  error,
  isDraggingOver,
  onAddFiles,
  onAddFolder,
  onRemoveSource,
  onClearSources,
  onFormatChange,
  onOutputPathChange,
  onBrowseOutputPath,
  onCompressionLevelChange,
  onChunkSizeChange,
  onMaxWorkersChange,
  onStartCreate,
  onCancel,
  onOpenDestinationFolder,
  onInspectCreated,
}: CreateArchiveViewProps) {
  const totalBytes = sources.reduce(
    (sum, p) => sum + (sourceMeta[p]?.size_bytes ?? 0),
    0
  );
  const totalFiles = sources.reduce(
    (sum, p) => sum + (sourceMeta[p]?.file_count ?? 1),
    0
  );

  const levelMin = format === "fpk" ? 1 : 0;
  const levelMax = format === "fpk" ? 19 : 9;
  const clampedLevel = Math.min(levelMax, Math.max(levelMin, compressionLevel));

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-[20px] font-semibold tracking-[-0.02em] text-[var(--fp-text)]">
            Create Archive
          </h1>
          <p className="mt-1 text-[13px] text-[var(--fp-text-secondary)]">
            Stage files or directories, choose a container engine, and build an archive with verified integrity.
          </p>
        </div>
      </div>

      {isBusy && (
        <OperationBanner
          progress={progress}
          title={`Creating ${format.toUpperCase()} archive`}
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
          <div className="min-w-0 text-[13px]">
            <p className="font-semibold text-[var(--fp-text)]">
              Operation failed ({error.code})
            </p>
            <p className="mt-0.5 text-[var(--fp-text-secondary)]">
              {error.message}
            </p>
          </div>
        </div>
      )}

      {lastSummary && lastSummary.operation_kind === "create" && !isBusy && (
        <section className="rounded-xl border border-[color-mix(in_srgb,var(--fp-success)_40%,transparent)] bg-[var(--fp-success-soft)] p-4">
          <div className="flex flex-wrap items-center justify-between gap-4">
            <div className="flex items-start gap-3">
              <CheckCircle
                size={20}
                weight="fill"
                className="mt-0.5 shrink-0 text-[var(--fp-success)]"
              />
              <div>
                <h2 className="text-[14px] font-semibold text-[var(--fp-text)]">
                  Archive created: {basename(lastSummary.archive_path)}
                </h2>
                <p className="mt-1 text-[12px] text-[var(--fp-text-secondary)] font-mono-tabular">
                  {lastSummary.files_processed} files ·{" "}
                  {formatBytes(lastSummary.input_bytes)} →{" "}
                  {formatBytes(lastSummary.output_bytes)} (
                  {formatSavingsPercent(
                    lastSummary.input_bytes,
                    lastSummary.output_bytes
                  )}
                  ) · {lastSummary.throughput_mb_s.toFixed(1)} MiB/s ·{" "}
                  {formatDurationMs(lastSummary.elapsed_ms)}
                </p>
              </div>
            </div>
            <div className="flex flex-wrap items-center gap-2">
              <button
                type="button"
                onClick={() => onInspectCreated(lastSummary.archive_path)}
                className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-[var(--fp-border-strong)] bg-[var(--fp-surface)] px-3 text-[12px] font-medium text-[var(--fp-text)] hover:border-[var(--fp-primary)]"
              >
                <MagnifyingGlass size={14} />
                <span>Inspect</span>
              </button>
              <button
                type="button"
                onClick={() => onOpenDestinationFolder(lastSummary.archive_path)}
                className="inline-flex h-8 items-center gap-1.5 rounded-lg bg-[var(--fp-primary)] px-3 text-[12px] font-medium text-white hover:bg-[var(--fp-primary-hover)]"
              >
                <FolderOpen size={14} />
                <span>Open Folder</span>
              </button>
            </div>
          </div>
        </section>
      )}

      <div className="grid grid-cols-1 gap-5 lg:grid-cols-12">
        {/* Left: Input staging area */}
        <section className="lg:col-span-7 rounded-xl border border-[var(--fp-border)] bg-[var(--fp-surface)] flex flex-col">
          <div className="flex flex-wrap items-center justify-between gap-2 border-b border-[var(--fp-border)] px-4 py-3">
            <div className="flex items-center gap-2">
              <h2 className="text-[14px] font-semibold text-[var(--fp-text)]">
                Source Items
              </h2>
              {sources.length > 0 && (
                <span className="rounded bg-[var(--fp-inset)] px-2 py-0.5 text-[11px] text-[var(--fp-text-secondary)] font-mono-tabular">
                  {totalFiles} files · {formatBytes(totalBytes)}
                </span>
              )}
            </div>
            <div className="flex items-center gap-2">
              <button
                type="button"
                disabled={isBusy}
                onClick={onAddFiles}
                className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-[var(--fp-border-strong)] bg-[var(--fp-elevated)] px-2.5 text-[12px] font-medium text-[var(--fp-text)] transition-colors hover:border-[var(--fp-primary)] disabled:opacity-50"
              >
                <Plus size={14} />
                <span>Add Files</span>
              </button>
              <button
                type="button"
                disabled={isBusy}
                onClick={onAddFolder}
                className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-[var(--fp-border-strong)] bg-[var(--fp-elevated)] px-2.5 text-[12px] font-medium text-[var(--fp-text)] transition-colors hover:border-[var(--fp-primary)] disabled:opacity-50"
              >
                <FolderPlus size={14} />
                <span>Add Folder</span>
              </button>
              {sources.length > 0 && (
                <button
                  type="button"
                  disabled={isBusy}
                  onClick={onClearSources}
                  className="inline-flex h-8 items-center rounded-lg px-2 text-[12px] text-[var(--fp-text-secondary)] hover:bg-[var(--fp-elevated)] hover:text-[var(--fp-text)] disabled:opacity-50"
                >
                  Clear
                </button>
              )}
            </div>
          </div>

          {sources.length === 0 ? (
            <div
              className={`m-4 flex flex-1 flex-col items-center justify-center rounded-xl border border-dashed px-6 py-14 text-center transition-colors ${
                isDraggingOver
                  ? "border-[var(--fp-primary)] bg-[var(--fp-primary-soft)]"
                  : "border-[var(--fp-border-strong)] bg-[var(--fp-inset)]"
              }`}
            >
              <FolderPlus
                size={28}
                className="text-[var(--fp-text-secondary)]"
              />
              <p className="mt-3 text-[13px] font-medium text-[var(--fp-text)]">
                Drop files or folders here
              </p>
              <p className="mt-1 text-[12px] text-[var(--fp-text-secondary)] max-w-[38ch]">
                Or use Add Files / Add Folder above. Directory trees and filenames are preserved inside the archive.
              </p>
            </div>
          ) : (
            <div className="divide-y divide-[var(--fp-border)] max-h-[420px] overflow-y-auto">
              {sources.map((src) => {
                const meta = sourceMeta[src];
                return (
                  <div
                    key={src}
                    className="flex items-center justify-between gap-3 px-4 py-2.5 hover:bg-[var(--fp-elevated)]"
                  >
                    <div className="flex min-w-0 items-center gap-3">
                      {meta?.is_dir ? (
                        <Folder
                          size={16}
                          weight="fill"
                          className="shrink-0 text-[var(--fp-primary)]"
                        />
                      ) : (
                        <FileIcon
                          size={16}
                          className="shrink-0 text-[var(--fp-text-secondary)]"
                        />
                      )}
                      <div className="min-w-0">
                        <p className="truncate text-[13px] font-medium text-[var(--fp-text)]">
                          {meta?.name || basename(src)}
                        </p>
                        <p className="truncate text-[11px] text-[var(--fp-text-secondary)] font-mono-tabular">
                          {src}
                        </p>
                      </div>
                    </div>
                    <div className="flex shrink-0 items-center gap-3">
                      <span className="text-[12px] text-[var(--fp-text-secondary)] font-mono-tabular">
                        {meta
                          ? `${meta.is_dir ? `${meta.file_count} files · ` : ""}${formatBytes(meta.size_bytes)}`
                          : "—"}
                      </span>
                      <button
                        type="button"
                        disabled={isBusy}
                        onClick={() => onRemoveSource(src)}
                        aria-label={`Remove ${basename(src)}`}
                        className="inline-flex h-7 w-7 items-center justify-center rounded-md text-[var(--fp-text-secondary)] transition-colors hover:bg-[var(--fp-danger-soft)] hover:text-[var(--fp-danger)] disabled:opacity-40"
                      >
                        <Trash size={14} />
                      </button>
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </section>

        {/* Right: Format & Contextual Options */}
        <section className="lg:col-span-5 rounded-xl border border-[var(--fp-border)] bg-[var(--fp-surface)] p-4 space-y-5 h-fit">
          <div>
            <span className="block text-[12px] font-medium text-[var(--fp-text-secondary)]">
              Archive Format
            </span>
            <div
              role="radiogroup"
              aria-label="Archive format"
              className="mt-2 grid grid-cols-2 gap-2"
            >
              <button
                type="button"
                role="radio"
                aria-checked={format === "fpk"}
                disabled={isBusy}
                onClick={() => onFormatChange("fpk")}
                className={`rounded-lg border p-3 text-left transition-colors disabled:opacity-50 ${
                  format === "fpk"
                    ? "border-[var(--fp-primary)] bg-[var(--fp-primary-soft)]"
                    : "border-[var(--fp-border)] bg-[var(--fp-inset)] hover:border-[var(--fp-border-strong)]"
                }`}
              >
                <div className="flex items-center justify-between">
                  <span className="text-[13px] font-semibold text-[var(--fp-text)] font-mono-tabular">
                    .fpk
                  </span>
                  <span className="text-[10px] font-medium uppercase text-[var(--fp-primary)]">
                    Native
                  </span>
                </div>
                <p className="mt-1 text-[11px] text-[var(--fp-text-secondary)]">
                  Zstd chunks · Rayon · BLAKE3
                </p>
              </button>

              <button
                type="button"
                role="radio"
                aria-checked={format === "zip"}
                disabled={isBusy}
                onClick={() => onFormatChange("zip")}
                className={`rounded-lg border p-3 text-left transition-colors disabled:opacity-50 ${
                  format === "zip"
                    ? "border-[var(--fp-primary)] bg-[var(--fp-primary-soft)]"
                    : "border-[var(--fp-border)] bg-[var(--fp-inset)] hover:border-[var(--fp-border-strong)]"
                }`}
              >
                <div className="flex items-center justify-between">
                  <span className="text-[13px] font-semibold text-[var(--fp-text)] font-mono-tabular">
                    .zip
                  </span>
                  <span className="text-[10px] font-medium uppercase text-[var(--fp-text-secondary)]">
                    Universal
                  </span>
                </div>
                <p className="mt-1 text-[11px] text-[var(--fp-text-secondary)]">
                  Deflate / ZIP64 · CRC32
                </p>
              </button>
            </div>
          </div>

          <div>
            <label
              htmlFor="output-archive-path"
              className="block text-[12px] font-medium text-[var(--fp-text-secondary)]"
            >
              Destination Archive Path
            </label>
            <div className="mt-1.5 flex gap-2">
              <input
                id="output-archive-path"
                type="text"
                disabled={isBusy}
                value={outputPath}
                onChange={(e) => onOutputPathChange(e.target.value)}
                placeholder={`C:\\Archives\\package.${format}`}
                className="h-9 min-w-0 flex-1 rounded-lg border border-[var(--fp-border)] bg-[var(--fp-inset)] px-3 text-[12px] text-[var(--fp-text)] placeholder:text-[var(--fp-text-muted)] font-mono-tabular disabled:opacity-50"
              />
              <button
                type="button"
                disabled={isBusy}
                onClick={onBrowseOutputPath}
                className="inline-flex h-9 shrink-0 items-center rounded-lg border border-[var(--fp-border-strong)] bg-[var(--fp-elevated)] px-3 text-[12px] font-medium text-[var(--fp-text)] hover:border-[var(--fp-primary)] disabled:opacity-50"
              >
                Browse
              </button>
            </div>
          </div>

          <div>
            <div className="flex items-center justify-between">
              <label
                htmlFor="compression-level"
                className="text-[12px] font-medium text-[var(--fp-text-secondary)]"
              >
                Compression Level
              </label>
              <span className="text-[12px] font-medium text-[var(--fp-text)] font-mono-tabular">
                {clampedLevel} / {levelMax}
              </span>
            </div>
            <input
              id="compression-level"
              type="range"
              min={levelMin}
              max={levelMax}
              value={clampedLevel}
              disabled={isBusy}
              onChange={(e) => onCompressionLevelChange(Number(e.target.value))}
              className="mt-2 w-full accent-[var(--fp-primary)]"
            />
            <div className="mt-1 flex justify-between text-[11px] text-[var(--fp-text-muted)]">
              <span>{format === "zip" ? "Store (0)" : "Fastest (1)"}</span>
              <span>Balanced ({format === "fpk" ? "3" : "6"})</span>
              <span>Max ({levelMax})</span>
            </div>
          </div>

          {format === "fpk" && (
            <div className="grid grid-cols-1 gap-3 border-t border-[var(--fp-border)] pt-4 sm:grid-cols-2">
              <div>
                <label
                  htmlFor="fpk-chunk-size"
                  className="block text-[12px] font-medium text-[var(--fp-text-secondary)]"
                >
                  Chunk Size
                </label>
                <select
                  id="fpk-chunk-size"
                  value={chunkSize}
                  disabled={isBusy}
                  onChange={(e) => onChunkSizeChange(Number(e.target.value))}
                  className="mt-1.5 h-9 w-full rounded-lg border border-[var(--fp-border)] bg-[var(--fp-inset)] px-2.5 text-[12px] text-[var(--fp-text)] disabled:opacity-50"
                >
                  {CHUNK_OPTIONS.map((opt) => (
                    <option key={opt.value} value={opt.value}>
                      {opt.label}
                    </option>
                  ))}
                </select>
              </div>

              <div>
                <label
                  htmlFor="fpk-workers"
                  className="block text-[12px] font-medium text-[var(--fp-text-secondary)]"
                >
                  Worker Threads
                </label>
                <select
                  id="fpk-workers"
                  value={maxWorkers}
                  disabled={isBusy}
                  onChange={(e) => onMaxWorkersChange(Number(e.target.value))}
                  className="mt-1.5 h-9 w-full rounded-lg border border-[var(--fp-border)] bg-[var(--fp-inset)] px-2.5 text-[12px] text-[var(--fp-text)] disabled:opacity-50"
                >
                  <option value={0}>Auto ({logicalCpus} logical)</option>
                  {[1, 2, 4, 8, 12, 16]
                    .filter((n) => n <= Math.max(logicalCpus, 4))
                    .map((n) => (
                      <option key={n} value={n}>
                        {n} {n === 1 ? "worker (serial)" : "workers"}
                      </option>
                    ))}
                </select>
              </div>
            </div>
          )}

          <button
            type="button"
            disabled={isBusy || sources.length === 0 || !outputPath.trim()}
            onClick={onStartCreate}
            className="inline-flex h-10 w-full items-center justify-center rounded-lg bg-[var(--fp-primary)] px-4 text-[13px] font-semibold text-white transition-colors hover:bg-[var(--fp-primary-hover)] active:scale-[0.98] disabled:cursor-not-allowed disabled:opacity-45"
          >
            {isBusy
              ? "Compression in progress..."
              : `Create ${format.toUpperCase()} Archive`}
          </button>
        </section>
      </div>
    </div>
  );
}
