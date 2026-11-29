export type ArchiveFormat = "zip" | "fpk";

export type OverwritePolicy = "abort" | "skip" | "rename" | "replace";

export type EntryKind = "file" | "directory" | "symlink";

export type OperationPhase =
  | "scanning"
  | "compressing"
  | "writing_metadata"
  | "inspecting"
  | "extracting"
  | "verifying"
  | "cleaning_up"
  | "completed"
  | "cancelled"
  | "failed";

export type OperationKind = "create" | "extract" | "inspect" | "benchmark";

export type WorkloadKind =
  | "many_small_files"
  | "few_large_files"
  | "mixed_workspace"
  | "incompressible_media"
  | "source_tree"
  | "deep_tree";

export interface UiError {
  code: string;
  message: string;
}

export interface AppInfo {
  name: string;
  version: string;
  os: string;
  arch: string;
  logical_cpus: number;
  default_chunk_size: number;
  supported_formats: string[];
}

export interface StagedPathMeta {
  path: string;
  name: string;
  is_dir: boolean;
  size_bytes: number;
  file_count: number;
  exists: boolean;
}

export interface SafetyLimits {
  max_entries: number;
  max_path_bytes: number;
  max_single_file_bytes: number;
  max_total_uncompressed_bytes: number;
  max_compression_ratio: number;
  ratio_check_min_bytes: number;
  allow_symlinks: boolean;
}

export interface ArchiveEntryInfo {
  path: string;
  kind: EntryKind;
  uncompressed_size: number;
  compressed_size: number;
  modified_unix_secs: number | null;
  chunk_count: number;
  blake3_hex: string | null;
  crc32: number | null;
  is_safe: boolean;
  safety_warning: string | null;
}

export interface ArchiveInspection {
  path: string;
  format: ArchiveFormat;
  format_version: string;
  file_size: number;
  total_uncompressed_size: number;
  total_compressed_size: number;
  entry_count: number;
  chunk_count: number;
  chunk_size: number | null;
  metadata_verified: boolean;
  warnings: string[];
  entries: ArchiveEntryInfo[];
}

export interface CreateArchiveRequest {
  sources: string[];
  output_path: string;
  format: ArchiveFormat;
  compression_level: number;
  chunk_size: number;
  max_workers: number;
}

export interface ExtractArchiveRequest {
  archive_path: string;
  destination_dir: string;
  selected_entries: string[] | null;
  overwrite_policy: OverwritePolicy;
  verify_integrity: boolean;
  max_workers: number;
  limits?: SafetyLimits;
}

export interface OperationProgress {
  operation_id: string;
  phase: OperationPhase;
  files_completed: number;
  files_total: number;
  bytes_processed: number;
  bytes_total: number;
  current_path: string | null;
  elapsed_ms: number;
  throughput_mb_s: number;
}

export interface OperationSummary {
  operation_id: string;
  operation_kind: OperationKind;
  format: ArchiveFormat;
  archive_path: string;
  destination_path: string | null;
  files_processed: number;
  files_skipped: number;
  files_failed: number;
  input_bytes: number;
  output_bytes: number;
  compression_ratio: number;
  elapsed_ms: number;
  throughput_mb_s: number;
  integrity_verified: boolean;
  warnings: string[];
}

export interface OperationStartedPayload {
  operation_id: string;
  kind: OperationKind;
  target: string;
}

export interface OperationFailedPayload {
  operation_id: string;
  kind: OperationKind;
  error: UiError;
}

export interface BenchmarkEntryResult {
  workload: WorkloadKind;
  workload_label: string;
  engine_label: string;
  format: ArchiveFormat;
  workers: number;
  compression_level: number;
  chunk_size: number;
  input_bytes: number;
  file_count: number;
  output_bytes: number;
  compression_ratio: number;
  create_ms: number;
  create_throughput_mb_s: number;
  extract_ms: number;
  extract_throughput_mb_s: number;
}

export interface HostEnvironmentInfo {
  os: string;
  arch: string;
  logical_cpus: number;
}

export interface BenchmarkReport {
  host: HostEnvironmentInfo;
  results: BenchmarkEntryResult[];
  total_duration_ms: number;
}

export interface BenchmarkCompletedPayload {
  operation_id: string;
  report: BenchmarkReport;
}
