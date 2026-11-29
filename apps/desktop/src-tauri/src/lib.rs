use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use flashpack_benchmark::{run_benchmarks, BenchmarkReport, WorkloadKind};
use flashpack_core::{
    ArchiveFormat, ArchiveInspection, CancellationToken, CreateArchiveOptions,
    ExtractArchiveOptions, FlashPackError, OperationKind, OperationPhase, OperationProgress,
    OperationSummary, OverwritePolicy, ProgressCallback, SafetyLimits, DEFAULT_CHUNK_SIZE,
};
use flashpack_native::{create_fpk, extract_fpk, inspect_fpk};
use flashpack_zip::{create_zip, extract_zip, inspect_zip};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize)]
pub struct UiError {
    pub code: String,
    pub message: String,
}

impl From<FlashPackError> for UiError {
    fn from(err: FlashPackError) -> Self {
        Self {
            code: err.code().to_string(),
            message: err.to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub os: String,
    pub arch: String,
    pub logical_cpus: usize,
    pub default_chunk_size: usize,
    pub supported_formats: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StagedPathMeta {
    pub path: String,
    pub name: String,
    pub is_dir: bool,
    pub size_bytes: u64,
    pub file_count: usize,
    pub exists: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateArchiveRequest {
    pub sources: Vec<String>,
    pub output_path: String,
    pub format: ArchiveFormat,
    #[serde(default = "default_level")]
    pub compression_level: i32,
    #[serde(default = "default_chunk")]
    pub chunk_size: usize,
    #[serde(default)]
    pub max_workers: usize,
}

fn default_level() -> i32 {
    3
}
fn default_chunk() -> usize {
    DEFAULT_CHUNK_SIZE
}

#[derive(Debug, Clone, Deserialize)]
pub struct ExtractArchiveRequest {
    pub archive_path: String,
    pub destination_dir: String,
    #[serde(default)]
    pub selected_entries: Option<Vec<String>>,
    #[serde(default)]
    pub overwrite_policy: OverwritePolicy,
    #[serde(default = "default_true")]
    pub verify_integrity: bool,
    #[serde(default)]
    pub max_workers: usize,
    #[serde(default)]
    pub limits: SafetyLimits,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize)]
pub struct OperationStatusSnapshot {
    pub operation_id: String,
    pub active: bool,
    pub last_progress: Option<OperationProgress>,
    pub summary: Option<OperationSummary>,
    pub error: Option<UiError>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OperationStartedPayload {
    pub operation_id: String,
    pub kind: OperationKind,
    pub target: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct OperationFailedPayload {
    pub operation_id: String,
    pub kind: OperationKind,
    pub error: UiError,
}

#[derive(Debug, Clone, Serialize)]
pub struct BenchmarkCompletedPayload {
    pub operation_id: String,
    pub report: BenchmarkReport,
}

struct ActiveOperation {
    cancel: CancellationToken,
    last_progress: Option<OperationProgress>,
    summary: Option<OperationSummary>,
    error: Option<UiError>,
    active: bool,
}

pub struct AppState {
    operations: Mutex<HashMap<String, ActiveOperation>>,
    recent_activity: Mutex<Vec<OperationSummary>>,
    history_path: Mutex<Option<PathBuf>>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            operations: Mutex::new(HashMap::new()),
            recent_activity: Mutex::new(Vec::new()),
            history_path: Mutex::new(None),
        }
    }
}

impl AppState {
    fn record_history(&self, summary: OperationSummary) {
        let mut hist = self.recent_activity.lock().unwrap_or_else(|e| e.into_inner());
        hist.insert(0, summary);
        hist.truncate(25);
        if let Some(path) = self
            .history_path
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
        {
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            if let Ok(json) = serde_json::to_string_pretty(&*hist) {
                let _ = fs::write(path, json);
            }
        }
    }
}

fn detect_archive_format(path: &Path) -> Result<ArchiveFormat> {
    if let Ok(mut f) = File::open(path) {
        let mut magic = [0u8; 8];
        if f.read_exact(&mut magic).is_ok() {
            if &magic == b"FPKARCH\0" {
                return Ok(ArchiveFormat::Fpk);
            }
            if &magic[0..2] == b"PK" {
                return Ok(ArchiveFormat::Zip);
            }
        }
    }
    ArchiveFormat::detect_from_path(path).ok_or_else(|| FlashPackError::InvalidOption {
        reason: format!(
            "cannot recognize archive format for '{}' (supported: .zip, .fpk)",
            path.display()
        ),
    })
}

fn build_progress_emitter(app: AppHandle, state: Arc<AppState>, operation_id: String) -> ProgressCallback {
    Arc::new(move |prog: OperationProgress| {
        {
            let mut ops = state.operations.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(entry) = ops.get_mut(&operation_id) {
                entry.last_progress = Some(prog.clone());
            }
        }
        let _ = app.emit("operation_progress", prog);
    })
}

#[tauri::command]
fn get_app_info() -> AppInfo {
    let logical_cpus = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    AppInfo {
        name: "FlashPack".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        logical_cpus,
        default_chunk_size: DEFAULT_CHUNK_SIZE,
        supported_formats: vec!["zip".to_string(), "fpk".to_string()],
    }
}

#[tauri::command]
fn stat_paths(paths: Vec<String>) -> Vec<StagedPathMeta> {
    paths
        .into_iter()
        .map(|raw| {
            let p = PathBuf::from(&raw);
            let name = p
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(&raw)
                .to_string();
            let Ok(meta) = fs::symlink_metadata(&p) else {
                return StagedPathMeta {
                    path: raw,
                    name,
                    is_dir: false,
                    size_bytes: 0,
                    file_count: 0,
                    exists: false,
                };
            };
            if meta.is_file() {
                StagedPathMeta {
                    path: raw,
                    name,
                    is_dir: false,
                    size_bytes: meta.len(),
                    file_count: 1,
                    exists: true,
                }
            } else if meta.is_dir() {
                let mut total = 0u64;
                let mut count = 0usize;
                let mut stack = vec![p];
                while let Some(dir) = stack.pop() {
                    if let Ok(rd) = fs::read_dir(&dir) {
                        for item in rd.flatten() {
                            if let Ok(m) = item.metadata() {
                                if m.is_file() {
                                    total += m.len();
                                    count += 1;
                                } else if m.is_dir() {
                                    stack.push(item.path());
                                }
                            }
                        }
                    }
                }
                StagedPathMeta {
                    path: raw,
                    name,
                    is_dir: true,
                    size_bytes: total,
                    file_count: count,
                    exists: true,
                }
            } else {
                StagedPathMeta {
                    path: raw,
                    name,
                    is_dir: false,
                    size_bytes: 0,
                    file_count: 0,
                    exists: false,
                }
            }
        })
        .collect()
}

#[tauri::command]
async fn inspect_archive(
    path: String,
    limits: Option<SafetyLimits>,
) -> std::result::Result<ArchiveInspection, UiError> {
    tokio::task::spawn_blocking(move || {
        let p = PathBuf::from(&path);
        let lim = limits.unwrap_or_default();
        let fmt = detect_archive_format(&p)?;
        match fmt {
            ArchiveFormat::Zip => inspect_zip(&p, &lim),
            ArchiveFormat::Fpk => inspect_fpk(&p, &lim),
        }
    })
    .await
    .map_err(|e| UiError {
        code: "TASK_PANIC".to_string(),
        message: e.to_string(),
    })?
    .map_err(UiError::from)
}

#[tauri::command]
async fn create_archive(
    options: CreateArchiveRequest,
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> std::result::Result<String, UiError> {
    if options.sources.is_empty() {
        return Err(UiError {
            code: "INVALID_OPTION".to_string(),
            message: "Select at least one file or folder to archive.".to_string(),
        });
    }
    if options.output_path.trim().is_empty() {
        return Err(UiError {
            code: "INVALID_OPTION".to_string(),
            message: "Choose a destination output archive path.".to_string(),
        });
    }

    let op_id = Uuid::new_v4().to_string();
    let cancel = CancellationToken::new();
    {
        let mut ops = state.operations.lock().unwrap_or_else(|e| e.into_inner());
        ops.insert(
            op_id.clone(),
            ActiveOperation {
                cancel: cancel.clone(),
                last_progress: None,
                summary: None,
                error: None,
                active: true,
            },
        );
    }

    let _ = app.emit(
        "operation_started",
        OperationStartedPayload {
            operation_id: op_id.clone(),
            kind: OperationKind::Create,
            target: options.output_path.clone(),
        },
    );

    let state_arc = Arc::clone(&state);
    let op_id_ret = op_id.clone();
    let app_clone = app.clone();

    tokio::task::spawn_blocking(move || {
        let cb = build_progress_emitter(app_clone.clone(), Arc::clone(&state_arc), op_id.clone());
        let core_opts = CreateArchiveOptions {
            sources: options.sources.into_iter().map(PathBuf::from).collect(),
            output_path: PathBuf::from(&options.output_path),
            format: options.format,
            compression_level: options.compression_level,
            chunk_size: options.chunk_size,
            max_workers: options.max_workers,
        };
        let res = match core_opts.format {
            ArchiveFormat::Zip => create_zip(&core_opts, &op_id, Some(cb), &cancel),
            ArchiveFormat::Fpk => create_fpk(&core_opts, &op_id, Some(cb), &cancel),
        };

        let mut ops = state_arc.operations.lock().unwrap_or_else(|e| e.into_inner());
        match res {
            Ok(summary) => {
                if let Some(entry) = ops.get_mut(&op_id) {
                    entry.active = false;
                    entry.summary = Some(summary.clone());
                }
                drop(ops);
                state_arc.record_history(summary.clone());
                let _ = app_clone.emit("operation_completed", summary);
            }
            Err(err) => {
                let ui_err = UiError::from(err);
                if let Some(entry) = ops.get_mut(&op_id) {
                    entry.active = false;
                    entry.error = Some(ui_err.clone());
                }
                let _ = app_clone.emit(
                    "operation_failed",
                    OperationFailedPayload {
                        operation_id: op_id,
                        kind: OperationKind::Create,
                        error: ui_err,
                    },
                );
            }
        }
    });

    Ok(op_id_ret)
}

#[tauri::command]
async fn extract_archive(
    options: ExtractArchiveRequest,
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> std::result::Result<String, UiError> {
    let archive_path = PathBuf::from(&options.archive_path);
    let format = detect_archive_format(&archive_path).map_err(UiError::from)?;

    let op_id = Uuid::new_v4().to_string();
    let cancel = CancellationToken::new();
    {
        let mut ops = state.operations.lock().unwrap_or_else(|e| e.into_inner());
        ops.insert(
            op_id.clone(),
            ActiveOperation {
                cancel: cancel.clone(),
                last_progress: None,
                summary: None,
                error: None,
                active: true,
            },
        );
    }

    let _ = app.emit(
        "operation_started",
        OperationStartedPayload {
            operation_id: op_id.clone(),
            kind: OperationKind::Extract,
            target: options.destination_dir.clone(),
        },
    );

    let state_arc = Arc::clone(&state);
    let op_id_ret = op_id.clone();
    let app_clone = app.clone();

    tokio::task::spawn_blocking(move || {
        let cb = build_progress_emitter(app_clone.clone(), Arc::clone(&state_arc), op_id.clone());
        let core_opts = ExtractArchiveOptions {
            archive_path,
            destination_dir: PathBuf::from(&options.destination_dir),
            selected_entries: options.selected_entries,
            overwrite_policy: options.overwrite_policy,
            verify_integrity: options.verify_integrity,
            max_workers: options.max_workers,
            limits: options.limits,
        };
        let res = match format {
            ArchiveFormat::Zip => extract_zip(&core_opts, &op_id, Some(cb), &cancel),
            ArchiveFormat::Fpk => extract_fpk(&core_opts, &op_id, Some(cb), &cancel),
        };

        let mut ops = state_arc.operations.lock().unwrap_or_else(|e| e.into_inner());
        match res {
            Ok(summary) => {
                if let Some(entry) = ops.get_mut(&op_id) {
                    entry.active = false;
                    entry.summary = Some(summary.clone());
                }
                drop(ops);
                state_arc.record_history(summary.clone());
                let _ = app_clone.emit("operation_completed", summary);
            }
            Err(err) => {
                let ui_err = UiError::from(err);
                if let Some(entry) = ops.get_mut(&op_id) {
                    entry.active = false;
                    entry.error = Some(ui_err.clone());
                }
                let _ = app_clone.emit(
                    "operation_failed",
                    OperationFailedPayload {
                        operation_id: op_id,
                        kind: OperationKind::Extract,
                        error: ui_err,
                    },
                );
            }
        }
    });

    Ok(op_id_ret)
}

#[tauri::command]
async fn run_benchmark(
    workloads: Vec<WorkloadKind>,
    chunk_size: Option<usize>,
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> std::result::Result<String, UiError> {
    let selected = if workloads.is_empty() {
        WorkloadKind::all()
    } else {
        workloads
    };
    let op_id = Uuid::new_v4().to_string();
    let cancel = CancellationToken::new();
    {
        let mut ops = state.operations.lock().unwrap_or_else(|e| e.into_inner());
        ops.insert(
            op_id.clone(),
            ActiveOperation {
                cancel: cancel.clone(),
                last_progress: Some(OperationProgress {
                    operation_id: op_id.clone(),
                    phase: OperationPhase::Scanning,
                    files_completed: 0,
                    files_total: selected.len(),
                    bytes_processed: 0,
                    bytes_total: 0,
                    current_path: Some("Preparing deterministic fixtures...".to_string()),
                    elapsed_ms: 0,
                    throughput_mb_s: 0.0,
                }),
                summary: None,
                error: None,
                active: true,
            },
        );
    }

    let _ = app.emit(
        "operation_started",
        OperationStartedPayload {
            operation_id: op_id.clone(),
            kind: OperationKind::Benchmark,
            target: format!("{} workloads", selected.len()),
        },
    );

    let state_arc = Arc::clone(&state);
    let op_id_ret = op_id.clone();
    let app_clone = app.clone();

    tokio::task::spawn_blocking(move || {
        let res = run_benchmarks(&selected, chunk_size.unwrap_or(DEFAULT_CHUNK_SIZE), &cancel);
        let mut ops = state_arc.operations.lock().unwrap_or_else(|e| e.into_inner());
        match res {
            Ok(report) => {
                if let Some(entry) = ops.get_mut(&op_id) {
                    entry.active = false;
                }
                let _ = app_clone.emit(
                    "benchmark_completed",
                    BenchmarkCompletedPayload {
                        operation_id: op_id,
                        report,
                    },
                );
            }
            Err(err) => {
                let ui_err = UiError::from(err);
                if let Some(entry) = ops.get_mut(&op_id) {
                    entry.active = false;
                    entry.error = Some(ui_err.clone());
                }
                let _ = app_clone.emit(
                    "operation_failed",
                    OperationFailedPayload {
                        operation_id: op_id,
                        kind: OperationKind::Benchmark,
                        error: ui_err,
                    },
                );
            }
        }
    });

    Ok(op_id_ret)
}

#[tauri::command]
fn cancel_operation(operation_id: String, state: State<'_, Arc<AppState>>) -> bool {
    let ops = state.operations.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(entry) = ops.get(&operation_id) {
        entry.cancel.cancel();
        true
    } else {
        false
    }
}

#[tauri::command]
fn get_operation_status(
    operation_id: String,
    state: State<'_, Arc<AppState>>,
) -> Option<OperationStatusSnapshot> {
    let ops = state.operations.lock().unwrap_or_else(|e| e.into_inner());
    ops.get(&operation_id).map(|entry| OperationStatusSnapshot {
        operation_id,
        active: entry.active,
        last_progress: entry.last_progress.clone(),
        summary: entry.summary.clone(),
        error: entry.error.clone(),
    })
}

#[tauri::command]
fn get_recent_activity(state: State<'_, Arc<AppState>>) -> Vec<OperationSummary> {
    state
        .recent_activity
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

#[tauri::command]
fn clear_recent_activity(state: State<'_, Arc<AppState>>) {
    let mut hist = state.recent_activity.lock().unwrap_or_else(|e| e.into_inner());
    hist.clear();
    if let Some(path) = state
        .history_path
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
    {
        let _ = fs::write(path, "[]");
    }
}

#[tauri::command]
fn open_in_file_manager(path: String) -> std::result::Result<(), UiError> {
    let target = PathBuf::from(&path);
    if !target.exists() {
        return Err(UiError {
            code: "NOT_FOUND".to_string(),
            message: format!("Path '{}' does not exist", target.display()),
        });
    }

    #[cfg(target_os = "windows")]
    {
        if target.is_file() {
            std::process::Command::new("explorer")
                .arg("/select,")
                .arg(&target)
                .spawn()
                .map_err(|e| UiError {
                    code: "OPEN_FAILED".to_string(),
                    message: e.to_string(),
                })?;
        } else {
            std::process::Command::new("explorer")
                .arg(&target)
                .spawn()
                .map_err(|e| UiError {
                    code: "OPEN_FAILED".to_string(),
                    message: e.to_string(),
                })?;
        }
    }

    #[cfg(target_os = "macos")]
    {
        let mut cmd = std::process::Command::new("open");
        if target.is_file() {
            cmd.arg("-R");
        }
        cmd.arg(&target).spawn().map_err(|e| UiError {
            code: "OPEN_FAILED".to_string(),
            message: e.to_string(),
        })?;
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let dir = if target.is_file() {
            target.parent().unwrap_or(&target)
        } else {
            &target
        };
        std::process::Command::new("xdg-open")
            .arg(dir)
            .spawn()
            .map_err(|e| UiError {
                code: "OPEN_FAILED".to_string(),
                message: e.to_string(),
            })?;
    }

    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let state = Arc::new(AppState::default());

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Arc::clone(&state))
        .setup(move |app| {
            if let Ok(app_dir) = app.path().app_data_dir() {
                let history_file = app_dir.join("recent_activity.json");
                if let Ok(contents) = fs::read_to_string(&history_file) {
                    if let Ok(parsed) = serde_json::from_str::<Vec<OperationSummary>>(&contents) {
                        let mut hist = state.recent_activity.lock().unwrap_or_else(|e| e.into_inner());
                        *hist = parsed;
                    }
                }
                let mut hp = state.history_path.lock().unwrap_or_else(|e| e.into_inner());
                *hp = Some(history_file);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_app_info,
            stat_paths,
            inspect_archive,
            create_archive,
            extract_archive,
            run_benchmark,
            cancel_operation,
            get_operation_status,
            get_recent_activity,
            clear_recent_activity,
            open_in_file_manager,
        ])
        .run(tauri::generate_context!())
        .expect("error while running FlashPack desktop application");
}
