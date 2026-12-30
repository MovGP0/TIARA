//! Project one port per contact site and signal kind at each group boundary.
use super::{BTreeMap, BTreeSet, Document, GroupPort, GroupView, Id, MAX_DEPTH, Point, WireKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Anchor {
    Pin(Id, usize),
    Wire(Id, usize),
}

impl Anchor {
    const fn owner(self) -> Id {
        match self {
            Self::Pin(id, _) | Self::Wire(id, _) => id,
        }
    }

    fn key(self) -> String {
        match self {
            Self::Pin(id, index) => format!("pin:{}:{index}", id.number()),
            Self::Wire(id, side) => format!("wire:{}:{side}", id.number()),
        }
    }
}

impl Document {
    fn contacts(&self) -> BTreeMap<(Point, bool), Vec<Anchor>> {
        let mut sites = BTreeMap::<_, Vec<_>>::new();
        for wire in &self.wires {
            for (side, point) in [wire.from, wire.to].into_iter().enumerate() {
                sites
                    .entry((point, wire.kind == WireKind::Bus))
                    .or_default()
                    .push(Anchor::Wire(wire.id, side));
            }
        }
        for part in self.parts.iter().filter(|part| !part.hidden) {
            for (index, point) in part.joins().into_iter().enumerate() {
                // A pin at a scalar/bus tap attaches to the scalar net.
                let bus =
                    sites.contains_key(&(point, true)) && !sites.contains_key(&(point, false));
                sites
                    .entry((point, bus))
                    .or_default()
                    .push(Anchor::Pin(part.id, index));
            }
        }
        sites
    }

    pub(in super::super) fn group_tree(&self) -> Vec<GroupView> {
        let mut views = self
            .groups
            .iter()
            .map(|g| GroupView {
                id: g.id,
                name: g.name.clone(),
                parent: g.parent,
                members: Vec::new(),
                ports: Vec::new(),
            })
            .collect::<Vec<_>>();
        let indexes = self
            .groups
            .iter()
            .enumerate()
            .map(|(i, g)| (g.id, i))
            .collect::<BTreeMap<_, _>>();
        for (index, group) in self.groups.iter().enumerate() {
            let path = std::iter::successors(Some(index), |&i| {
                indexes.get(&self.groups[i].parent?).copied()
            })
            .take(MAX_DEPTH);
            for i in path {
                views[i].members.extend(&group.members);
            }
        }
        for view in &mut views {
            view.members.sort_unstable();
        }
        views
    }

    /// Collect descendant members and project shared endpoints. Mid-span
    /// crossings have no anchor and cannot become ports.
    #[must_use]
    pub fn group_views(&self) -> Vec<GroupView> {
        let mut views = self.group_tree();
        let mut ancestors = BTreeMap::<_, Vec<_>>::new();
        for (index, group) in views.iter().enumerate() {
            for &member in &group.members {
                ancestors.entry(member).or_default().push(index);
            }
        }
        if ancestors.is_empty() {
            return views;
        }
        for ((at, bus), anchors) in self.contacts() {
            if anchors.len() < 2 {
                continue;
            }
            let mut inside = BTreeMap::new();
            for &anchor in &anchors {
                if let Some(path) = ancestors.get(&anchor.owner()) {
                    for &index in path {
                        let (count, best) = inside.entry(index).or_insert((0, anchor));
                        *count += 1;
                        *best = anchor.min(*best);
                    }
                }
            }
            for (index, (count, anchor)) in inside {
                if count < anchors.len() {
                    views[index].ports.push(GroupPort {
                        key: anchor.key(),
                        at,
                        bus,
                        owner: anchor.owner(),
                    });
                }
            }
        }
        views
    }

    // Follow only unbranched chains of direct connections between selected
    // parts. At branches users choose explicitly which wires should travel.
    pub(super) fn internal_wires(&self, parent: Option<Id>) -> BTreeSet<Id> {
        let owners = self
            .groups
            .iter()
            .flat_map(|g| g.members.iter().map(move |&id| (id, g.id)))
            .collect::<BTreeMap<_, _>>();
        let wires = self
            .wires
            .iter()
            .map(|w| (w.id, w))
            .collect::<BTreeMap<_, _>>();
        let sites = self.contacts();
        let mut visited = BTreeSet::new();
        let mut accepted = BTreeSet::new();
        for (&(_, bus), contacts) in &sites {
            if !contacts
                .iter()
                .any(|a| matches!(a, Anchor::Pin(id,_) if self.is_selected(*id)))
            {
                continue;
            }
            for &anchor in contacts {
                let mut next = anchor;
                let mut run = Vec::new();
                while let Anchor::Wire(id, side) = next {
                    if !visited.insert(id) || owners.get(&id).copied() != parent {
                        break;
                    }
                    run.push(id);
                    let wire = wires[&id];
                    let point = if side == 0 { wire.to } else { wire.from };
                    let end = &sites[&(point, bus)];
                    if end
                        .iter()
                        .any(|a| matches!(a, Anchor::Pin(pin,_) if self.is_selected(*pin)))
                    {
                        accepted.extend(run);
                        break;
                    }
                    let [first, second] = end.as_slice() else {
                        break;
                    };
                    next = if first.owner() == id { *second } else { *first };
                }
            }
        }
        accepted
    }
}
