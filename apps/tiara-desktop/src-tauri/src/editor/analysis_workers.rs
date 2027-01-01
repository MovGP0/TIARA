//! One worker budget per foreground analysis, captured when a run starts.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};

use tiara_core::analysis_options::PerformanceOptions;
use tiara_simulation::parallel;

#[derive(Debug)]
pub struct Workers {
    pub(crate) preference: u16,
    pub(crate) matrix_compilation: bool,
    active: Weak<Run>,
}

impl Default for Workers {
    fn default() -> Self {
        Self {
            preference: PerformanceOptions::MAX_THREADS,
            matrix_compilation: true,
            active: Weak::new(),
        }
    }
}

#[derive(Debug)]
pub struct Run {
    id: Option<String>,
    preference: u16,
    matrix_compilation: bool,
    cancelled: Arc<AtomicBool>,
}

impl Workers {
    pub(crate) fn begin(&mut self, id: Option<String>) -> Result<Arc<Run>, String> {
        if id
            .as_ref()
            .is_some_and(|id| id.trim().is_empty() || id.len() > 128)
        {
            return Err("Invalid analysis run ID.".into());
        }
        if self.active.upgrade().is_some() {
            return Err("An analysis is already running.".into());
        }
        let run = Arc::new(Run {
            id,
            preference: self.preference,
            matrix_compilation: self.matrix_compilation,
            cancelled: Arc::default(),
        });
        self.active = Arc::downgrade(&run);
        Ok(run)
    }

    pub(crate) fn cancel(&self, id: &str) -> bool {
        self.active.upgrade().is_some_and(|run| {
            run.id.as_deref() == Some(id) && !run.cancelled.swap(true, Ordering::AcqRel)
        })
    }
}

impl Run {
    pub(crate) fn check(&self) -> Result<(), String> {
        if self.cancelled.load(Ordering::Acquire) {
            Err(parallel::Cancelled.into())
        } else {
            Ok(())
        }
    }

    pub(crate) fn execute<R>(
        &self,
        sweep: bool,
        solve: impl FnOnce() -> Result<R, String>,
    ) -> Result<(R, parallel::MatrixExecution), String> {
        self.check()?;
        let count = if sweep { budget(self.preference) } else { 1 };
        self.check()?;
        // A batch shares cancellation and preferences, never plans or solve counts.
        let matrix = parallel::MatrixExecution::new(self.matrix_compilation);
        let result = parallel::with_solver(count, &self.cancelled, &matrix, solve);
        self.check()?;
        Ok((result?, matrix))
    }
}

pub fn matrix_route(matrix: &parallel::MatrixExecution, external: bool) -> &'static str {
    if external {
        "Matrix compilation unavailable for the external simulator"
    } else if matrix.solves() == 0 {
        "Matrix compilation unavailable for this solver"
    } else if matrix.compiled() {
        "Compiled matrix operations"
    } else {
        "Direct matrix operations"
    }
}

/// Dynamic samples on the blocking worker, before starting the sweep, so
/// this solve's own CPU demand cannot feed back into its worker count.
pub fn budget(preference: u16) -> usize {
    let available = crate::analysis_options::available_threads();
    let usage = if preference == PerformanceOptions::DYNAMIC_THREADS && available > 1 {
        let Ok(mut system) = sysinfo::System::new() else {
            // Without a load sample, retain only the current worker.
            return 1;
        };
        system.refresh_cpu_usage();
        std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
        system.refresh_cpu_usage();
        system.global_cpu_usage()
    } else {
        0.0
    };
    resolve(preference, available, usage)
}

fn resolve(preference: u16, available: u16, usage: f32) -> usize {
    let available = available.max(1);
    let workers = match preference {
        PerformanceOptions::MAX_THREADS => available,
        PerformanceOptions::DYNAMIC_THREADS => {
            if !usage.is_finite() {
                return 1;
            }
            let idle = (100.0 - usage.clamp(0.0, 100.0)) / 100.0;
            // Count whole idle CPUs only, retaining the current worker under load.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let slots = (idle * f32::from(available)) as u16;
            slots.max(1)
        }
        fixed => fixed.min(available),
    };
    usize::from(workers)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analysis_threads_respect_capacity_and_background_pressure() {
        let dynamic = PerformanceOptions::DYNAMIC_THREADS;
        assert_eq!(resolve(0, 8, 90.0), 8);
        assert_eq!(resolve(3, 8, 90.0), 3);
        assert_eq!(resolve(12, 8, 0.0), 8);
        for (usage, expected) in [
            (0., 8),
            (25., 6),
            (50., 4),
            (70., 2),
            (100., 1),
            (f32::NAN, 1),
        ] {
            assert_eq!(resolve(dynamic, 8, usage), expected);
        }
        assert_eq!(resolve(dynamic, 1, 100.), 1);
    }

    #[test]
    fn analysis_threads_cancel_only_the_matching_unpublished_run() -> Result<(), String> {
        let mut workers = Workers::default();
        assert!(workers.begin(Some(" ".into())).is_err());
        let run = workers.begin(Some("first".into()))?;
        assert!(workers.begin(None).is_err());
        assert!(!workers.cancel("other"));
        let result = run.execute(true, || {
            assert!(workers.cancel("first"));
            assert!(parallel::cancelled());
            Ok(123)
        });
        assert_eq!(result.err().as_deref(), Some("Analysis cancelled."));
        assert!(!workers.cancel("first"));
        drop(run);
        let retry = workers.begin(Some("retry".into()))?;
        assert!(!workers.cancel("first"));
        assert_eq!(retry.execute(true, || Ok(42))?.0, 42);
        Ok(())
    }

    #[test]
    fn matrix_option_is_captured_at_start_and_unused_solvers_are_identified() -> Result<(), String>
    {
        let mut workers = Workers::default();
        let run = workers.begin(None)?;
        workers.matrix_compilation = false;
        let ((), matrix) = run.execute(false, || Ok(()))?;
        assert!(matrix.compiled());
        assert_eq!(
            matrix_route(&matrix, false),
            "Matrix compilation unavailable for this solver"
        );
        assert_eq!(
            matrix_route(&matrix, true),
            "Matrix compilation unavailable for the external simulator"
        );
        drop(run);
        let ((), next) = workers.begin(None)?.execute(false, || Ok(()))?;
        assert!(!next.compiled());
        Ok(())
    }
}
