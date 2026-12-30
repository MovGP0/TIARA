//! Compile the nonzero part of each pivot row into a sequence of updates.
//! Programs contain column addresses only. Every solve reads its own values.

use super::C;
use std::borrow::Cow;
use std::ops::Range;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

/// Per-analysis matrix policy and shared elimination program.
///
/// Clones share a bounded cache across sweep workers. Each solve owns its
/// coefficients and right-hand side and checks every cached pivot again.
#[derive(Clone, Debug)]
pub struct MatrixExecution(Arc<Execution>);

#[derive(Debug)]
struct Execution {
    solves: AtomicUsize,
    program: Option<OnceLock<Program>>,
    sparse: OnceLock<super::sparse::Cache>,
}

impl MatrixExecution {
    /// Enable or disable compiled updates for dense rows. Sparse systems
    /// reuse structural ordering in either mode.
    #[must_use]
    pub fn new(enabled: bool) -> Self {
        Self(Arc::new(Execution {
            solves: AtomicUsize::new(0),
            program: enabled.then(OnceLock::new),
            sparse: OnceLock::new(),
        }))
    }

    /// Whether compilation was requested for this analysis.
    #[must_use]
    pub fn compiled(&self) -> bool {
        self.0.program.is_some()
    }

    /// Successful matrix solves across the workers sharing this policy.
    #[must_use]
    pub fn solves(&self) -> usize {
        self.0.solves.load(Ordering::Relaxed)
    }

    pub(super) fn record_solve(&self) {
        self.0.solves.fetch_add(1, Ordering::Relaxed);
    }

    /// Sparse factorization counters across workers sharing this policy.
    #[must_use]
    pub fn sparse_stats(&self) -> super::SparseStats {
        self.0
            .sparse
            .get()
            .map_or_else(super::SparseStats::default, super::sparse::Cache::stats)
    }

    pub(super) fn sparse_cache(&self) -> &super::sparse::Cache {
        self.0.sparse.get_or_init(super::sparse::Cache::default)
    }

    pub(super) fn program(&self, size: usize) -> Option<&Program> {
        let cache = self.0.program.as_ref()?;
        Some(cache.get_or_init(|| Program((0..size).map(|_| OnceLock::new()).collect())))
    }
}

impl crate::Circuit<'_> {
    /// Apply a run's matrix execution policy to this circuit, including its
    /// operating points, transient steps, AC responses and noise adjoints.
    #[must_use]
    pub fn with_matrix_execution(mut self, execution: MatrixExecution) -> Self {
        self.matrix_execution = Some(execution);
        self
    }
}

#[derive(Debug)]
pub(super) struct Program(Box<[OnceLock<Row>]>);

impl Program {
    pub(super) fn row(&self, k: usize, row: &[C], size: usize) -> Cow<'_, Row> {
        // Storage constraints can add branch equations. Changed pivots,
        // device states and fill-in can also change the sparsity pattern.
        // Keep only the first shape and compile exceptions locally.
        if size == self.0.len() {
            let cached = self.0[k].get_or_init(|| Row::compile(k, row, size));
            if cached.covers(k, row, size) {
                return Cow::Borrowed(cached);
            }
        }
        Cow::Owned(Row::compile(k, row, size))
    }
}

#[derive(Debug, Clone)]
pub(super) struct Row(Vec<Range<usize>>);

impl Row {
    fn compile(k: usize, row: &[C], size: usize) -> Self {
        let mut runs = Vec::new();
        let mut column = k + 1;
        while column < size {
            if row[column] == C::ZERO {
                column += 1;
                continue;
            }
            let start = column;
            column += 1;
            while column < size && row[column] != C::ZERO {
                column += 1;
            }
            runs.push(start..column);
        }
        Self(runs)
    }

    fn covers(&self, k: usize, row: &[C], size: usize) -> bool {
        let mut start = k + 1;
        for run in &self.0 {
            if row[start..run.start].iter().any(|&v| v != C::ZERO) {
                return false;
            }
            start = run.end;
        }
        row[start..size].iter().all(|&v| v == C::ZERO)
    }

    pub(super) fn eliminate(&self, pivot: &[C], next: &mut [C], scale: C) {
        for run in &self.0 {
            let coefficients = &pivot[run.clone()];
            for (value, coefficient) in next[run.clone()].iter_mut().zip(coefficients) {
                *value -= scale * coefficient;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plans_reuse_layouts_but_never_omit_new_coefficients() -> Result<(), &'static str> {
        let mode = MatrixExecution::new(true);
        let plan = mode.program(7).ok_or("missing program")?;
        let mut row = [C::ZERO; 8];
        row[2] = C::ONE;
        row[3] = C::ONE;
        row[6] = C::ONE;
        assert_eq!(plan.row(1, &row, 7).0, [2..4, 6..7]);
        row[3] = C::new(3., -2.);
        row[7] = C::ONE;
        assert!(matches!(plan.row(1, &row, 7), Cow::Borrowed(_)));
        row[4] = C::ONE;
        assert!(matches!(plan.row(1, &row, 7), Cow::Owned(_)));
        assert_eq!(plan.row(1, &row, 7).0, [2..5, 6..7]);
        assert!(matches!(plan.row(1, &row, 6), Cow::Owned(_)));
        assert!(MatrixExecution::new(false).program(7).is_none());
        Ok(())
    }
}
