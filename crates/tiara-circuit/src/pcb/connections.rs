//! The ordinary schematic netlist handles wires, virtual paths, contacts,
//! jumpers, repeated pin sites, hidden supplies and internal package bonds.
//! Only explicit ports and TIARA ground cross document instances. Global
//! power rails stay within the document of the imported project.
use super::{
    Assignments, BTreeMap, BTreeSet, Component, Document, Id, Net, Pad, Part, library_symbol,
};
use crate::{
    component_registry::LinearModel,
    netlist,
    schematic_document::{Point, WireKind},
};
use tiara_parts::drawing::PowerScope;

pub(super) type Node = usize;
pub(super) type Terminals = BTreeMap<Id, Vec<Option<Node>>>;
type Rails = BTreeMap<String, Node>;

#[derive(Default)]
pub(super) struct Wiring {
    parents: Vec<Node>,
    rails: Vec<Rails>,
    ground: Option<Node>,
    labels: Vec<(Node, String)>,
}

fn ground(doc: &Document, part: &Part) -> bool {
    if part.catalogue.is_some() {
        return false;
    }
    if let Some(identity) = &part.registry {
        return identity.linear_model() == Some(LinearModel::Ground);
    }
    doc.native_component_class(part.id).map_or_else(
        || crate::spice_netlist::is_ground(&part.kind),
        |tag| tag == 0x203,
    )
}

pub(super) fn marker(doc: &Document, part: &Part) -> bool {
    ground(doc, part) || doc.is_jumper(part) || library_symbol::power_marker(part)
}

impl Wiring {
    fn new_node(&mut self) -> Node {
        let id = self.parents.len();
        self.parents.push(id);
        id
    }

    fn root(&self, mut id: Node) -> Node {
        while self.parents[id] != id {
            id = self.parents[id];
        }
        id
    }

    pub(super) fn join(&mut self, a: Node, b: Node) {
        let a = self.root(a);
        let b = self.root(b);
        self.parents[a.max(b)] = a.min(b);
    }

    fn rail(&mut self, rails: &mut Rails, name: &str, node: Option<Node>) -> Node {
        let key = if name == "0" { "GND" } else { name };
        if let Some(&known) = rails.get(key) {
            if let Some(other) = node {
                self.join(known, other);
            }
            return known;
        }
        let id = node.unwrap_or_else(|| self.new_node());
        rails.insert(key.to_owned(), id);
        id
    }

    pub(super) fn terminals(&mut self, doc: &Document) -> Result<Terminals, String> {
        if doc.wires().iter().any(|w| w.kind == WireKind::Bus) {
            return Err("A PCB net needs individual signals. Expand buses before export.".into());
        }
        if let Some(why) = doc.virtual_connection_errors().into_iter().next() {
            return Err(format!("Unresolved virtual connection: {why}"));
        }
        for part in doc.parts() {
            for pin in &part.pins {
                if pin.offset.x == i32::MIN || pin.offset.y == i32::MIN {
                    return Err(format!("Invalid terminal offset on {}.", part.label));
                }
                let delta = pin.at(Point::default(), part.rotation, part.mirrored);
                if part.at.x.checked_add(delta.x).is_none()
                    || part.at.y.checked_add(delta.y).is_none()
                {
                    return Err(format!("Terminal outside the grid on {}.", part.label));
                }
            }
        }
        let nets = netlist::nets(doc);
        let mut members = BTreeMap::<(Id, &str), Vec<usize>>::new();
        let mut sites = BTreeMap::new();
        let base = self.parents.len();
        for (index, net) in nets.iter().enumerate() {
            let node = self.new_node();
            for (id, name) in &net.pins {
                members.entry((*id, name)).or_default().push(index);
            }
            for &place in &net.places {
                sites.entry(place).or_insert(node);
            }
        }
        let mut terminals = Terminals::new();
        let mut rails = Rails::new();
        for part in doc.parts().iter().filter(|p| !p.hidden) {
            let mut pins = Vec::new();
            for (name, point) in part.pin_places() {
                // Duplicate native pin captions do not imply an internal
                // short. Check net membership AND the transformed site.
                let node = members.get(&(part.id, name)).and_then(|indices| {
                    indices
                        .iter()
                        .find(|&&i| nets[i].holds(point))
                        .map(|&i| i + base)
                });
                pins.push(node);
            }
            for supply in library_symbol::supplies(part) {
                let wired = members
                    .get(&(part.id, &supply.number))
                    .and_then(|indices| indices.first())
                    .map(|i| i + base);
                pins.push(Some(self.rail(&mut rails, &supply.name, wired)));
            }
            if marker(doc, part) {
                let node = pins.first().copied().flatten().or_else(|| {
                    if part.pins.is_empty() {
                        sites.get(&part.at).copied()
                    } else {
                        None
                    }
                });
                self.mark(doc, part, &nets, node, &mut rails)?;
            }
            if terminals.insert(part.id, pins).is_some() {
                return Err("Duplicate schematic component ID.".into());
            }
        }
        self.rails.push(rails);
        self.labels(doc, &sites, &terminals);
        Ok(terminals)
    }

    fn mark(
        &mut self,
        doc: &Document,
        part: &Part,
        nets: &[netlist::Net],
        node: Option<Node>,
        rails: &mut Rails,
    ) -> Result<(), String> {
        if ground(doc, part) {
            if let Some(wired) = node {
                self.rail(rails, "GND", Some(wired));
                if let Some(other) = self.ground {
                    self.join(wired, other);
                } else {
                    self.ground = Some(wired);
                }
            }
            return Ok(());
        }
        netlist::validate_jumper(part, nets)?;
        let wired = node.ok_or_else(|| format!("{} has no scalar PCB net.", part.label))?;
        if doc.is_jumper(part) {
            if !part.label.trim().is_empty() {
                self.labels.push((wired, part.label.clone()));
            }
        } else if let Some((scope, name)) = library_symbol::power_label(part) {
            match scope {
                PowerScope::Global => {
                    self.rail(rails, name, Some(wired));
                }
                PowerScope::Local => self.labels.push((wired, name.to_owned())),
            }
        }
        Ok(())
    }

    fn labels(&mut self, doc: &Document, sites: &BTreeMap<Point, Node>, terminals: &Terminals) {
        // Only names are captions. A W42 or U1:OUT path has already been
        // resolved by the schematic and is never a global PCB net key.
        let wires: BTreeMap<_, _> = doc.wires().iter().map(|w| (w.id, w)).collect();
        if doc.has_virtual_labels() {
            for label in doc.virtual_connections().0 {
                let Some(name) = label.net_name() else {
                    continue;
                };
                let node = if let Some(pin) = label.end.pin {
                    terminals
                        .get(&label.end.id)
                        .and_then(|pins| pins.get(pin.saturating_sub(1)))
                        .copied()
                        .flatten()
                } else {
                    wires
                        .get(&label.end.id)
                        .and_then(|wire| sites.get(&wire.from))
                        .copied()
                };
                if let Some(id) = node {
                    self.labels.push((id, name.to_owned()));
                }
            }
        }
        for wire in doc.wires() {
            if let Some(identity) = &wire.identifier
                && !identity.name.is_empty()
                && let Some(&id) = sites.get(&wire.from)
            {
                self.labels.push((id, identity.name.clone()));
            }
        }
    }

    pub(super) fn finish(
        self,
        parts: &[Component],
        assignments: Assignments,
    ) -> Result<Vec<Net>, String> {
        let mut connected = BTreeMap::<Node, Vec<Pad>>::new();
        for ((owner, number), nodes) in assignments {
            let Some(&first) = nodes.first() else {
                continue;
            };
            let root = self.root(first);
            let reference = &parts[owner].reference;
            if nodes.iter().any(|&node| self.root(node) != root) {
                return Err(format!(
                    "{reference} pad {number} is assigned to different electrical nets."
                ));
            }
            connected.entry(root).or_default().push(Pad {
                reference: reference.clone(),
                number,
            });
        }
        let mut names = BTreeMap::new();
        let mut used = BTreeSet::new();
        if let Some(node) = self.ground {
            names.insert(self.root(node), String::from("GND"));
            used.insert(String::from("gnd"));
        }
        // Check for shorts *after* joining ports, but within each instance.
        // Equal names in unrelated instances are only display collisions.
        for rails in &self.rails {
            let mut by_root = BTreeMap::new();
            let mut local = BTreeSet::new();
            for (name, &node) in rails {
                let root = self.root(node);
                if let Some(previous) = by_root.insert(root, name) {
                    return Err(format!(
                        "Power rails {previous} and {name} are shorted. Check the schematic."
                    ));
                }
                let key = name.to_ascii_lowercase();
                if !local.insert(key.clone()) {
                    return Err(format!(
                        "Power rail {name} differs only in case from another PCB net."
                    ));
                }
                if used.insert(key) {
                    names.entry(root).or_insert_with(|| name.clone());
                }
            }
        }
        for (node, label) in &self.labels {
            let root = self.root(*node);
            if !names.contains_key(&root)
                && connected.contains_key(&root)
                && used.insert(label.to_ascii_lowercase())
            {
                names.insert(root, label.clone());
            }
        }
        let mut serial = 0;
        Ok(connected
            .into_iter()
            .map(|(root, pads)| {
                let name = names.remove(&root).unwrap_or_else(|| {
                    loop {
                        serial += 1;
                        let candidate = format!("N{serial:05}");
                        if used.insert(candidate.to_ascii_lowercase()) {
                            break candidate;
                        }
                    }
                });
                Net { name, pads }
            })
            .collect())
    }
}
