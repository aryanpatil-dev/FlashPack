use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::{OperationPhase, OperationProgress};

pub type ProgressCallback = Arc<dyn Fn(OperationProgress) + Send + Sync>;

pub struct ThrottledProgress {
    operation_id: String,
    started_at: Instant,
    min_interval: Duration,
    last_emit: Mutex<Option<(Instant, OperationPhase)>>,
    callback: Option<ProgressCallback>,
}

impl ThrottledProgress {
    pub fn new(
        operation_id: impl Into<String>,
        min_interval: Duration,
        callback: Option<ProgressCallback>,
    ) -> Self {
        Self {
            operation_id: operation_id.into(),
            started_at: Instant::now(),
            min_interval,
            last_emit: Mutex::new(None),
            callback,
        }
    }

    pub fn elapsed_ms(&self) -> u64 {
        self.started_at.elapsed().as_millis() as u64
    }

    pub fn emit(
        &self,
        phase: OperationPhase,
        files_completed: usize,
        files_total: usize,
        bytes_processed: u64,
        bytes_total: u64,
        current_path: Option<String>,
        force: bool,
    ) {
        let Some(cb) = &self.callback else {
            return;
        };

        let now = Instant::now();
        {
            let mut guard = self.last_emit.lock().unwrap_or_else(|e| e.into_inner());
            if !force {
                if let Some((prev_time, prev_phase)) = *guard {
                    if prev_phase == phase && now.duration_since(prev_time) < self.min_interval {
                        return;
                    }
                }
            }
            *guard = Some((now, phase));
        }

        let elapsed_ms = self.elapsed_ms();
        let throughput_mb_s = if elapsed_ms > 0 {
            (bytes_processed as f64 / (1024.0 * 1024.0)) / (elapsed_ms as f64 / 1000.0)
        } else {
            0.0
        };

        cb(OperationProgress {
            operation_id: self.operation_id.clone(),
            phase,
            files_completed,
            files_total,
            bytes_processed,
            bytes_total,
            current_path,
            elapsed_ms,
            throughput_mb_s,
        });
    }
}
