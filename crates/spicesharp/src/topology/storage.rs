//! A unit port injection gives the fraction of the conservation
//! correction carried by each storage branch. Contract ideal voltage
//! constraints first. On the remaining graph dQ = C(V) dV, so the
//! weighted node equations are KCL for those branch fractions.
use super::{Element, Groups};
use crate::matrix::StampTarget;
use crate::{Circuit, Complex64 as C, Error, Pivoting, matrix::Matrix};
use std::borrow::Cow;
use std::collections::BTreeMap;

#[derive(Debug)]
pub enum StoragePath {
    Fixed(Vec<(usize, f64)>),
    Split {
        size: usize,
        // circuit device index, positive and negative reduced nodes
        branches: Vec<(usize, usize, usize)>,
    },
}

impl StoragePath {
    pub(super) fn capacitive(circuit: &Circuit<'_>, p: usize, n: usize) -> Option<Self> {
        let size = circuit.nodes.len();
        let mut rails = Groups((0..size).collect());
        for d in &circuit.devices {
            if matches!(d.element, Element::Voltage(_) | Element::Inductor(0.)) {
                rails.join(d.p, d.n);
            }
        }
        let (source, sink) = (rails.root(p), rails.root(n));
        if source == sink {
            return None;
        }
        let mut links = vec![Vec::new(); size];
        let mut branches = Vec::new();
        for (index, d) in circuit.devices.iter().enumerate() {
            match d.element {
                Element::Capacitor(c) if c > 0. => (),
                Element::Diode(m) if m.resistance == 0. && m.stores_charge() => (),
                _ => continue,
            }
            let (a, b) = (rails.root(d.p), rails.root(d.n));
            if a != b {
                links[a].push(b);
                links[b].push(a);
                branches.push((index, a, b));
            }
        }
        let active = through_nodes(links, source, sink);
        if !active[source] {
            return None;
        }
        let mut ids = BTreeMap::from([(sink, 0), (source, 1)]);
        let mut number = |node| {
            let next = ids.len();
            *ids.entry(node).or_insert(next)
        };
        branches.retain_mut(|(_, a, b)| {
            if !active[*a] || !active[*b] {
                return false;
            }
            *a = number(*a);
            *b = number(*b);
            true
        });
        if let &[(index, a, _)] = branches.as_slice() {
            return Some(Self::Fixed(vec![(index, if a == 1 { 1. } else { -1. })]));
        }
        Some(Self::Split {
            size: ids.len(),
            branches,
        })
    }

    pub fn shares(
        &self,
        capacitance: impl Fn(usize) -> f64,
    ) -> Result<Cow<'_, [(usize, f64)]>, Error> {
        let (size, branches) = match self {
            Self::Fixed(parts) => return Ok(Cow::Borrowed(parts)),
            Self::Split { size, branches } => (size, branches),
        };
        let mut matrix = Matrix::new(*size)?;
        matrix.source(1, C::ONE);
        for &(index, a, b) in branches {
            matrix.transconductance(a, b, a, b, capacitance(index).into());
        }
        let x = matrix.solve(&vec!["diffusion storage"; *size], Pivoting::default(), None)?;
        Ok(Cow::Owned(
            branches
                .iter()
                .map(|&(index, a, b)| (index, capacitance(index) * (x[a].re - x[b].re)))
                .collect(),
        ))
    }

    // The discrete derivative of a nonlinear charge need not equal
    // C(V_now) * V'. Redistribute only displacement around capacitive
    // loops at the solved voltage. Preserve every node's net injection
    // and leave the independently measured rail currents unchanged.
    pub fn instantaneous<'a>(
        &self,
        circuit: &Circuit<'a>,
        x: &[C],
        currents: &mut BTreeMap<&'a str, C>,
    ) -> Result<(), Error> {
        let Self::Split { branches, .. } = self else {
            return Ok(());
        };
        if !branches
            .iter()
            .any(|&(i, _, _)| matches!(circuit.devices[i].element, Element::Diode(_)))
        {
            return Ok(());
        }
        let mut groups = Groups((0..circuit.nodes.len()).collect());
        let mut cycle = false;
        let mut rows = Vec::new();
        for &(i, _, _) in branches {
            let d = &circuit.devices[i];
            let (cap, dc) = match d.element {
                Element::Capacitor(c) => (c, 0.),
                Element::Diode(model) => {
                    let junction = model.junction(x[d.p].re - x[d.n].re)?;
                    (junction.capacitance, junction.current)
                }
                _ => continue,
            };
            if cap > 0. {
                cycle |= !groups.join(d.p, d.n);
                rows.push((d, cap, dc));
            }
        }
        if !cycle {
            return Ok(());
        }

        // One arbitrary zero voltage derivative per connected component.
        let mut nodes = BTreeMap::new();
        let mut size = 1;
        for &(d, _, _) in &rows {
            for pin in [d.p, d.n] {
                nodes.entry(pin).or_insert_with(|| {
                    if groups.root(pin) == pin {
                        return 0;
                    }
                    size += 1;
                    size - 1
                });
            }
        }
        let mut matrix = Matrix::new(size)?;
        for &(d, cap, dc) in &rows {
            let (a, b) = (nodes[&d.p], nodes[&d.n]);
            let current = currents[d.name].re - dc;
            matrix.transconductance(a, b, a, b, cap.into());
            matrix.source(a, current.into());
            matrix.source(b, (-current).into());
        }
        let rates = matrix.solve(&vec!["diffusion current"; size], Pivoting::default(), None)?;
        for (d, cap, dc) in rows {
            let slope = rates[nodes[&d.p]].re - rates[nodes[&d.n]].re;
            let value = cap.mul_add(slope, dc);
            if !value.is_finite() {
                return Err(Error::NonFinite);
            }
            currents.insert(d.name, value.into());
        }
        Ok(())
    }
}

// Keep only nodes on simple source-to-sink paths. Ground can also
// connect entire unrelated banks of storage. Start a depth-first
// search with an implicit sink-to-source edge. A subtree reaching
// only its parent cannot lie on a cycle through that edge.
fn through_nodes(mut links: Vec<Vec<usize>>, source: usize, sink: usize) -> Vec<bool> {
    let size = links.len();
    let mut parent = vec![sink; size];
    let mut rank = vec![0; size];
    rank[sink] = 1;
    rank[source] = 2;
    let mut low = rank.clone();
    let mut order = vec![source];
    let mut stack = vec![source];
    while let Some(&node) = stack.last() {
        if let Some(next) = links[node].pop() {
            if rank[next] == 0 {
                parent[next] = node;
                order.push(next);
                stack.push(next);
                rank[next] = order.len() + 1;
                low[next] = rank[next];
            } else {
                low[node] = low[node].min(rank[next]);
            }
        } else {
            stack.pop();
            let up = parent[node];
            low[up] = low[up].min(low[node]);
        }
    }
    let mut active = vec![false; size];
    active[sink] = true;
    active[source] = low[source] == 1;
    for node in order.into_iter().skip(1) {
        let up = parent[node];
        active[node] = active[up] && low[node] < rank[up];
    }
    active
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unrelated_loops_do_not_share_the_line_current() {
        let mut links = vec![Vec::new(); 9];
        // The middle loop attaches only at 2, the last bank only at ground.
        for (a, b) in [
            (1, 2),
            (2, 3),
            (2, 4),
            (3, 0),
            (4, 0),
            (2, 5),
            (5, 6),
            (6, 2),
            (0, 7),
            (0, 8),
        ] {
            links[a].push(b);
            links[b].push(a);
        }
        assert_eq!(
            through_nodes(links, 1, 0),
            vec![true, true, true, true, true, false, false, false, false]
        );
    }
}
