import { useCallback, useEffect, useState } from "react";
import {
  Archive,
  Cpu,
  Gauge,
  House,
  Moon,
  Package,
  ShieldCheck,
  Sun,
} from "@phosphor-icons/react";
import { BenchmarkView } from "./components/BenchmarkView";
import { BrandMark } from "./components/BrandMark";
import { CreateArchiveView } from "./components/CreateArchiveView";
import { ExtractInspectView } from "./components/ExtractInspectView";
import { WorkspaceView } from "./components/WorkspaceView";
import {
  deriveArchiveOutputPath,
  deriveExtractDestination,
  isArchivePath,
  parseBackendError,
} from "./lib/formatters";
import {
  cancelOperation,
  clearRecentActivity,
  createArchive,
  extractArchive,
  getAppInfo,
  getRecentActivity,
  inspectArchive,
  isTauriRuntime,
  openInFileManager,
  pickArchiveFileDialog,
  pickFilesDialog,
  pickFolderDialog,
  pickSaveArchiveDialog,
  runBenchmark,
  statPaths,
  subscribeNativeFileDrop,
  subscribeOperationEvents,
} from "./lib/tauriBridge";
import type {
  AppInfo,
  ArchiveFormat,
  ArchiveInspection,
  BenchmarkReport,
  OperationProgress,
  OperationSummary,
  OverwritePolicy,
  StagedPathMeta,
  UiError,
  WorkloadKind,
} from "./types/flashpack";

type NavView = "workspace" | "create" | "extract" | "benchmarks";

const NAV_ITEMS: { id: NavView; label: string; icon: typeof House }[] = [
  { id: "workspace", label: "Workspace", icon: House },
  { id: "create", label: "Create", icon: Package },
  { id: "extract", label: "Inspect & Extract", icon: Archive },
  { id: "benchmarks", label: "Benchmarks", icon: Gauge },
];

export function App() {
  const [view, setView] = useState<NavView>("workspace");
  const [theme, setTheme] = useState<"dark" | "light">("dark");
  const [appInfo, setAppInfo] = useState<AppInfo | null>(null);
  const [recentActivity, setRecentActivity] = useState<OperationSummary[]>([]);
  const [isDraggingOver, setIsDraggingOver] = useState(false);

  // Active operation state
  const [activeOpId, setActiveOpId] = useState<string | null>(null);
  const [activeOpKind, setActiveOpKind] = useState<
    "create" | "extract" | "benchmark" | null
  >(null);
  const [progress, setProgress] = useState<OperationProgress | null>(null);

  // Create workflow state
  const [sources, setSources] = useState<string[]>([]);
  const [sourceMeta, setSourceMeta] = useState<Record<string, StagedPathMeta>>(
    {}
  );
  const [createFormat, setCreateFormat] = useState<ArchiveFormat>("fpk");
  const [outputPath, setOutputPath] = useState("");
  const [compressionLevel, setCompressionLevel] = useState(3);
  const [chunkSize, setChunkSize] = useState(1024 * 1024);
  const [createWorkers, setCreateWorkers] = useState(0);
  const [createSummary, setCreateSummary] = useState<OperationSummary | null>(
    null
  );
  const [createError, setCreateError] = useState<UiError | null>(null);

  // Extract & Inspect workflow state
  const [inspectPath, setInspectPath] = useState("");
  const [inspection, setInspection] = useState<ArchiveInspection | null>(null);
  const [isInspecting, setIsInspecting] = useState(false);
  const [inspectError, setInspectError] = useState<UiError | null>(null);
  const [selectedEntries, setSelectedEntries] = useState<Set<string>>(
    new Set()
  );
  const [destinationDir, setDestinationDir] = useState("");
  const [overwritePolicy, setOverwritePolicy] =
    useState<OverwritePolicy>("abort");
  const [verifyIntegrity, setVerifyIntegrity] = useState(true);
  const [extractWorkers, setExtractWorkers] = useState(0);
  const [extractSummary, setExtractSummary] =
    useState<OperationSummary | null>(null);
  const [extractError, setExtractError] = useState<UiError | null>(null);

  // Benchmark workflow state
  const [benchWorkloads, setBenchWorkloads] = useState<WorkloadKind[]>([
    "many_small_files",
    "few_large_files",
    "mixed_workspace",
    "source_tree",
  ]);
  const [benchChunkSize, setBenchChunkSize] = useState(1024 * 1024);
  const [benchReport, setBenchReport] = useState<BenchmarkReport | null>(null);
  const [benchError, setBenchError] = useState<UiError | null>(null);

  useEffect(() => {
    const root = document.documentElement;
    root.classList.remove("dark", "light");
    root.classList.add(theme);
  }, [theme]);

  useEffect(() => {
    void getAppInfo().then(setAppInfo);
    void getRecentActivity().then(setRecentActivity);
  }, []);

  const refreshHistory = useCallback(() => {
    void getRecentActivity().then(setRecentActivity);
  }, []);

  useEffect(() => {
    let cleanup: (() => void) | undefined;
    void subscribeOperationEvents({
      onProgress: (p) => {
        setProgress(p);
      },
      onCompleted: (summary) => {
        setActiveOpId(null);
        setActiveOpKind(null);
        setProgress(null);
        if (summary.operation_kind === "create") {
          setCreateSummary(summary);
          setCreateError(null);
        } else if (summary.operation_kind === "extract") {
          setExtractSummary(summary);
          setExtractError(null);
        }
        refreshHistory();
      },
      onFailed: (payload) => {
        setActiveOpId(null);
        setActiveOpKind(null);
        setProgress(null);
        if (payload.kind === "create") {
          setCreateError(payload.error);
        } else if (payload.kind === "extract") {
          setExtractError(payload.error);
        } else if (payload.kind === "benchmark") {
          setBenchError(payload.error);
        }
      },
      onBenchmarkCompleted: (payload) => {
        setActiveOpId(null);
        setActiveOpKind(null);
        setProgress(null);
        setBenchReport(payload.report);
        setBenchError(null);
      },
    }).then((unlisten) => {
      cleanup = unlisten;
    });
    return () => cleanup?.();
  }, [refreshHistory]);

  const stageNewSources = useCallback(
    async (newPaths: string[], switchView = true) => {
      if (newPaths.length === 0) return;
      setCreateError(null);
      setCreateSummary(null);
      setSources((prev) => {
        const merged = Array.from(new Set([...prev, ...newPaths]));
        if (!outputPath && merged.length > 0) {
          setOutputPath(deriveArchiveOutputPath(merged[0], createFormat));
        }
        return merged;
      });
      if (switchView) {
        setView("create");
      }
      const metas = await statPaths(newPaths);
      setSourceMeta((prev) => {
        const next = { ...prev };
        for (const m of metas) {
          next[m.path] = m;
        }
        return next;
      });
    },
    [createFormat, outputPath]
  );

  const openAndInspectArchive = useCallback(async (path: string) => {
    setInspectPath(path);
    setDestinationDir(deriveExtractDestination(path));
    setInspectError(null);
    setExtractError(null);
    setExtractSummary(null);
    setIsInspecting(true);
    setView("extract");

    try {
      const result = await inspectArchive(path);
      setInspection(result);
      setSelectedEntries(new Set());
    } catch (err) {
      setInspection(null);
      setInspectError(parseBackendError(err));
    } finally {
      setIsInspecting(false);
    }
  }, []);

  useEffect(() => {
    let cleanup: (() => void) | undefined;
    void subscribeNativeFileDrop(
      (paths) => {
        if (activeOpId) return;
        if (
          paths.length === 1 &&
          isArchivePath(paths[0]) &&
          view !== "create"
        ) {
          void openAndInspectArchive(paths[0]);
        } else {
          void stageNewSources(paths, true);
        }
      },
      setIsDraggingOver
    ).then((unlisten) => {
      cleanup = unlisten;
    });
    return () => cleanup?.();
  }, [activeOpId, openAndInspectArchive, stageNewSources, view]);

  const handleFormatChange = (fmt: ArchiveFormat) => {
    setCreateFormat(fmt);
    if (fmt === "fpk" && compressionLevel === 0) setCompressionLevel(3);
    if (fmt === "zip" && compressionLevel > 9) setCompressionLevel(6);
    if (outputPath) {
      setOutputPath(outputPath.replace(/\.(zip|fpk)$/i, "") + `.${fmt}`);
    } else if (sources.length > 0) {
      setOutputPath(deriveArchiveOutputPath(sources[0], fmt));
    }
  };

  const handleAddFiles = async () => {
    const picked = await pickFilesDialog(true);
    await stageNewSources(picked, true);
  };

  const handleAddFolder = async () => {
    const picked = await pickFolderDialog(false);
    await stageNewSources(picked, true);
  };

  const handleOpenArchivePicker = async () => {
    const picked = await pickArchiveFileDialog();
    if (picked) {
      await openAndInspectArchive(picked);
    }
  };

  const handleStartCreate = async () => {
    setCreateError(null);
    setCreateSummary(null);
    try {
      const opId = await createArchive({
        sources,
        output_path: outputPath.trim(),
        format: createFormat,
        compression_level: compressionLevel,
        chunk_size: chunkSize,
        max_workers: createWorkers,
      });
      setActiveOpId(opId);
      setActiveOpKind("create");
    } catch (err) {
      setCreateError(parseBackendError(err));
    }
  };

  const handleStartExtract = async (extractAll: boolean) => {
    if (!inspection) return;
    setExtractError(null);
    setExtractSummary(null);
    try {
      const opId = await extractArchive({
        archive_path: inspectPath,
        destination_dir: destinationDir.trim(),
        selected_entries: extractAll ? null : Array.from(selectedEntries),
        overwrite_policy: overwritePolicy,
        verify_integrity: verifyIntegrity,
        max_workers: extractWorkers,
      });
      setActiveOpId(opId);
      setActiveOpKind("extract");
    } catch (err) {
      setExtractError(parseBackendError(err));
    }
  };

  const handleRunBenchmark = async () => {
    setBenchError(null);
    try {
      const opId = await runBenchmark(benchWorkloads, benchChunkSize);
      setActiveOpId(opId);
      setActiveOpKind("benchmark");
    } catch (err) {
      setBenchError(parseBackendError(err));
    }
  };

  const handleCancelActive = async () => {
    if (activeOpId) {
      await cancelOperation(activeOpId);
    }
  };

  const handleToggleEntry = (path: string) => {
    setSelectedEntries((prev) => {
      const next = new Set(prev);
      if (next.has(path)) {
        next.delete(path);
      } else {
        next.add(path);
      }
      return next;
    });
  };

  const handleSelectAllSafe = () => {
    if (!inspection) return;
    setSelectedEntries(
      new Set(inspection.entries.filter((e) => e.is_safe).map((e) => e.path))
    );
  };

  const isBusy = activeOpId !== null;
  const runtimeDesktop = isTauriRuntime();

  return (
    <div className="flex h-full min-h-[100dvh] flex-col md:flex-row bg-[var(--fp-canvas)] text-[var(--fp-text)]">
      {/* Left Perimeter Rail (Desktop) / Top Compact Nav (Mobile) */}
      <aside className="flex shrink-0 flex-col justify-between border-b border-[var(--fp-border)] bg-[var(--fp-surface)] md:w-[220px] md:border-b-0 md:border-r">
        <div>
          <div className="flex h-[52px] items-center justify-between border-b border-[var(--fp-border)] px-4">
            <div className="flex items-center gap-2.5">
              <BrandMark size={24} />
              <span className="text-[14px] font-semibold tracking-[-0.01em] text-[var(--fp-text)]">
                FlashPack
              </span>
            </div>
            <span className="rounded bg-[var(--fp-inset)] px-1.5 py-0.5 text-[10px] font-medium text-[var(--fp-text-secondary)] font-mono-tabular">
              v{appInfo?.version ?? "0.1.0"}
            </span>
          </div>

          <nav
            aria-label="Primary navigation"
            className="flex flex-row gap-1 overflow-x-auto p-2 md:flex-col"
          >
            {NAV_ITEMS.map((item) => {
              const Icon = item.icon;
              const active = view === item.id;
              const runningHere =
                (item.id === "create" && activeOpKind === "create") ||
                (item.id === "extract" && activeOpKind === "extract") ||
                (item.id === "benchmarks" && activeOpKind === "benchmark");
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => setView(item.id)}
                  className={`flex h-9 shrink-0 items-center justify-between gap-2.5 rounded-lg px-3 text-[13px] font-medium transition-colors ${
                    active
                      ? "bg-[var(--fp-primary-soft)] text-[var(--fp-primary)]"
                      : "text-[var(--fp-text-secondary)] hover:bg-[var(--fp-elevated)] hover:text-[var(--fp-text)]"
                  }`}
                >
                  <span className="flex items-center gap-2.5">
                    <Icon size={16} weight={active ? "fill" : "regular"} />
                    <span>{item.label}</span>
                  </span>
                  {runningHere && (
                    <span
                      className="h-2 w-2 rounded-full bg-[var(--fp-primary)] animate-pulse"
                      aria-label="Operation running"
                    />
                  )}
                </button>
              );
            })}
          </nav>
        </div>

        {/* Perimeter Rail Telemetry Footer */}
        <div className="hidden border-t border-[var(--fp-border)] p-3 md:block space-y-2.5">
          <div className="rounded-lg border border-[var(--fp-border)] bg-[var(--fp-inset)] p-2.5 space-y-1.5">
            <div className="flex items-center justify-between text-[11px] text-[var(--fp-text-secondary)]">
              <span className="flex items-center gap-1.5">
                <Cpu size={13} />
                <span>Rayon Workers</span>
              </span>
              <span className="font-mono-tabular text-[var(--fp-text)]">
                {appInfo?.logical_cpus ?? "—"} cores
              </span>
            </div>
            <div className="flex items-center justify-between text-[11px] text-[var(--fp-text-secondary)]">
              <span className="flex items-center gap-1.5">
                <ShieldCheck size={13} className="text-[var(--fp-success)]" />
                <span>Engine</span>
              </span>
              <span className="font-mono-tabular text-[var(--fp-text)]">
                Rust · FPK v1
              </span>
            </div>
          </div>

          <button
            type="button"
            onClick={() => setTheme((t) => (t === "dark" ? "light" : "dark"))}
            className="flex h-8 w-full items-center justify-between rounded-lg border border-[var(--fp-border)] bg-[var(--fp-inset)] px-2.5 text-[12px] text-[var(--fp-text-secondary)] transition-colors hover:border-[var(--fp-border-strong)] hover:text-[var(--fp-text)]"
          >
            <span>{theme === "dark" ? "Dark Bench" : "Light Bench"}</span>
            {theme === "dark" ? <Moon size={14} /> : <Sun size={14} />}
          </button>
        </div>
      </aside>

      {/* Main Content Shell */}
      <div className="flex min-w-0 flex-1 flex-col">
        <header className="flex h-[52px] shrink-0 items-center justify-between border-b border-[var(--fp-border)] bg-[var(--fp-surface)] px-5">
          <div className="flex items-center gap-2 text-[12px] text-[var(--fp-text-secondary)]">
            <span
              className={`inline-block h-2 w-2 rounded-full ${
                runtimeDesktop ? "bg-[var(--fp-success)]" : "bg-[var(--fp-warning)]"
              }`}
            />
            <span>
              {runtimeDesktop
                ? "Rust Native Core Ready"
                : "UI Preview Mode (launch via Tauri for native disk IPC)"}
            </span>
          </div>

          <div className="flex items-center gap-2">
            <button
              type="button"
              disabled={isBusy}
              onClick={handleOpenArchivePicker}
              className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-[var(--fp-border)] bg-[var(--fp-inset)] px-2.5 text-[12px] font-medium text-[var(--fp-text)] hover:border-[var(--fp-primary)] disabled:opacity-50"
            >
              <Archive size={14} />
              <span>Open Archive</span>
            </button>
            <button
              type="button"
              onClick={() => setTheme((t) => (t === "dark" ? "light" : "dark"))}
              aria-label="Toggle color theme"
              className="inline-flex h-8 w-8 items-center justify-center rounded-lg border border-[var(--fp-border)] bg-[var(--fp-inset)] text-[var(--fp-text-secondary)] md:hidden"
            >
              {theme === "dark" ? <Moon size={14} /> : <Sun size={14} />}
            </button>
          </div>
        </header>

        <main className="flex-1 overflow-y-auto px-5 py-6 md:px-7">
          <div className="mx-auto max-w-[1160px]">
            {view === "workspace" && (
              <WorkspaceView
                recentActivity={recentActivity}
                isDraggingOver={isDraggingOver}
                onStartCreateWithFiles={handleAddFiles}
                onStartCreateWithFolder={handleAddFolder}
                onOpenArchiveToInspect={handleOpenArchivePicker}
                onNavigateBenchmarks={() => setView("benchmarks")}
                onInspectPath={openAndInspectArchive}
                onOpenInFolder={(p) => void openInFileManager(p)}
                onClearHistory={() => {
                  void clearRecentActivity().then(refreshHistory);
                }}
              />
            )}

            {view === "create" && (
              <CreateArchiveView
                sources={sources}
                sourceMeta={sourceMeta}
                format={createFormat}
                outputPath={outputPath}
                compressionLevel={compressionLevel}
                chunkSize={chunkSize}
                maxWorkers={createWorkers}
                logicalCpus={appInfo?.logical_cpus ?? 8}
                isBusy={isBusy}
                progress={activeOpKind === "create" ? progress : null}
                lastSummary={createSummary}
                error={createError}
                isDraggingOver={isDraggingOver}
                onAddFiles={handleAddFiles}
                onAddFolder={handleAddFolder}
                onRemoveSource={(p) =>
                  setSources((prev) => prev.filter((item) => item !== p))
                }
                onClearSources={() => {
                  setSources([]);
                  setSourceMeta({});
                  setOutputPath("");
                }}
                onFormatChange={handleFormatChange}
                onOutputPathChange={setOutputPath}
                onBrowseOutputPath={() => {
                  const defaultTarget =
                    outputPath ||
                    (sources[0]
                      ? deriveArchiveOutputPath(sources[0], createFormat)
                      : `package.${createFormat}`);
                  void pickSaveArchiveDialog(defaultTarget, createFormat).then(
                    (picked) => {
                      if (picked) setOutputPath(picked);
                    }
                  );
                }}
                onCompressionLevelChange={setCompressionLevel}
                onChunkSizeChange={setChunkSize}
                onMaxWorkersChange={setCreateWorkers}
                onStartCreate={handleStartCreate}
                onCancel={handleCancelActive}
                onOpenDestinationFolder={(p) => void openInFileManager(p)}
                onInspectCreated={(p) => void openAndInspectArchive(p)}
              />
            )}

            {view === "extract" && (
              <ExtractInspectView
                archivePath={inspectPath}
                inspection={inspection}
                isInspecting={isInspecting}
                inspectError={inspectError}
                selectedEntries={selectedEntries}
                destinationDir={destinationDir}
                overwritePolicy={overwritePolicy}
                verifyIntegrity={verifyIntegrity}
                maxWorkers={extractWorkers}
                logicalCpus={appInfo?.logical_cpus ?? 8}
                isBusy={isBusy}
                progress={activeOpKind === "extract" ? progress : null}
                lastSummary={extractSummary}
                extractError={extractError}
                isDraggingOver={isDraggingOver}
                onPickArchive={handleOpenArchivePicker}
                onToggleEntry={handleToggleEntry}
                onSelectAllSafe={handleSelectAllSafe}
                onClearSelection={() => setSelectedEntries(new Set())}
                onDestinationDirChange={setDestinationDir}
                onBrowseDestinationDir={() => {
                  void pickFolderDialog(false).then((picked) => {
                    if (picked[0]) setDestinationDir(picked[0]);
                  });
                }}
                onOverwritePolicyChange={setOverwritePolicy}
                onVerifyIntegrityChange={setVerifyIntegrity}
                onMaxWorkersChange={setExtractWorkers}
                onStartExtract={(all) => void handleStartExtract(all)}
                onCancel={handleCancelActive}
                onOpenDestinationFolder={(p) => void openInFileManager(p)}
              />
            )}

            {view === "benchmarks" && (
              <BenchmarkView
                selectedWorkloads={benchWorkloads}
                chunkSize={benchChunkSize}
                isBusy={isBusy}
                progress={activeOpKind === "benchmark" ? progress : null}
                report={benchReport}
                error={benchError}
                onToggleWorkload={(w) => {
                  setBenchWorkloads((prev) =>
                    prev.includes(w)
                      ? prev.filter((item) => item !== w)
                      : [...prev, w]
                  );
                }}
                onChunkSizeChange={setBenchChunkSize}
                onRunBenchmark={() => void handleRunBenchmark()}
                onCancel={handleCancelActive}
              />
            )}
          </div>
        </main>
      </div>
    </div>
  );
}

export default App;
