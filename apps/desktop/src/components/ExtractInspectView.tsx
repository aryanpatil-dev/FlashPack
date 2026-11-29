import { useMemo, useState } from "react";
import {
  Archive,
  CheckCircle,
  CheckSquare,
  Copy,
  File as FileIcon,
  Folder,
  FolderOpen,
  MagnifyingGlass,
  ShieldCheck,
  ShieldWarning,
  Square,
  Warning,
  WarningCircle,
} from "@phosphor-icons/react";
import {
  basename,
  formatBytes,
  formatDurationMs,
} from "../lib/formatters";
import type {
  ArchiveInspection,
  OperationProgress,
  OperationSummary,
  OverwritePolicy,
  UiError,
} from "../types/flashpack";
import { OperationBanner } from "./OperationBanner";

interface ExtractInspectViewProps {
  archivePath: string;
  inspection: ArchiveInspection | null;
  isInspecting: boolean;
  inspectError: UiError | null;
  selectedEntries: Set<string>;
  destinationDir: string;
  overwritePolicy: OverwritePolicy;
  verifyIntegrity: boolean;
  maxWorkers: number;
  logicalCpus: number;
  isBusy: boolean;
  progress: OperationProgress | null;
  lastSummary: OperationSummary | null;
  extractError: UiError | null;
  isDraggingOver: boolean;
  onPickArchive: () => void;
  onToggleEntry: (path: string) => void;
  onSelectAllSafe: () => void;
  onClearSelection: () => void;
  onDestinationDirChange: (path: string) => void;
  onBrowseDestinationDir: () => void;
  onOverwritePolicyChange: (policy: OverwritePolicy) => void;
  onVerifyIntegrityChange: (verify: boolean) => void;
  onMaxWorkersChange: (workers: number) => void;
  onStartExtract: (extractAll: boolean) => void;
  onCancel: () => void;
  onOpenDestinationFolder: (path: string) => void;
}

const OVERWRITE_OPTIONS: {
  value: OverwritePolicy;
  label: string;
  desc: string;
}[] = [
  { value: "abort", label: "Abort", desc: "Stop safely on conflict" },
  { value: "skip", label: "Skip", desc: "Keep existing files" },
  { value: "rename", label: "Rename", desc: "Append (1), (2)..." },
  { value: "replace", label: "Replace", desc: "Overwrite destination" },
];

export function ExtractInspectView({
  archivePath,
  inspection,
  isInspecting,
  inspectError,
  selectedEntries,
  destinationDir,
  overwritePolicy,
  verifyIntegrity,
  maxWorkers,
  logicalCpus,
  isBusy,
  progress,
  lastSummary,
  extractError,
  isDraggingOver,
  onPickArchive,
  onToggleEntry,
  onSelectAllSafe,
  onClearSelection,
  onDestinationDirChange,
  onBrowseDestinationDir,
  onOverwritePolicyChange,
  onVerifyIntegrityChange,
  onMaxWorkersChange,
  onStartExtract,
  onCancel,
  onOpenDestinationFolder,
}: ExtractInspectViewProps) {
  const [searchQuery, setSearchQuery] = useState("");
  const [copiedHash, setCopiedHash] = useState<string | null>(null);

  const filteredEntries = useMemo(() => {
    if (!inspection) return [];
    const q = searchQuery.trim().toLowerCase();
    if (!q) return inspection.entries;
    return inspection.entries.filter((e) => e.path.toLowerCase().includes(q));
  }, [inspection, searchQuery]);

  const unsafeCount = useMemo(
    () => inspection?.entries.filter((e) => !e.is_safe).length ?? 0,
    [inspection]
  );

  const selectedUnsafe = useMemo(() => {
    if (!inspection) return false;
    return inspection.entries.some(
      (e) => selectedEntries.has(e.path) && !e.is_safe
    );
  }, [inspection, selectedEntries]);

  const handleCopyHash = (hash: string) => {
    void navigator.clipboard?.writeText(hash);
    setCopiedHash(hash);
    setTimeout(() => setCopiedHash(null), 1500);
  };

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-[20px] font-semibold tracking-[-0.02em] text-[var(--fp-text)]">
            Inspect & Extract
          </h1>
          <p className="mt-1 text-[13px] text-[var(--fp-text-secondary)]">
            Validate archive headers, review entry safety and checksums, and extract all or selected files.
          </p>
        </div>

        <button
          type="button"
          disabled={isBusy}
          onClick={onPickArchive}
          className="inline-flex h-9 items-center gap-2 rounded-lg border border-[var(--fp-border-strong)] bg-[var(--fp-elevated)] px-3.5 text-[13px] font-medium text-[var(--fp-text)] transition-colors hover:border-[var(--fp-primary)] disabled:opacity-50"
        >
          <Archive size={16} />
          <span>{archivePath ? "Open Another Archive" : "Open Archive"}</span>
        </button>
      </div>

      {isBusy && (
        <OperationBanner
          progress={progress}
          title={`Extracting ${basename(archivePath)}`}
          onCancel={onCancel}
        />
      )}

      {(inspectError || extractError) && (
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
              {(extractError ?? inspectError)?.code}
            </p>
            <p className="mt-0.5 text-[var(--fp-text-secondary)]">
              {(extractError ?? inspectError)?.message}
            </p>
          </div>
        </div>
      )}

      {lastSummary && lastSummary.operation_kind === "extract" && !isBusy && (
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
                  Extraction complete
                </h2>
                <p className="mt-1 text-[12px] text-[var(--fp-text-secondary)] font-mono-tabular">
                  {lastSummary.files_processed} extracted ·{" "}
                  {lastSummary.files_skipped} skipped ·{" "}
                  {lastSummary.files_failed} failed ·{" "}
                  {formatBytes(lastSummary.output_bytes)} ·{" "}
                  {lastSummary.throughput_mb_s.toFixed(1)} MiB/s ·{" "}
                  {formatDurationMs(lastSummary.elapsed_ms)}
                  {lastSummary.integrity_verified ? " · Digests verified" : ""}
                </p>
              </div>
            </div>
            {lastSummary.destination_path && (
              <button
                type="button"
                onClick={() =>
                  onOpenDestinationFolder(lastSummary.destination_path!)
                }
                className="inline-flex h-8 items-center gap-1.5 rounded-lg bg-[var(--fp-primary)] px-3 text-[12px] font-medium text-white hover:bg-[var(--fp-primary-hover)]"
              >
                <FolderOpen size={14} />
                <span>Open Destination</span>
              </button>
            )}
          </div>
        </section>
      )}

      {!archivePath && !isInspecting && (
        <div
          className={`flex flex-col items-center justify-center rounded-xl border border-dashed px-6 py-16 text-center transition-colors ${
            isDraggingOver
              ? "border-[var(--fp-primary)] bg-[var(--fp-primary-soft)]"
              : "border-[var(--fp-border-strong)] bg-[var(--fp-surface)]"
          }`}
        >
          <Archive size={32} className="text-[var(--fp-text-secondary)]" />
          <p className="mt-3 text-[14px] font-medium text-[var(--fp-text)]">
            Drop a .fpk or .zip archive to inspect
          </p>
          <p className="mt-1 text-[12px] text-[var(--fp-text-secondary)] max-w-[44ch]">
            Inspect metadata, file sizes, chunk layout, and path safety checks before writing anything to disk.
          </p>
          <button
            type="button"
            onClick={onPickArchive}
            className="mt-4 inline-flex h-9 items-center gap-2 rounded-lg bg-[var(--fp-primary)] px-4 text-[13px] font-medium text-white hover:bg-[var(--fp-primary-hover)]"
          >
            <Archive size={16} />
            <span>Select Archive</span>
          </button>
        </div>
      )}

      {isInspecting && (
        <div className="rounded-xl border border-[var(--fp-border)] bg-[var(--fp-surface)] p-6 space-y-3">
          <div className="h-4 w-48 rounded bg-[var(--fp-elevated)] animate-pulse" />
          <div className="h-3 w-full rounded bg-[var(--fp-inset)] animate-pulse" />
          <div className="h-3 w-4/5 rounded bg-[var(--fp-inset)] animate-pulse" />
          <div className="h-3 w-3/5 rounded bg-[var(--fp-inset)] animate-pulse" />
        </div>
      )}

      {inspection && !isInspecting && (
        <>
          {/* Metadata Summary Strip */}
          <div className="grid grid-cols-2 gap-3 sm:grid-cols-4 lg:grid-cols-6">
            <div className="rounded-xl border border-[var(--fp-border)] bg-[var(--fp-surface)] p-3">
              <span className="block text-[11px] text-[var(--fp-text-secondary)]">
                Format
              </span>
              <span className="mt-1 block text-[13px] font-semibold text-[var(--fp-text)] font-mono-tabular">
                {inspection.format_version}
              </span>
            </div>
            <div className="rounded-xl border border-[var(--fp-border)] bg-[var(--fp-surface)] p-3">
              <span className="block text-[11px] text-[var(--fp-text-secondary)]">
                Archive Size
              </span>
              <span className="mt-1 block text-[13px] font-semibold text-[var(--fp-text)] font-mono-tabular">
                {formatBytes(inspection.file_size)}
              </span>
            </div>
            <div className="rounded-xl border border-[var(--fp-border)] bg-[var(--fp-surface)] p-3">
              <span className="block text-[11px] text-[var(--fp-text-secondary)]">
                Unpacked Size
              </span>
              <span className="mt-1 block text-[13px] font-semibold text-[var(--fp-text)] font-mono-tabular">
                {formatBytes(inspection.total_uncompressed_size)}
              </span>
            </div>
            <div className="rounded-xl border border-[var(--fp-border)] bg-[var(--fp-surface)] p-3">
              <span className="block text-[11px] text-[var(--fp-text-secondary)]">
                Entries
              </span>
              <span className="mt-1 block text-[13px] font-semibold text-[var(--fp-text)] font-mono-tabular">
                {inspection.entry_count}
              </span>
            </div>
            <div className="rounded-xl border border-[var(--fp-border)] bg-[var(--fp-surface)] p-3">
              <span className="block text-[11px] text-[var(--fp-text-secondary)]">
                {inspection.format === "fpk" ? "Chunks" : "Integrity"}
              </span>
              <span className="mt-1 block text-[13px] font-semibold text-[var(--fp-text)] font-mono-tabular">
                {inspection.format === "fpk"
                  ? `${inspection.chunk_count} (${formatBytes(inspection.chunk_size ?? 0)})`
                  : "CRC32"}
              </span>
            </div>
            <div className="rounded-xl border border-[var(--fp-border)] bg-[var(--fp-surface)] p-3">
              <span className="block text-[11px] text-[var(--fp-text-secondary)]">
                Safety Scan
              </span>
              <span
                className={`mt-1 inline-flex items-center gap-1 text-[13px] font-semibold ${
                  unsafeCount > 0
                    ? "text-[var(--fp-danger)]"
                    : "text-[var(--fp-success)]"
                }`}
              >
                {unsafeCount > 0 ? (
                  <>
                    <ShieldWarning size={15} weight="fill" />
                    <span>{unsafeCount} Blocked</span>
                  </>
                ) : (
                  <>
                    <ShieldCheck size={15} weight="fill" />
                    <span>Clean</span>
                  </>
                )}
              </span>
            </div>
          </div>

          {unsafeCount > 0 && (
            <div
              role="alert"
              className="flex items-start gap-3 rounded-xl border border-[color-mix(in_srgb,var(--fp-warning)_45%,transparent)] bg-[var(--fp-warning-soft)] p-3.5 text-[13px]"
            >
              <Warning
                size={18}
                weight="fill"
                className="mt-0.5 shrink-0 text-[var(--fp-warning)]"
              />
              <div>
                <p className="font-semibold text-[var(--fp-text)]">
                  Unsafe entries detected ({unsafeCount})
                </p>
                <p className="mt-0.5 text-[12px] text-[var(--fp-text-secondary)]">
                  Entries with path traversal, symlinks, duplicate case conflicts, or extreme compression ratios are flagged and will be rejected during extraction.
                </p>
              </div>
            </div>
          )}

          <div className="grid grid-cols-1 gap-5 lg:grid-cols-12">
            {/* Entry Table */}
            <section className="lg:col-span-8 rounded-xl border border-[var(--fp-border)] bg-[var(--fp-surface)] flex flex-col">
              <div className="flex flex-wrap items-center justify-between gap-2 border-b border-[var(--fp-border)] px-4 py-3">
                <div className="relative flex-1 min-w-[180px] max-w-xs">
                  <MagnifyingGlass
                    size={14}
                    className="pointer-events-none absolute left-2.5 top-1/2 -translate-y-1/2 text-[var(--fp-text-muted)]"
                  />
                  <input
                    type="search"
                    aria-label="Filter archive entries"
                    placeholder="Filter entries..."
                    value={searchQuery}
                    onChange={(e) => setSearchQuery(e.target.value)}
                    className="h-8 w-full rounded-lg border border-[var(--fp-border)] bg-[var(--fp-inset)] pl-8 pr-3 text-[12px] text-[var(--fp-text)] placeholder:text-[var(--fp-text-muted)]"
                  />
                </div>
                <div className="flex items-center gap-2 text-[12px]">
                  <span className="text-[var(--fp-text-secondary)] font-mono-tabular">
                    {selectedEntries.size} selected
                  </span>
                  <button
                    type="button"
                    disabled={isBusy}
                    onClick={onSelectAllSafe}
                    className="rounded-md border border-[var(--fp-border)] bg-[var(--fp-elevated)] px-2.5 py-1 text-[12px] font-medium text-[var(--fp-text)] hover:border-[var(--fp-primary)] disabled:opacity-50"
                  >
                    Select Safe
                  </button>
                  <button
                    type="button"
                    disabled={isBusy || selectedEntries.size === 0}
                    onClick={onClearSelection}
                    className="rounded-md px-2 py-1 text-[12px] text-[var(--fp-text-secondary)] hover:bg-[var(--fp-elevated)] disabled:opacity-40"
                  >
                    None
                  </button>
                </div>
              </div>

              <div className="max-h-[460px] overflow-auto">
                <table className="w-full border-collapse text-left text-[12px]">
                  <thead className="sticky top-0 z-10 border-b border-[var(--fp-border)] bg-[var(--fp-surface)] text-[11px] font-medium text-[var(--fp-text-secondary)]">
                    <tr>
                      <th className="w-9 px-3 py-2.5"></th>
                      <th className="px-3 py-2.5">Entry Path</th>
                      <th className="px-3 py-2.5 text-right">Size</th>
                      <th className="px-3 py-2.5 text-right">Packed</th>
                      <th className="px-3 py-2.5 text-right">Digest</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-[var(--fp-border)]">
                    {filteredEntries.map((entry) => {
                      const checked = selectedEntries.has(entry.path);
                      const digestText = entry.blake3_hex
                        ? entry.blake3_hex.slice(0, 12)
                        : entry.crc32 !== null
                        ? entry.crc32.toString(16).padStart(8, "0")
                        : "—";
                      return (
                        <tr
                          key={entry.path}
                          className={`transition-colors hover:bg-[var(--fp-elevated)] ${
                            !entry.is_safe ? "bg-[var(--fp-danger-soft)]" : ""
                          }`}
                        >
                          <td className="px-3 py-2">
                            <button
                              type="button"
                              role="checkbox"
                              aria-checked={checked}
                              aria-label={`Select ${entry.path}`}
                              disabled={isBusy}
                              onClick={() => onToggleEntry(entry.path)}
                              className="inline-flex items-center justify-center text-[var(--fp-text-secondary)] hover:text-[var(--fp-primary)]"
                            >
                              {checked ? (
                                <CheckSquare
                                  size={16}
                                  weight="fill"
                                  className="text-[var(--fp-primary)]"
                                />
                              ) : (
                                <Square size={16} />
                              )}
                            </button>
                          </td>
                          <td className="px-3 py-2 max-w-[320px]">
                            <div className="flex items-center gap-2 min-w-0">
                              {entry.kind === "directory" ? (
                                <Folder
                                  size={14}
                                  weight="fill"
                                  className="shrink-0 text-[var(--fp-primary)]"
                                />
                              ) : (
                                <FileIcon
                                  size={14}
                                  className="shrink-0 text-[var(--fp-text-secondary)]"
                                />
                              )}
                              <span
                                className="truncate font-mono-tabular text-[var(--fp-text)]"
                                title={entry.path}
                              >
                                {entry.path}
                              </span>
                            </div>
                            {entry.safety_warning && (
                              <p className="mt-0.5 text-[11px] text-[var(--fp-danger)]">
                                {entry.safety_warning}
                              </p>
                            )}
                          </td>
                          <td className="px-3 py-2 text-right font-mono-tabular text-[var(--fp-text-secondary)]">
                            {entry.kind === "directory"
                              ? "—"
                              : formatBytes(entry.uncompressed_size)}
                          </td>
                          <td className="px-3 py-2 text-right font-mono-tabular text-[var(--fp-text-secondary)]">
                            {entry.kind === "directory"
                              ? "—"
                              : formatBytes(entry.compressed_size)}
                          </td>
                          <td className="px-3 py-2 text-right font-mono-tabular text-[var(--fp-text-secondary)]">
                            {entry.blake3_hex ? (
                              <button
                                type="button"
                                onClick={() => handleCopyHash(entry.blake3_hex!)}
                                title={
                                  copiedHash === entry.blake3_hex
                                    ? "Copied full BLAKE3!"
                                    : `Copy BLAKE3: ${entry.blake3_hex}`
                                }
                                className="inline-flex items-center gap-1 rounded px-1.5 py-0.5 hover:bg-[var(--fp-inset)] hover:text-[var(--fp-text)]"
                              >
                                <span>
                                  {copiedHash === entry.blake3_hex
                                    ? "copied"
                                    : digestText}
                                </span>
                                <Copy size={11} />
                              </button>
                            ) : (
                              <span>{digestText}</span>
                            )}
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
            </section>

            {/* Extraction Policy Panel */}
            <section className="lg:col-span-4 rounded-xl border border-[var(--fp-border)] bg-[var(--fp-surface)] p-4 space-y-5 h-fit">
              <div>
                <label
                  htmlFor="extract-dest-dir"
                  className="block text-[12px] font-medium text-[var(--fp-text-secondary)]"
                >
                  Destination Directory
                </label>
                <div className="mt-1.5 flex gap-2">
                  <input
                    id="extract-dest-dir"
                    type="text"
                    disabled={isBusy}
                    value={destinationDir}
                    onChange={(e) => onDestinationDirChange(e.target.value)}
                    className="h-9 min-w-0 flex-1 rounded-lg border border-[var(--fp-border)] bg-[var(--fp-inset)] px-3 text-[12px] text-[var(--fp-text)] font-mono-tabular disabled:opacity-50"
                  />
                  <button
                    type="button"
                    disabled={isBusy}
                    onClick={onBrowseDestinationDir}
                    className="inline-flex h-9 shrink-0 items-center rounded-lg border border-[var(--fp-border-strong)] bg-[var(--fp-elevated)] px-3 text-[12px] font-medium text-[var(--fp-text)] hover:border-[var(--fp-primary)] disabled:opacity-50"
                  >
                    Browse
                  </button>
                </div>
              </div>

              <div>
                <span className="block text-[12px] font-medium text-[var(--fp-text-secondary)]">
                  Overwrite Policy
                </span>
                <div className="mt-2 grid grid-cols-2 gap-2">
                  {OVERWRITE_OPTIONS.map((opt) => {
                    const active = overwritePolicy === opt.value;
                    const isDanger = opt.value === "replace" && active;
                    return (
                      <button
                        key={opt.value}
                        type="button"
                        disabled={isBusy}
                        onClick={() => onOverwritePolicyChange(opt.value)}
                        className={`rounded-lg border p-2.5 text-left transition-colors disabled:opacity-50 ${
                          isDanger
                            ? "border-[var(--fp-danger)] bg-[var(--fp-danger-soft)]"
                            : active
                            ? "border-[var(--fp-primary)] bg-[var(--fp-primary-soft)]"
                            : "border-[var(--fp-border)] bg-[var(--fp-inset)] hover:border-[var(--fp-border-strong)]"
                        }`}
                      >
                        <span className="block text-[12px] font-semibold text-[var(--fp-text)]">
                          {opt.label}
                        </span>
                        <span className="mt-0.5 block text-[11px] text-[var(--fp-text-secondary)]">
                          {opt.desc}
                        </span>
                      </button>
                    );
                  })}
                </div>
              </div>

              <label className="flex items-start gap-2.5 cursor-pointer">
                <input
                  type="checkbox"
                  checked={verifyIntegrity}
                  disabled={isBusy}
                  onChange={(e) => onVerifyIntegrityChange(e.target.checked)}
                  className="mt-0.5 h-4 w-4 accent-[var(--fp-primary)]"
                />
                <span className="text-[12px] text-[var(--fp-text)]">
                  Verify BLAKE3 / CRC32 integrity digests before completing
                </span>
              </label>

              {inspection.format === "fpk" && (
                <div>
                  <label
                    htmlFor="extract-workers"
                    className="block text-[12px] font-medium text-[var(--fp-text-secondary)]"
                  >
                    Parallel Workers
                  </label>
                  <select
                    id="extract-workers"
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
                          {n} {n === 1 ? "worker" : "workers"}
                        </option>
                      ))}
                  </select>
                </div>
              )}

              <div className="space-y-2 pt-1">
                {selectedEntries.size > 0 && (
                  <button
                    type="button"
                    disabled={
                      isBusy || !destinationDir.trim() || selectedUnsafe
                    }
                    onClick={() => onStartExtract(false)}
                    className="inline-flex h-10 w-full items-center justify-center rounded-lg bg-[var(--fp-primary)] px-4 text-[13px] font-semibold text-white transition-colors hover:bg-[var(--fp-primary-hover)] active:scale-[0.98] disabled:cursor-not-allowed disabled:opacity-45"
                  >
                    Extract Selected ({selectedEntries.size})
                  </button>
                )}
                <button
                  type="button"
                  disabled={isBusy || !destinationDir.trim() || unsafeCount > 0}
                  onClick={() => onStartExtract(true)}
                  className={`inline-flex h-10 w-full items-center justify-center rounded-lg px-4 text-[13px] font-semibold transition-colors active:scale-[0.98] disabled:cursor-not-allowed disabled:opacity-45 ${
                    selectedEntries.size === 0
                      ? "bg-[var(--fp-primary)] text-white hover:bg-[var(--fp-primary-hover)]"
                      : "border border-[var(--fp-border-strong)] bg-[var(--fp-elevated)] text-[var(--fp-text)] hover:border-[var(--fp-primary)]"
                  }`}
                >
                  {unsafeCount > 0
                    ? "Extract All Blocked (Unsafe Entries)"
                    : "Extract All Entries"}
                </button>
              </div>
            </section>
          </div>
        </>
      )}
    </div>
  );
}
