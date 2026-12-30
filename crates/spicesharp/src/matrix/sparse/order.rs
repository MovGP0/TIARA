//! Dynamic Markowitz ordering. Recompute only counts touched by the last
//! elimination. No full square adjacency graph or dense permutation is built.
use super::{BTreeSet, Error, Pivoting, System};

// Estimated fill, column degree, original index for deterministic ties.
type Rank = (u64, usize, usize);

pub(super) struct Candidates {
    ranks: Vec<Option<Rank>>,
    ready: BTreeSet<Rank>,
}

impl Candidates {
    pub(super) fn new(system: &System) -> Self {
        let size = system.columns.len();
        let mut candidates = Self {
            ranks: vec![None; size],
            ready: BTreeSet::new(),
        };
        for j in 1..size {
            candidates.insert(system, j);
        }
        for pivot in &system.upper {
            candidates.remove(pivot.column);
        }
        candidates
    }

    fn insert(&mut self, system: &System, j: usize) {
        let degree = system.columns[j].len();
        let row = &system.matrix.rows[j];
        // For a diagonal, (row count - 1) * (column count - 1) bounds
        // new entries. With no diagonal, use the column degree as an
        // estimate and choose the actual row by numerical pivoting.
        let width = if row.contains_key(&j) {
            row.len()
        } else {
            degree
        };
        let product = (width.saturating_sub(1) as u64) * (degree.saturating_sub(1) as u64);
        let rank = (product, degree, j);
        self.ranks[j] = Some(rank);
        self.ready.insert(rank);
    }

    fn remove(&mut self, j: usize) -> bool {
        if let Some(rank) = self.ranks[j].take() {
            self.ready.remove(&rank);
            true
        } else {
            false
        }
    }

    pub(super) fn refresh(&mut self, system: &System, j: usize) {
        if self.remove(j) {
            self.insert(system, j);
        }
    }

    pub(super) fn next(
        &mut self,
        system: &System,
        names: &[&str],
        policy: Pivoting,
    ) -> Result<(usize, usize), Error> {
        while let Some((_, _, j)) = self.ready.pop_first() {
            match system.select(j, names[j], policy) {
                Ok(row) => {
                    self.ranks[j] = None;
                    return Ok((row, j));
                }
                // A later Schur update may strengthen this column. Leave
                // its rank in place so refresh will reconsider it then.
                Err(Error::Pivot(_)) => {}
                Err(error) => return Err(error),
            }
        }
        // A weak column may have been deferred on an earlier call. Recover
        // its diagnostic even if no subsequent update touched that column.
        let j = self
            .ranks
            .iter()
            .position(Option::is_some)
            .ok_or_else(|| Error::Singular("sparse matrix".into()))?;
        system.select(j, names[j], policy).map(|row| (row, j))
    }
}
