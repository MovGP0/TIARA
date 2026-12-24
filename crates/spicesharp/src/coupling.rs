//! Linear, reciprocal magnetic coupling (TIARA-klgf.30).
use crate::{Circuit, Element, Error, MAX_DENSE_UNKNOWNS};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Default, PartialEq)]
/// Validated inductance matrix, reusable across steps with different device labels.
pub struct Couplings {
    henries: Vec<f64>,
    entries: Vec<(usize, usize, f64)>,
}

#[derive(Debug)]
pub struct Pair<'a> {
    pub a: &'a str,
    pub b: &'a str,
    pub mutual: f64,
}

impl Couplings {
    /// Windings are the inductors in circuit order. Each pair names a K card,
    /// two winding identifiers and a signed coefficient. Positive current
    /// enters the first terminal of each winding (the dot).
    ///
    /// # Errors
    /// Refuses missing or repeated windings, invalid inductances, duplicate
    /// pairs and groups that can store negative energy.
    pub fn new<'s>(
        windings: impl IntoIterator<Item = (&'s str, f64)>,
        pairs: impl IntoIterator<Item = (&'s str, &'s str, &'s str, f64)>,
    ) -> Result<Self, Error> {
        let mut ids = BTreeMap::new();
        let mut henries = Vec::new();
        for (name, l) in windings {
            if name.trim().is_empty() || !l.is_finite() || l <= 0. {
                return Err(Error::InvalidValue(name.into()));
            }
            if ids.insert(name, henries.len()).is_some() {
                return Err(Error::Duplicate(name.into()));
            }
            henries.push(l);
        }
        if ids.len() > MAX_DENSE_UNKNOWNS {
            return Err(Error::TooLarge(ids.len()));
        }
        let mut entries = Vec::new();
        let mut seen = BTreeSet::new();
        let mut graph = vec![Vec::new(); ids.len()];
        let index = |name: &str| {
            ids.get(name)
                .copied()
                .ok_or_else(|| Error::Unknown(name.into()))
        };
        for (card, first, second, k) in pairs {
            let (i, j) = (index(first)?, index(second)?);
            if i == j || !(-1.0..=1.0).contains(&k) || card.trim().is_empty() {
                return Err(Error::InvalidValue(card.into()));
            }
            if !seen.insert((i.min(j), i.max(j))) {
                return Err(Error::Duplicate(card.into()));
            }
            if k == 0. {
                continue;
            }
            // Keep identical coils exact: opposing ideal windings must cancel.
            let m = k * if henries[i].to_bits() == henries[j].to_bits() {
                henries[i]
            } else {
                henries[i].sqrt() * henries[j].sqrt()
            };
            if !m.is_finite() || m == 0. {
                return Err(Error::InvalidValue(card.into()));
            }
            entries.push((i, j, m));
            graph[i].push((j, k, card));
            graph[j].push((i, k, card));
        }
        validate(&graph)?;
        Ok(Self { henries, entries })
    }

    /// Whether there are no mutual flux terms.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Calculate total flux linkage L·I, in winding order, for a history vector.
    ///
    /// # Errors
    /// Rejects inconsistent dimensions or nonfinite quantities.
    pub fn fluxes(&self, currents: &[f64]) -> Result<Vec<f64>, Error> {
        if self.henries.len() != currents.len() {
            return Err(Error::InvalidValue("winding currents".into()));
        }
        let mut flux: Vec<_> = self
            .henries
            .iter()
            .zip(currents)
            .map(|(l, i)| l * i)
            .collect();
        for &(i, j, m) in &self.entries {
            flux[i] = m.mul_add(currents[j], flux[i]);
            flux[j] = m.mul_add(currents[i], flux[j]);
        }
        if flux.iter().all(|v| v.is_finite()) {
            Ok(flux)
        } else {
            Err(Error::NonFinite)
        }
    }
}

impl Circuit<'_> {
    /// Attach a validated matrix to the inductors in winding order.
    /// This also works when a transient adapter has relabelled the branches.
    ///
    /// # Errors
    /// Rejects a different number or sequence of inductances.
    pub fn with_couplings(mut self, data: &Couplings) -> Result<Self, Error> {
        self.mutual.clear();
        if data.is_empty() {
            return Ok(self);
        }
        let coils: Vec<_> = self
            .devices
            .iter()
            .filter_map(|d| match d.element {
                Element::Inductor(l) => Some((d.name, l)),
                _ => None,
            })
            .collect();
        if !coils.iter().map(|(_, l)| l).eq(&data.henries) {
            return Err(Error::InvalidValue("coupled winding order".into()));
        }
        for &(i, j, mutual) in &data.entries {
            self.mutual.push(Pair {
                a: coils[i].0,
                b: coils[j].0,
                mutual,
            });
        }
        Ok(self)
    }
}

// Congruence by diag(sqrt(L)) preserves the sign of magnetic energy.
// Check normalized coefficients so small inductors cannot mask bad coupling.
fn validate(graph: &[Vec<(usize, f64, &str)>]) -> Result<(), Error> {
    let mut visited = vec![false; graph.len()];
    let mut local = vec![0; graph.len()];
    for start in 0..graph.len() {
        if visited[start] || graph[start].is_empty() {
            continue;
        }
        let mut group = Vec::new();
        let mut todo = vec![start];
        while let Some(i) = todo.pop() {
            if std::mem::replace(&mut visited[i], true) {
                continue;
            }
            local[i] = group.len();
            group.push(i);
            todo.extend(graph[i].iter().map(|e| e.0));
        }
        if group.len() <= 2 {
            continue;
        }
        let mut matrix = vec![vec![0.; group.len()]; group.len()];
        for &i in &group {
            matrix[local[i]][local[i]] = 1.;
            for &(j, k, _) in &graph[i] {
                matrix[local[i]][local[j]] = k;
            }
        }
        if !passive(matrix) {
            return Err(Error::NonPassiveCoupling(graph[start][0].2.into()));
        }
    }
    Ok(())
}

// Pivoted symmetric elimination. A zero pivot permits only a zero residual.
// Do not invert the matrix: ideal transformers can have dependent fluxes.
fn passive(mut a: Vec<Vec<f64>>) -> bool {
    let n = a.len();
    let tol = 64. * f64::EPSILON * f64::from(u32::try_from(n).unwrap_or(u32::MAX));
    for p in 0..n {
        let pivot = (p..n).fold(p, |best, i| if a[i][i] > a[best][best] { i } else { best });
        if a[pivot][pivot] <= tol {
            return a[p..]
                .iter()
                .all(|row| row[p..].iter().all(|x| x.abs() <= tol));
        }
        a.swap(p, pivot);
        for row in &mut a {
            row.swap(p, pivot);
        }
        let (head, rest) = a.split_at_mut(p + 1);
        let row = &head[p];
        for other in rest {
            if other[p] == 0. {
                continue;
            }
            let factor = -other[p] / row[p];
            for j in p + 1..n {
                other[j] = factor.mul_add(row[j], other[j]);
            }
        }
    }
    true
}
