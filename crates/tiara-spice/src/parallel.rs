//! Circuit-local scheduling. Workers see immutable circuit data and disjoint
//! trial state. Results, including failures, are consumed in declaration order.
use crate::{
    Circuit, Complex64 as C, Device, Error,
    matrix::{Matrix, StampTarget},
};
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};

const MAX_WORKERS: usize = 64;
// Bound pending contributions even for a circuit with many devices per net.
const WINDOW: usize = 2048;

#[derive(Debug, Default)]
pub struct Groups<'a> {
    names: BTreeSet<String>,
    membership: BTreeMap<&'a str, usize>,
    workers: Vec<usize>,
    pool: Option<rayon::ThreadPool>,
}

impl<'a> Circuit<'a> {
    /// Schedule a named group of components on a circuit-local worker pool.
    ///
    /// The group can contain nonadjacent devices, including qualified names
    /// from [`crate::Expanded::components`]. The worker count is an upper
    /// bound on simultaneous jobs. One selects serial execution. All groups
    /// share a single pool sized for the largest group budget. Matrix additions
    /// always follow the original circuit order.
    ///
    /// # Errors
    /// Rejects empty or repeated group names, missing or overlapping members,
    /// empty groups, worker counts outside 1..=64 and thread creation failures.
    pub fn with_parallel_group<'s>(
        mut self,
        name: &str,
        members: impl IntoIterator<Item = &'s str>,
        workers: usize,
    ) -> Result<Self, Error> {
        if name.trim().is_empty() {
            return Err(Error::EmptyName);
        }
        let groups = &mut self.groups;
        let devices: BTreeSet<_> = self.devices.iter().map(|d| d.name).collect();
        if devices.contains(name) || !groups.names.insert(name.to_owned()) {
            return Err(Error::Duplicate(name.to_owned()));
        }
        if !(1..=MAX_WORKERS).contains(&workers) {
            return Err(Error::InvalidValue(format!("{name} worker count")));
        }
        let id = groups.workers.len();
        let mut count = 0;
        for member in members {
            let &device = devices
                .get(member)
                .ok_or_else(|| Error::Unknown(member.into()))?;
            if groups.membership.insert(device, id).is_some() {
                return Err(Error::Duplicate(member.into()));
            }
            count += 1;
        }
        if count == 0 {
            return Err(Error::InvalidValue(format!("empty component group {name}")));
        }
        let limit = workers.min(count);
        if limit
            > groups
                .pool
                .as_ref()
                .map_or(1, rayon::ThreadPool::current_num_threads)
        {
            groups.pool = Some(
                rayon::ThreadPoolBuilder::new()
                    .num_threads(limit)
                    .thread_name(|i| format!("tiara-spice-{i}"))
                    .build()
                    .map_err(|e| Error::InvalidValue(format!("{name} worker pool ({e})")))?,
            );
        }
        groups.workers.push(limit);
        Ok(self)
    }

    pub(crate) fn load_devices(
        &self,
        matrix: &mut Matrix,
        stamp: impl Fn(&mut dyn StampTarget, &Device<'a>) -> Result<(), Error> + Sync,
    ) -> Result<(), Error> {
        if self.groups.pool.is_none() {
            for d in &self.devices {
                stamp(matrix, d)?;
            }
            return Ok(());
        }
        self.groups.evaluate(
            self.devices.iter().map(|d| (d.name, d)),
            |d| {
                let mut updates = Updates::default();
                stamp(&mut updates, d)?;
                Ok(updates)
            },
            |_, updates| updates.apply(matrix),
        )
    }
}

impl Groups<'_> {
    // Keep the last unconverged device, as in the serial Newton iteration.
    pub fn converge<'a, T: Send>(
        &self,
        items: impl IntoIterator<Item = (&'a str, T)>,
        update: impl Fn(T) -> Result<bool, Error> + Sync,
    ) -> Result<Option<&'a str>, Error> {
        let mut failed = None;
        self.evaluate(items, update, |name, done| {
            if !done {
                failed = Some(name);
            }
        })?;
        Ok(failed)
    }

    pub fn collect<'a, T: Send, R: Send>(
        &self,
        output: &mut BTreeMap<&'a str, R>,
        items: impl IntoIterator<Item = (&'a str, T)>,
        compute: impl Fn(T) -> Result<R, Error> + Sync,
    ) -> Result<(), Error> {
        self.evaluate(items, compute, |name, result| {
            output.insert(name, result);
        })
    }

    /// Dispatch independent work in bounded windows. Keep the ungrouped path
    /// allocation-free, and never let completion order choose the first error.
    pub fn evaluate<'a, T: Send, R: Send>(
        &self,
        items: impl IntoIterator<Item = (&'a str, T)>,
        compute: impl Fn(T) -> Result<R, Error> + Sync,
        mut publish: impl FnMut(&'a str, R),
    ) -> Result<(), Error> {
        let Some(pool) = &self.pool else {
            for (name, item) in items {
                publish(name, compute(item)?);
            }
            return Ok(());
        };
        let mut items = items.into_iter().peekable();
        while items.peek().is_some() {
            let mut slots: Vec<_> = items
                .by_ref()
                .take(WINDOW)
                .map(|(name, item)| (name, Some(item), None))
                .collect();
            let mut jobs = BTreeMap::<usize, Vec<_>>::new();
            for (name, item, result) in &mut slots {
                let Some(&group) = self.membership.get(*name) else {
                    continue;
                };
                if self.workers[group] > 1 {
                    jobs.entry(group).or_default().push((item, result));
                }
            }
            for (group, mut tasks) in jobs {
                let chunk = tasks.len().div_ceil(self.workers[group]);
                if tasks.len() > 1 {
                    pool.install(|| {
                        tasks.par_chunks_mut(chunk).for_each(|batch| {
                            for (item, result) in batch {
                                **result = item.take().map(&compute);
                            }
                        });
                    });
                }
            }
            for (name, item, result) in slots {
                let value = result
                    .or_else(|| item.map(&compute))
                    .ok_or_else(|| Error::Unknown(name.into()))??;
                publish(name, value);
            }
        }
        Ok(())
    }
}

#[derive(Default)]
struct Updates(Vec<(usize, Option<usize>, C)>);

impl StampTarget for Updates {
    fn add(&mut self, row: usize, col: usize, value: C) {
        if row != 0 && col != 0 {
            self.0.push((row, Some(col), value));
        }
    }

    fn source(&mut self, row: usize, value: C) {
        if row != 0 {
            self.0.push((row, None, value));
        }
    }
}

impl Updates {
    fn apply(self, matrix: &mut Matrix) {
        for (row, column, value) in self.0 {
            if let Some(col) = column {
                matrix.add(row, col, value);
            } else {
                matrix.source(row, value);
            }
        }
    }
}
