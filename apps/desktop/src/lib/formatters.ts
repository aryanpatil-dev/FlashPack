import type { ArchiveFormat, OperationPhase } from "../types/flashpack";

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  const units = ["B", "KiB", "MiB", "GiB", "TiB"];
  const exponent = Math.min(
    Math.floor(Math.log(bytes) / Math.log(1024)),
    units.length - 1
  );
  const value = bytes / 1024 ** exponent;
  if (exponent === 0) return `${bytes} B`;
  return `${value.toFixed(value >= 100 ? 1 : 2)} ${units[exponent]}`;
}

export function formatDurationMs(ms: number): string {
  if (!Number.isFinite(ms) || ms < 0) return "0 ms";
  if (ms < 1000) return `${Math.round(ms)} ms`;
  const secs = ms / 1000;
  if (secs < 60) return `${secs.toFixed(2)} s`;
  const mins = Math.floor(secs / 60);
  const rem = (secs % 60).toFixed(1);
  return `${mins}m ${rem}s`;
}

export function formatSavingsPercent(inputBytes: number, outputBytes: number): string {
  if (inputBytes <= 0) return "0.0%";
  const saved = ((inputBytes - outputBytes) / inputBytes) * 100;
  return `${saved >= 0 ? "-" : "+"}${Math.abs(saved).toFixed(1)}%`;
}

export function formatPhaseLabel(phase: OperationPhase): string {
  switch (phase) {
    case "scanning":
      return "Scanning source files";
    case "compressing":
      return "Compressing chunks";
    case "writing_metadata":
      return "Writing manifest & footer";
    case "inspecting":
      return "Validating archive metadata";
    case "extracting":
      return "Extracting entries";
    case "verifying":
      return "Verifying digests";
    case "cleaning_up":
      return "Cleaning up partial output";
    case "completed":
      return "Completed";
    case "cancelled":
      return "Cancelled";
    case "failed":
      return "Failed";
  }
}

export function isArchivePath(path: string): boolean {
  const lower = path.toLowerCase();
  return lower.endsWith(".zip") || lower.endsWith(".fpk");
}

export function basename(path: string): string {
  const normalized = path.replace(/\\/g, "/").replace(/\/+$/, "");
  const idx = normalized.lastIndexOf("/");
  return idx >= 0 ? normalized.slice(idx + 1) : normalized;
}

export function dirname(path: string): string {
  const sep = path.includes("\\") ? "\\" : "/";
  const trimmed = path.replace(/[\\/]+$/, "");
  const idx = Math.max(trimmed.lastIndexOf("/"), trimmed.lastIndexOf("\\"));
  return idx > 0 ? trimmed.slice(0, idx) : trimmed || sep;
}

export function deriveArchiveOutputPath(
  firstSource: string,
  format: ArchiveFormat
): string {
  const parent = dirname(firstSource);
  const base = basename(firstSource).replace(/\.[^.]+$/, "") || "archive";
  const sep = firstSource.includes("\\") ? "\\" : "/";
  return `${parent}${sep}${base}.${format}`;
}

export function deriveExtractDestination(archivePath: string): string {
  const parent = dirname(archivePath);
  const base = basename(archivePath).replace(/\.(zip|fpk)$/i, "") || "extracted";
  const sep = archivePath.includes("\\") ? "\\" : "/";
  return `${parent}${sep}${base}`;
}

export function parseBackendError(err: unknown): { code: string; message: string } {
  if (typeof err === "object" && err !== null) {
    const record = err as Record<string, unknown>;
    if (typeof record.code === "string" && typeof record.message === "string") {
      return { code: record.code, message: record.message };
    }
    if (typeof record.message === "string") {
      return { code: "ERROR", message: record.message };
    }
  }
  if (typeof err === "string") {
    return { code: "ERROR", message: err };
  }
  return { code: "UNKNOWN", message: "An unexpected operation error occurred." };
}
