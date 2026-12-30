//! Nested Schur complements in one sparse arena. Each instance owns a
//! disjoint block of unknowns and its own forward and adjoint orders.
//! Reducing a child updates the parent's pin rows and RHS in place. Reverse
//! substitution then visits the root first and restores all private values.
use super::{
    Arc, AtomicUsize, BTreeMap, C, Cache, Error, Mutex, Ordering, Pivoting, Plan, Sparse, System,
};
use std::borrow::Cow;

/// Work in nonempty local blocks, excluding the root. Counters accumulate
/// across successful solves of this circuit, including noise adjoints.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LocalSolverStats {
    /// Number of individual subcircuit factorizations.
    pub factorizations: usize,
    /// Factorizations that reused every pivot in the instance's order.
    pub reuses: usize,
}

impl crate::Circuit<'_> {
    /// Per-instance factorization totals for [`crate::Expanded::circuit_with_local_solvers`].
    #[must_use]
    pub fn local_solver_stats(&self) -> LocalSolverStats {
        self.local
            .as_ref()
            .map_or_else(LocalSolverStats::default, |layout| LocalSolverStats {
                factorizations: layout.factorizations.load(Ordering::Relaxed),
                reuses: layout.reuses.load(Ordering::Relaxed),
            })
    }
}

#[derive(Debug)]
struct Block {
    path: Arc<str>,
    plans: [Mutex<Option<Arc<Plan>>>; 2],
}

#[derive(Debug, Clone)]
struct Partition {
    owners: Vec<usize>,
    columns: Vec<Vec<usize>>,
}

#[derive(Debug)]
pub struct Layout {
    paths: BTreeMap<Arc<str>, usize>,
    blocks: Vec<Block>,
    base: Partition,
    factorizations: AtomicUsize,
    reuses: AtomicUsize,
}

impl Layout {
    pub(crate) fn new<'a>(paths: impl Iterator<Item = &'a str>, labels: &[&str]) -> Self {
        let blocks: Vec<_> = paths
            .chain([""])
            .map(|path| Block {
                path: Arc::from(path),
                plans: [Mutex::default(), Mutex::default()],
            })
            .collect();
        let paths = blocks
            .iter()
            .enumerate()
            .map(|(i, b)| (Arc::clone(&b.path), i))
            .collect();
        let mut base = Partition {
            owners: vec![blocks.len() - 1], // ground has no equation
            columns: vec![Vec::new(); blocks.len()],
        };
        base.extend(&paths, &labels[1..]);
        Self {
            paths,
            blocks,
            base,
            factorizations: AtomicUsize::new(0),
            reuses: AtomicUsize::new(0),
        }
    }

    pub(super) fn solve(
        &self,
        matrix: Sparse,
        names: &[&str],
        policy: Pivoting,
        cache: Option<&Cache>,
    ) -> Result<Vec<C>, Error> {
        // Holds, stiff companion branches and resistance overrides can
        // append rows. They belong to the device which supplied the label.
        let mut partition = Cow::Borrowed(&self.base);
        let extra = &names[self.base.owners.len()..];
        if !extra.is_empty() {
            partition.to_mut().extend(&self.paths, extra);
        }
        let direction = usize::from(matrix.transposed);
        let mut system = System::new(matrix, &partition.owners)?;
        let mut workspace = None;
        let mut updates = Vec::new();
        let mut stats = LocalSolverStats::default();
        for (block, columns) in self.blocks.iter().zip(&partition.columns) {
            if columns.is_empty() {
                continue;
            }
            // The row indices distinguish different temporary branch
            // layouts even when all their coefficient positions coincide.
            let pattern = || {
                columns.iter().flat_map(|&i| {
                    std::iter::once(i)
                        .chain(system.matrix.rows[i].keys().copied())
                        .chain([0])
                })
            };
            let slot = &block.plans[direction];
            let saved = slot
                .lock()
                .ok()
                .and_then(|p| p.clone())
                .filter(|p| pattern().eq(p.pattern.iter().copied()));
            let shape = saved.as_ref().map_or_else(
                || Cow::Owned(pattern().collect::<Vec<_>>()),
                |plan| Cow::Borrowed(plan.pattern.as_slice()),
            );
            let start = system.upper.len();
            let reused = system
                .eliminate(
                    names,
                    policy,
                    saved.as_deref(),
                    columns.iter().copied(),
                    &mut workspace,
                )
                .map_err(|error| match error {
                    Error::Singular(_) if !block.path.is_empty() => {
                        Error::NoEquivalent(block.path.to_string())
                    }
                    other => other,
                })?;
            if !block.path.is_empty() {
                stats.factorizations += 1;
                stats.reuses += usize::from(reused);
            }
            if !reused {
                let pattern = shape.into_owned();
                let pivots = system.upper[start..]
                    .iter()
                    .map(|p| (p.row, p.column))
                    .collect();
                updates.push((slot, Arc::new(Plan { pattern, pivots })));
            }
        }
        let result = system.substitute()?;
        // Never publish partial orders from failed Newton steps.
        self.factorizations
            .fetch_add(stats.factorizations, Ordering::Relaxed);
        self.reuses.fetch_add(stats.reuses, Ordering::Relaxed);
        if let Some(cache) = cache {
            cache.solves.fetch_add(1, Ordering::Relaxed);
            cache.fill_ins.fetch_add(system.fill, Ordering::Relaxed);
            if updates.is_empty() {
                cache.reuses.fetch_add(1, Ordering::Relaxed);
            }
        }
        for (slot, plan) in updates {
            if let Ok(mut entry) = slot.lock() {
                *entry = Some(plan);
            }
        }
        Ok(result)
    }
}

impl Partition {
    fn extend(&mut self, paths: &BTreeMap<Arc<str>, usize>, labels: &[&str]) {
        for &label in labels {
            // Expansion escapes every literal slash in a name and resolves
            // pin aliases to the ancestor's name. Only a complete path
            // segment can select a block. Unselected children share it.
            let mut scope = label;
            let owner = loop {
                let Some((parent, _)) = scope.rsplit_once('/') else {
                    break self.columns.len() - 1;
                };
                if let Some(&index) = paths.get(parent) {
                    break index;
                }
                scope = parent;
            };
            self.columns[owner].push(self.owners.len());
            self.owners.push(owner);
        }
    }
}
