import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open, save } from "@tauri-apps/plugin-dialog";
import type {
  AppInfo,
  ArchiveFormat,
  ArchiveInspection,
  BenchmarkCompletedPayload,
  CreateArchiveRequest,
  ExtractArchiveRequest,
  OperationFailedPayload,
  OperationProgress,
  OperationSummary,
  StagedPathMeta,
  WorkloadKind,
} from "../types/flashpack";

export function isTauriRuntime(): boolean {
  return (
    typeof window !== "undefined" &&
    "__TAURI_INTERNALS__" in window
  );
}

export async function getAppInfo(): Promise<AppInfo> {
  if (!isTauriRuntime()) {
    return {
      name: "FlashPack",
      version: "0.1.0",
      os: "desktop-preview",
      arch: "x86_64",
      logical_cpus: navigator.hardwareConcurrency || 8,
      default_chunk_size: 1024 * 1024,
      supported_formats: ["zip", "fpk"],
    };
  }
  return invoke<AppInfo>("get_app_info");
}

export async function statPaths(paths: string[]): Promise<StagedPathMeta[]> {
  if (!isTauriRuntime()) return [];
  return invoke<StagedPathMeta[]>("stat_paths", { paths });
}

export async function inspectArchive(path: string): Promise<ArchiveInspection> {
  if (!isTauriRuntime()) {
    throw {
      code: "PREVIEW_MODE",
      message: "Tauri desktop backend is required to inspect local archives on disk.",
    };
  }
  return invoke<ArchiveInspection>("inspect_archive", { path });
}

export async function createArchive(options: CreateArchiveRequest): Promise<string> {
  if (!isTauriRuntime()) {
    throw {
      code: "PREVIEW_MODE",
      message: "Launch FlashPack via `npm run tauri dev` to run native Rust compression.",
    };
  }
  return invoke<string>("create_archive", { options });
}

export async function extractArchive(options: ExtractArchiveRequest): Promise<string> {
  if (!isTauriRuntime()) {
    throw {
      code: "PREVIEW_MODE",
      message: "Launch FlashPack via `npm run tauri dev` to run safe Rust extraction.",
    };
  }
  return invoke<string>("extract_archive", { options });
}

export async function runBenchmark(
  workloads: WorkloadKind[],
  chunkSize: number
): Promise<string> {
  if (!isTauriRuntime()) {
    throw {
      code: "PREVIEW_MODE",
      message: "Launch FlashPack via `npm run tauri dev` to measure local ZIP vs. FPK benchmarks.",
    };
  }
  return invoke<string>("run_benchmark", { workloads, chunkSize });
}

export async function cancelOperation(operationId: string): Promise<boolean> {
  if (!isTauriRuntime()) return false;
  return invoke<boolean>("cancel_operation", { operationId });
}

export async function getRecentActivity(): Promise<OperationSummary[]> {
  if (!isTauriRuntime()) return [];
  return invoke<OperationSummary[]>("get_recent_activity");
}

export async function clearRecentActivity(): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>("clear_recent_activity");
}

export async function openInFileManager(path: string): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>("open_in_file_manager", { path });
}

export async function pickFilesDialog(multiple = true): Promise<string[]> {
  if (!isTauriRuntime()) return [];
  const res = await open({ multiple, directory: false });
  if (!res) return [];
  return Array.isArray(res) ? res : [res];
}

export async function pickFolderDialog(multiple = false): Promise<string[]> {
  if (!isTauriRuntime()) return [];
  const res = await open({ multiple, directory: true });
  if (!res) return [];
  return Array.isArray(res) ? res : [res];
}

export async function pickArchiveFileDialog(): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  const res = await open({
    multiple: false,
    directory: false,
    filters: [{ name: "FlashPack & ZIP Archives", extensions: ["fpk", "zip"] }],
  });
  return typeof res === "string" ? res : null;
}

export async function pickSaveArchiveDialog(
  defaultPath: string,
  format: ArchiveFormat
): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  const res = await save({
    defaultPath,
    filters: [
      format === "fpk"
        ? { name: "FlashPack Archive", extensions: ["fpk"] }
        : { name: "ZIP Archive", extensions: ["zip"] },
    ],
  });
  return res ?? null;
}

export async function subscribeOperationEvents(handlers: {
  onProgress: (p: OperationProgress) => void;
  onCompleted: (s: OperationSummary) => void;
  onFailed: (f: OperationFailedPayload) => void;
  onBenchmarkCompleted: (b: BenchmarkCompletedPayload) => void;
}): Promise<() => void> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  const unlisteners: UnlistenFn[] = await Promise.all([
    listen<OperationProgress>("operation_progress", (e) => handlers.onProgress(e.payload)),
    listen<OperationSummary>("operation_completed", (e) => handlers.onCompleted(e.payload)),
    listen<OperationFailedPayload>("operation_failed", (e) => handlers.onFailed(e.payload)),
    listen<BenchmarkCompletedPayload>("benchmark_completed", (e) =>
      handlers.onBenchmarkCompleted(e.payload)
    ),
  ]);
  return () => {
    unlisteners.forEach((fn) => fn());
  };
}

export async function subscribeNativeFileDrop(
  onDrop: (paths: string[]) => void,
  onHoverChange: (hovering: boolean) => void
): Promise<() => void> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  const unlisten = await getCurrentWebview().onDragDropEvent((event) => {
    if (event.payload.type === "enter" || event.payload.type === "over") {
      onHoverChange(true);
    } else if (event.payload.type === "leave") {
      onHoverChange(false);
    } else if (event.payload.type === "drop") {
      onHoverChange(false);
      if (event.payload.paths.length > 0) {
        onDrop(event.payload.paths);
      }
    }
  });
  return unlisten;
}
