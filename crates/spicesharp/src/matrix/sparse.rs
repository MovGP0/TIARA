//! Sparse modified nodal equations, with separate structural and numeric data.
//! Row/column numbers are the original circuit indices throughout elimination.
use super::{C, Error, MatrixExecution, Pivoting};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};

mod order;
use order::Candidates;
mod local;
pub use local::{Layout, LocalSolverStats};

// Limit storage during both stamping and elimination. This counts the upper
// triangle as well as the active submatrix, excluding the right-hand side.
const MAX_ENTRIES: usize = 2_097_152;
type Row = BTreeMap<usize, C>;

/// Successful sparse solves recorded across a shared [`MatrixExecution`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SparseStats {
    pub solves: usize,
    /// Complete replays of a previously selected elimination order.
    pub reuses: usize,
    /// New structural coefficients introduced by elimination, summed over solves.
    pub fill_ins: usize,
}

#[derive(Default, Debug)]
pub(super) struct Cache {
    // Separate forward and transposed layouts. Never hold a lock while solving.
    plans: [Mutex<Option<Arc<Plan>>>; 2],
    solves: AtomicUsize,
    reuses: AtomicUsize,
    fill_ins: AtomicUsize,
}

#[derive(Debug)]
struct Plan {
    pattern: Vec<usize>,
    pivots: Vec<(usize, usize)>,
}

impl Cache {
    pub(super) fn stats(&self) -> SparseStats {
        SparseStats {
            solves: self.solves.load(Ordering::Relaxed),
            reuses: self.reuses.load(Ordering::Relaxed),
            fill_ins: self.fill_ins.load(Ordering::Relaxed),
        }
    }

    fn lookup(&self, matrix: &Sparse) -> Option<Arc<Plan>> {
        let saved = self.plans[usize::from(matrix.transposed)]
            .lock()
            .ok()?
            .clone()?;
        (saved.pivots.len() + 1 == matrix.rows.len()
            && matrix.pattern().eq(saved.pattern.iter().copied()))
        .then_some(saved)
    }
}

#[derive(Clone)]
pub(super) struct Sparse {
    rows: Vec<Row>,
    rhs: Vec<C>,
    entries: usize,
    transposed: bool,
    pub(super) local: Option<Arc<Layout>>,
}

impl Sparse {
    pub(super) fn new(size: usize) -> Self {
        Self {
            rows: vec![Row::new(); size],
            rhs: vec![C::ZERO; size],
            entries: 0,
            transposed: false,
            local: None,
        }
    }

    pub(super) fn add(&mut self, row: usize, col: usize, value: C) {
        if self.entries > MAX_ENTRIES || value == C::ZERO {
            return;
        }
        if col == self.rows.len() {
            self.rhs[row] += value;
        } else {
            let item = self.rows[row].entry(col).or_insert_with(|| {
                self.entries += 1;
                C::ZERO
            });
            *item += value;
            if *item == C::ZERO {
                self.rows[row].remove(&col);
                self.entries -= 1;
            }
        }
    }

    const fn check_size(&self) -> Result<(), Error> {
        if self.entries > MAX_ENTRIES {
            return Err(Error::SparseFill(MAX_ENTRIES));
        }
        Ok(())
    }

    pub(super) fn transpose(&mut self) -> Result<(), Error> {
        self.check_size()?;
        let mut rows = vec![Row::new(); self.rows.len()];
        for (i, source) in std::mem::take(&mut self.rows).into_iter().enumerate() {
            for (j, value) in source {
                rows[j].insert(i, value);
            }
        }
        self.rows = rows;
        self.rhs.fill(C::ZERO);
        self.transposed = true;
        Ok(())
    }

    // Zero is never stamped, so it unambiguously separates rows. This checks
    // the whole coefficient pattern, including cancellations, without hashing.
    fn pattern(&self) -> impl Iterator<Item = usize> + '_ {
        self.rows
            .iter()
            .flat_map(|row| row.keys().copied().chain([0]))
    }

    pub(super) fn solve(
        mut self,
        names: &[&str],
        pivoting: Pivoting,
        mode: Option<&MatrixExecution>,
    ) -> Result<Vec<C>, Error> {
        self.check_size()?;
        let cache = mode.map(MatrixExecution::sparse_cache);
        if let Some(layout) = self.local.take() {
            return layout.solve(self, names, pivoting, cache);
        }
        let saved = cache.and_then(|c| c.lookup(&self));
        let pattern = (cache.is_some() && saved.is_none()).then(|| self.pattern().collect());
        let index = usize::from(self.transposed);
        let mut system = System::new(self, &[])?;
        let columns = 1..system.columns.len();
        let reused = system.eliminate(names, pivoting, saved.as_deref(), columns, &mut None)?;
        let result = system.substitute()?;
        if let Some(cache) = cache {
            cache.solves.fetch_add(1, Ordering::Relaxed);
            cache.fill_ins.fetch_add(system.fill, Ordering::Relaxed);
            if reused {
                cache.reuses.fetch_add(1, Ordering::Relaxed);
            } else if let Ok(mut slot) = cache.plans[index].lock() {
                let pattern = match (pattern, saved) {
                    (Some(new), _) => new,
                    (_, Some(plan)) => plan.pattern.clone(),
                    _ => return Ok(result),
                };
                *slot = Some(Arc::new(Plan {
                    pattern,
                    pivots: system.upper.iter().map(|p| (p.row, p.column)).collect(),
                }));
            }
        }
        Ok(result)
    }
}

struct Pivot {
    row: usize,
    column: usize,
    diagonal: C,
    coefficients: Row,
    rhs: C,
}

struct System<'a> {
    matrix: Sparse,
    owners: &'a [usize],
    columns: Vec<BTreeSet<usize>>,
    upper: Vec<Pivot>,
    fill: usize,
}

impl<'a> System<'a> {
    fn new(matrix: Sparse, owners: &'a [usize]) -> Result<Self, Error> {
        let mut columns = vec![BTreeSet::new(); matrix.rows.len()];
        for (i, row) in matrix.rows.iter().enumerate() {
            for (&j, value) in row {
                if !value.is_finite() {
                    return Err(Error::NonFinite);
                }
                columns[j].insert(i);
            }
        }
        Ok(Self {
            matrix,
            owners,
            columns,
            upper: Vec::new(),
            fill: 0,
        })
    }

    fn select(&self, column: usize, name: &str, pivoting: Pivoting) -> Result<usize, Error> {
        let rows = &self.matrix.rows;
        // Prefer a diagonal in a numerical tie, then the original row order.
        let indices = &self.columns[column];
        let diagonal = indices.contains(&column).then_some(column);
        pivoting.select_rows(
            name,
            diagonal
                .into_iter()
                .chain(indices.iter().copied().filter(|&i| i != column))
                // A local Schur complement may update the pin equations,
                // but cannot borrow a pivot from them. Flat solves have
                // no owner table and every row is eligible.
                .filter(|&i| self.owners.is_empty() || self.owners[i] == self.owners[column]),
            |i| rows[i][&column].norm(),
            |i| {
                rows[i].values().try_fold(0_f64, |largest, value| {
                    let norm = value.norm();
                    if norm.is_finite() {
                        Ok(largest.max(norm))
                    } else {
                        Err(Error::NonFinite)
                    }
                })
            },
        )
    }

    fn eliminate(
        &mut self,
        names: &[&str],
        policy: Pivoting,
        plan: Option<&Plan>,
        columns: impl ExactSizeIterator<Item = usize>,
        workspace: &mut Option<Candidates>,
    ) -> Result<bool, Error> {
        let start = self.upper.len();
        let end = start + columns.len();
        if let Some(order) = plan {
            // Even a perfectly matching pattern can have a different pivot
            // after a change of frequency, conductance or Newton bias.
            for &(row, col) in &order.pivots {
                if self.select(col, names[col], policy) != Ok(row) {
                    break;
                }
                self.reduce(row, col, None)?;
            }
            if self.upper.len() == end {
                return Ok(true);
            }
        }
        // Only the active instance's columns can be selected. Reuse the
        // empty queue between instances instead of allocating N slots per cell.
        let queue = workspace.get_or_insert_with(|| Candidates::empty(self.columns.len()));
        for j in columns {
            queue.insert(self, j);
        }
        for pivot in &self.upper[start..] {
            queue.remove(pivot.column);
        }
        while self.upper.len() < end {
            let (row, column) = queue.next(self, names, policy)?;
            self.reduce(row, column, Some(queue))?;
        }
        Ok(false)
    }

    fn reduce(
        &mut self,
        row: usize,
        column: usize,
        mut queue: Option<&mut Candidates>,
    ) -> Result<(), Error> {
        let mut coefficients = std::mem::take(&mut self.matrix.rows[row]);
        let diagonal = coefficients.remove(&column).ok_or(Error::NonFinite)?;
        let rhs = self.matrix.rhs[row];
        for &j in coefficients.keys() {
            self.columns[j].remove(&row);
        }
        for i in std::mem::take(&mut self.columns[column]) {
            if i == row {
                continue;
            }
            let target = &mut self.matrix.rows[i];
            let entry = target.remove(&column).ok_or(Error::NonFinite)?;
            self.matrix.entries -= 1;
            let scale = entry.fdiv(diagonal);
            self.matrix.rhs[i] -= scale * rhs;
            for (&j, &v) in &coefficients {
                let before = target.get(&j).copied();
                let after = before.unwrap_or_default() - scale * v;
                if !after.is_finite() {
                    return Err(Error::NonFinite);
                }
                if after == C::ZERO {
                    if before.is_some() {
                        target.remove(&j);
                        self.columns[j].remove(&i);
                        self.matrix.entries -= 1;
                    }
                } else {
                    if before.is_none() {
                        if self.matrix.entries == MAX_ENTRIES {
                            return Err(Error::SparseFill(MAX_ENTRIES));
                        }
                        self.matrix.entries += 1;
                        self.fill += 1;
                        self.columns[j].insert(i);
                    }
                    target.insert(j, after);
                }
            }
            if let Some(q) = &mut queue {
                q.refresh(self, i);
            }
        }
        if let Some(q) = queue {
            q.refresh(self, row);
            for &j in coefficients.keys() {
                q.refresh(self, j);
            }
        }
        self.upper.push(Pivot {
            row,
            column,
            diagonal,
            coefficients,
            rhs,
        });
        Ok(())
    }

    fn substitute(&self) -> Result<Vec<C>, Error> {
        let mut x = vec![C::ZERO; self.matrix.rows.len()];
        for pivot in self.upper.iter().rev() {
            let mut rhs = pivot.rhs;
            for (&j, &coefficient) in &pivot.coefficients {
                rhs -= coefficient * x[j];
            }
            x[pivot.column] = rhs.fdiv(pivot.diagonal);
            if !x[pivot.column].is_finite() {
                return Err(Error::NonFinite);
            }
        }
        Ok(x)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_stamping_and_fill_enforce_the_entry_budget() -> Result<(), Error> {
        let mut matrix = Sparse::new(4);
        for (i, j) in [(1, 1), (1, 2), (1, 3), (2, 1)] {
            matrix.add(i, j, C::ONE);
        }
        // Simulate the rest of the budget being occupied by unrelated rows.
        matrix.entries = MAX_ENTRIES;
        let mut system = System::new(matrix.clone(), &[])?;
        // Dropping (2,1) frees one slot but elimination needs two new slots.
        assert_eq!(
            system.reduce(1, 1, None),
            Err(Error::SparseFill(MAX_ENTRIES))
        );
        matrix.add(2, 2, C::ONE);
        assert_eq!(matrix.check_size(), Err(Error::SparseFill(MAX_ENTRIES)));
        Ok(())
    }
}
