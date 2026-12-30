//! Only edges on a common cycle with a base junction can redistribute
//! charge. A branch touching that cycle at just one node remains held.

use super::{Element, Groups};
use crate::Circuit;
use std::collections::{BTreeMap, BTreeSet};

type Pair = (usize, usize);

impl<'a> Circuit<'a> {
    pub(crate) fn active_sharing(&self) -> BTreeSet<&'a str> {
        self.sharing(|name| self.dynamics[name].active()[0])
    }

    pub(crate) fn sharing(&self, active: impl Fn(&str) -> bool) -> BTreeSet<&'a str> {
        let (mut names, bases): (Vec<_>, Vec<_>) = self
            .dynamics
            .keys()
            .filter(|name| active(name))
            .filter_map(|&name| {
                let [_, b, e] = self.bipolar_nodes[name];
                (b != e).then_some((name, (b, e)))
            })
            .unzip();
        if bases.is_empty() {
            return BTreeSet::new();
        }
        let mut sources = Vec::new();
        let mut storage = Vec::new();
        for d in &self.devices {
            match d.element {
                Element::Voltage(_) | Element::Inductor(0.) => {
                    sources.push((d.p, d.n));
                    continue;
                }
                Element::Capacitor(c) if c > 0. => (),
                Element::Diode(m) if m.resistance == 0. && m.stores_charge() => (),
                _ => continue,
            }
            names.push(d.name);
            storage.push((d.p, d.n));
        }
        names
            .into_iter()
            .zip(participants(&sources, &bases, &storage))
            .filter_map(|(name, shared)| shared.then_some(name))
            .collect()
    }

    // Contract ideal voltage constraints. For each storage component
    // omit one redundant charge equation and use that node as the
    // reference for the component's voltage derivatives.
    pub(crate) fn charge_nodes(&self, pairs: impl Iterator<Item = Pair>) -> Vec<Pair> {
        let mut rails = Groups((0..self.labels.len()).collect());
        for d in &self.devices {
            if matches!(d.element, Element::Voltage(_) | Element::Inductor(0.)) {
                rails.join(d.p, d.n);
            }
        }
        let mut components = Groups((0..self.labels.len()).collect());
        for (p, n) in pairs {
            components.join(rails.root(p), rails.root(n));
        }
        (0..self.labels.len())
            .map(|i| {
                let rail = rails.root(i);
                (rail, components.root(rail))
            })
            .collect()
    }
}

/// Identify capacitors and zero-series-resistance junctions that can exchange
/// charge with a forward base-emitter branch at a source discontinuity.
///
/// Supply pairs of node IDs for ideal voltage constraints (including shorts),
/// active BE branches and candidate storage devices, respectively. Returns one
/// flag per candidate, independent of edge orientation and device ordering.
#[must_use]
pub fn connected_storage(sources: &[Pair], bases: &[Pair], storage: &[Pair]) -> Vec<bool> {
    let mut selected = participants(sources, bases, storage);
    selected.split_off(bases.len())
}

fn participants(sources: &[Pair], bases: &[Pair], storage: &[Pair]) -> Vec<bool> {
    let first = sources.len();
    let mut selected = vec![false; bases.len() + storage.len()];
    if bases.is_empty() {
        return selected;
    }
    let mut ids = BTreeMap::new();
    let mut index = |&v: &usize| {
        let next = ids.len();
        *ids.entry(v).or_insert(next)
    };
    let edges: Vec<_> = sources
        .iter()
        .chain(bases)
        .chain(storage)
        .map(|(p, n)| (index(p), index(n)))
        .collect();
    let mut graph = vec![Vec::new(); ids.len()];
    for (i, &(p, n)) in edges.iter().enumerate() {
        graph[p].push((n, i));
        graph[n].push((p, i));
    }
    blocks(graph, |block| {
        if block.len() > 1
            && block
                .iter()
                .any(|i| (first..first + bases.len()).contains(i))
        {
            for &i in block {
                if i >= first {
                    selected[i - first] = true;
                }
            }
        }
    });
    selected
}

// Iterative low-link traversal. Pop one biconnected block when a subtree
// cannot reach above its parent. Skip the incoming edge by ID, not by
// endpoint, so two parallel branches also form a cycle.
fn blocks(mut graph: Vec<Vec<Pair>>, mut visit: impl FnMut(&[usize])) {
    let mut order = vec![0; graph.len()];
    let mut low = order.clone();
    let mut clock = 0;
    let mut path = Vec::new();
    let mut pending = Vec::new();
    for root in 0..graph.len() {
        if order[root] != 0 {
            continue;
        }
        path.push((root, None, 0));
        while let Some(&(v, incoming, start)) = path.last() {
            if order[v] == 0 {
                clock += 1;
                order[v] = clock;
                low[v] = clock;
            }
            if let Some((w, edge)) = graph[v].pop() {
                if order[w] == 0 {
                    path.push((w, Some(edge), pending.len()));
                    pending.push(edge);
                } else if Some(edge) != incoming && order[w] < order[v] {
                    low[v] = low[v].min(order[w]);
                    pending.push(edge);
                }
                continue;
            }
            path.pop();
            if let Some(&(parent, _, _)) = path.last() {
                low[parent] = low[parent].min(low[v]);
                if low[v] >= order[parent] {
                    visit(&pending[start..]);
                    pending.truncate(start);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::connected_storage;

    #[test]
    fn only_cycles_sharing_a_base_edge_can_transfer_charge() {
        let remote = usize::MAX;
        let storage = [
            (3, 0),
            (3, 2),
            (2, 1),
            (2, 4),
            (4, 5),
            (5, 2),
            (0, 0),
            (remote, 6),
        ];
        assert_eq!(
            connected_storage(&[(1, 0)], &[(1, 2), (6, remote)], &storage),
            [true, true, true, false, false, false, false, true]
        );
    }
}
