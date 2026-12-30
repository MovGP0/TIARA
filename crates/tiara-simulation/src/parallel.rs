//! Bounded, ordered evaluation of independent points within one analysis.
//! Unconfigured callers (including live instruments) retain serial behavior.

use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

pub use tiara_spice::MatrixExecution;

#[derive(Clone)]
struct Context {
    limit: usize,
    cancel: Arc<AtomicBool>,
    matrix: Option<MatrixExecution>,
}

thread_local! {
    static CURRENT: RefCell<Option<Context>> = const { RefCell::new(None) };
}

struct Restore(Option<Context>);

impl Drop for Restore {
    fn drop(&mut self) {
        CURRENT.set(self.0.take());
    }
}

fn with_context<R>(context: Context, run: impl FnOnce() -> R) -> R {
    let _restore = Restore(CURRENT.replace(Some(context)));
    run()
}

fn current_matrix() -> Option<MatrixExecution> {
    CURRENT.with_borrow(|slot| slot.as_ref().and_then(|context| context.matrix.clone()))
}

/// Run a synchronous analysis with a worker budget including the calling thread.
///
/// Preserve the enclosing analysis's matrix selection. Worker callbacks inherit
/// the cancellation signal but only one slot, so nested solves cannot multiply it.
pub fn with_workers<R>(limit: usize, cancel: &Arc<AtomicBool>, run: impl FnOnce() -> R) -> R {
    with_context(
        Context {
            limit: limit.max(1),
            cancel: Arc::clone(cancel),
            matrix: current_matrix(),
        },
        run,
    )
}

/// Share one matrix execution mode and solve counter across this analysis and
/// its workers. The previous settings are restored even when the callback unwinds.
pub fn with_solver<R>(
    limit: usize,
    cancel: &Arc<AtomicBool>,
    matrix: &MatrixExecution,
    run: impl FnOnce() -> R,
) -> R {
    with_context(
        Context {
            limit: limit.max(1),
            cancel: Arc::clone(cancel),
            matrix: Some(matrix.clone()),
        },
        run,
    )
}

/// All adapters bind their circuits here so the solver's default remains
/// untouched for callers outside a configured analysis.
pub(crate) fn circuit<'a>(
    parts: impl IntoIterator<Item = (&'a str, &'a str, &'a str, tiara_spice::Element<'a>)>,
) -> Result<tiara_spice::Circuit<'a>, tiara_spice::Error> {
    let circuit = tiara_spice::Circuit::new(parts)?;
    let Some(matrix) = current_matrix() else {
        return Ok(circuit);
    };
    Ok(circuit.with_matrix_execution(matrix))
}

/// The active analysis was stopped before it could publish a complete table.
#[derive(Debug, PartialEq, Eq)]
pub struct Cancelled;

impl From<Cancelled> for String {
    fn from(_: Cancelled) -> Self {
        "Analysis cancelled.".into()
    }
}

impl From<Cancelled> for crate::dc_solver::Error {
    fn from(_: Cancelled) -> Self {
        Self::Cancelled
    }
}

/// Check between cases, and before falling back to an external process.
#[must_use]
pub fn cancelled() -> bool {
    CURRENT.with_borrow(|current| {
        current
            .as_ref()
            .is_some_and(|c| c.cancel.load(Ordering::Acquire))
    })
}

pub(crate) fn map_ordered<R, E>(
    points: &[f64],
    solve: impl Fn(f64) -> Result<R, E> + Sync,
) -> Result<Vec<R>, E>
where
    R: Send,
    E: Send + From<Cancelled>,
{
    map_with(points, || (), |(), point| solve(point))
}

/// Each worker owns its scratch state. Join in grid order, so the first
/// failing point and the table layout are independent of thread scheduling.
pub(crate) fn map_with<S, R, E>(
    points: &[f64],
    init: impl Fn() -> S + Sync,
    solve: impl Fn(&mut S, f64) -> Result<R, E> + Sync,
) -> Result<Vec<R>, E>
where
    R: Send,
    E: Send + From<Cancelled>,
{
    let context = CURRENT.with_borrow(Clone::clone);
    let evaluate = |slice: &[f64]| {
        let mut state = init();
        slice
            .iter()
            .map(|&point| {
                if cancelled() {
                    return Err(Cancelled.into());
                }
                solve(&mut state, point)
            })
            .collect::<Result<Vec<_>, E>>()
    };
    let Some(context) = context else {
        return evaluate(points);
    };
    if cancelled() {
        return Err(Cancelled.into());
    }
    let count = context.limit.min(points.len());
    let result = if count < 2 {
        evaluate(points)
    } else {
        let chunk = |i: usize| {
            let start = |n: usize| (points.len() / count) * n + n.min(points.len() % count);
            with_context(
                Context {
                    limit: 1,
                    ..context.clone()
                },
                || evaluate(&points[start(i)..start(i + 1)]),
            )
        };
        thread::scope(|scope| {
            let mut workers = Vec::with_capacity(count - 1);
            for i in 1..count {
                if cancelled() {
                    return Err(Cancelled.into());
                }
                // If the OS cannot provide another thread, evaluate its
                // assigned range on the caller after the first range.
                let job = &chunk;
                workers.push(
                    thread::Builder::new()
                        .spawn_scoped(scope, move || job(i))
                        .ok(),
                );
            }
            let mut output = chunk(0)?;
            output.reserve(points.len() - output.len());
            for (i, worker) in workers.into_iter().enumerate() {
                let rows = worker.map_or_else(
                    || chunk(i + 1),
                    |handle| {
                        handle
                            .join()
                            .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
                    },
                );
                output.extend(rows?);
            }
            Ok(output)
        })
    };
    if cancelled() {
        Err(Cancelled.into())
    } else {
        result
    }
}

#[cfg(test)]
mod tests;
