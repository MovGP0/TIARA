//! Route the moving ends of existing connections on a private candidate.
//! Unselected branches and loose ends keep their original grid positions.
use super::{
    BTreeMap, BTreeSet, Document, Id, Point, Sheet, Wire, WireKind,
    virtual_connections::ConnectionEnd,
};
use crate::{
    netlist, schematic_file,
    wire_routing::{Body, clear_path},
};

#[cfg(test)]
#[path = "schematic_auto_move_tests.rs"]
mod tests;

const RANGE: &str = "The move exceeds the schematic grid.";
const CHANGED: &str = "Auto Wire would change electrical connections. Choose another position.";

#[derive(Clone, Copy)]
struct Shift {
    dx: i32,
    dy: i32,
}

impl Shift {
    fn point(self, at: Point) -> Result<Point, String> {
        Ok(Point::new(
            at.x.checked_add(self.dx).ok_or(RANGE)?,
            at.y.checked_add(self.dy).ok_or(RANGE)?,
        ))
    }

    fn body(self, body: Body) -> Result<Body, String> {
        Ok(Body {
            left: body.left.checked_add(self.dx).ok_or(RANGE)?,
            right: body.right.checked_add(self.dx).ok_or(RANGE)?,
            top: body.top.checked_add(self.dy).ok_or(RANGE)?,
            bottom: body.bottom.checked_add(self.dy).ok_or(RANGE)?,
        })
    }
}

impl Sheet {
    /// Move the selection, keeping wires attached to the moving components.
    /// Bounds describe the original component bodies in absolute grid coordinates.
    ///
    /// # Errors
    /// An obstructed route, unsafe contact or out-of-range move leaves both
    /// the sheet and its undo history untouched.
    pub fn move_connected(
        &mut self,
        dx: i32,
        dy: i32,
        bounds: &BTreeMap<Id, Body>,
    ) -> Result<(), String> {
        if (dx == 0 && dy == 0) || !self.document.has_selection() {
            return Ok(());
        }
        let doc = self.document();
        let moving: BTreeSet<_> = doc
            .parts
            .iter()
            .filter(|p| doc.is_selected(p.id) && !p.locked)
            .map(|p| p.id)
            .collect();
        if moving.is_empty() && !doc.move_touches_group() {
            self.move_selection(dx, dy);
            return Ok(());
        }
        let shift = Shift { dx, dy };
        let groups = GroupMove::plan(doc, shift, moving.is_empty())?;
        let (bodies, moved) = moved_bodies(bounds, &moving, shift)?;
        let pins = Anchors::collect(doc, &moving, shift)?;
        let before = netlist::nets(doc);
        let mut candidate = Self::holding(doc.clone());
        candidate.move_selection(dx, dy);
        let next = &mut candidate.document;
        if next.parts == doc.parts && next.wires == doc.wires && !moving.is_empty() {
            return Err(RANGE.into());
        }
        // The ordinary move handles notes, artwork, labels and locked parts.
        // Resolve wire endpoints from the original drawing exactly once.
        next.wires.clone_from(&doc.wires);
        split_power_taps(next, &pins)?;
        let plan = Plan::new(next, &pins, &before, shift, &groups)?;
        plan.route(next, &bodies, moved, &groups)?;
        groups.validate(next)?;
        let after = netlist::nets(next);
        if topology(doc, &before, doc.next_id) != topology(next, &after, doc.next_id)
            || doc.virtual_connection_errors() != next.virtual_connection_errors()
        {
            return Err(CHANGED.into());
        }
        self.accept_edit(candidate.document);
        Ok(())
    }
}

fn moved_bodies(
    bounds: &BTreeMap<Id, Body>,
    moving: &BTreeSet<Id>,
    shift: Shift,
) -> Result<(Vec<Body>, usize), String> {
    let mut result = Vec::with_capacity(bounds.len());
    for (id, &body) in bounds {
        if !moving.contains(id) {
            continue;
        }
        let moved = shift.body(body)?;
        if bounds
            .iter()
            .any(|(other, &fixed)| !moving.contains(other) && moved.overlaps(fixed))
        {
            return Err("The moved component would overlap another component.".into());
        }
        result.push(moved);
    }
    let moved = result.len();
    result.extend(
        bounds
            .iter()
            .filter_map(|(id, body)| (!moving.contains(id)).then_some(*body)),
    );
    Ok((result, moved))
}

#[derive(Default)]
struct Anchors {
    moving: BTreeSet<Point>,
    fixed: BTreeSet<Point>,
    power: BTreeSet<Point>,
}

impl Anchors {
    fn collect(doc: &Document, moving: &BTreeSet<Id>, shift: Shift) -> Result<Self, String> {
        let mut anchors = Self::default();
        for part in &doc.parts {
            let moves = moving.contains(&part.id);
            if moves {
                shift.point(part.at)?;
            }
            // Pin::at assumes valid rotated coordinates, including in the
            // netlist. Validate before requesting either the old or new nets.
            for index in 1..=part.pins.len() {
                let at = ConnectionEnd::pin_point(part, index).ok_or(RANGE)?;
                if moves {
                    shift.point(at)?;
                }
            }
            if !part.hidden {
                if doc.is_power_marker(part) {
                    anchors.power.extend(part.joins());
                }
                if moves {
                    anchors.moving.extend(part.joins());
                } else {
                    anchors.fixed.extend(part.joins());
                }
            }
        }
        for note in &doc.notes {
            if let Some(marker) = note.marker {
                let ends = [note.at, marker.reference];
                if doc.is_selected(note.id) {
                    anchors.moving.extend(ends);
                } else {
                    anchors.fixed.extend(ends);
                }
            }
        }
        Ok(anchors)
    }
}

// A power symbol can tap the middle of a scalar span. Its old location
// needs a real junction when either the symbol or that span moves.
fn split_power_taps(doc: &mut Document, pins: &Anchors) -> Result<(), String> {
    for &at in &pins.power {
        let mut spans = doc
            .wires
            .iter()
            .enumerate()
            .filter(|(_, w)| w.kind == WireKind::Wire && netlist::on_segment(at, w.from, w.to));
        let Some((index, wire)) = spans.next() else {
            continue;
        };
        if wire.from == at
            || wire.to == at
            || spans.next().is_some()
            || !(pins.moving.contains(&at)
                || pins.moving.contains(&wire.from)
                || pins.moving.contains(&wire.to)
                || doc.is_selected(wire.id))
        {
            continue;
        }
        let mut tail = wire.clone();
        let original = tail.id;
        let templates = route_templates(doc, [original])?;
        tail.id = free_id(doc)?;
        doc.inherit_wire_group(original, tail.id);
        tail.from = at;
        if let Some(record) = templates.get(&original.number()) {
            doc.native_paste_records
                .insert(tail.id, record.clone().into());
        }
        if doc.is_selected(original) {
            doc.selection.insert(tail.id);
        }
        doc.wires[index].to = at;
        doc.wires.insert(index + 1, tail);
    }
    Ok(())
}

#[derive(Default)]
struct Site {
    selected: usize,
    fixed: usize,
}

type SiteKey = (Point, bool);

impl Document {
    /// Group boundaries stay connected even when automatic wiring is off.
    #[must_use]
    pub fn move_touches_group(&self) -> bool {
        if self.groups().is_empty() {
            return false;
        }
        if self
            .groups()
            .iter()
            .any(|g| !g.members.is_disjoint(&self.selection))
        {
            return true;
        }
        let ends: BTreeSet<_> = self
            .wires
            .iter()
            .filter(|w| self.is_selected(w.id))
            .flat_map(|w| [w.from, w.to].map(|p| (p, w.kind == WireKind::Bus)))
            .collect();
        if ends.is_empty() {
            return false;
        }
        let ports: BTreeSet<_> = self
            .group_views()
            .into_iter()
            .flat_map(|group| group.ports)
            .map(|port| (port.at, port.bus))
            .collect();
        // After the first nudge the selected span can be one or more
        // bends from its port. Follow physical wires, never virtual aliases.
        !ports.is_empty()
            && netlist::wire_nets(&self.wires).iter().any(|net| {
                net.places
                    .iter()
                    .any(|&at| ends.contains(&(at, net.is_a_bus)))
                    && net
                        .places
                        .iter()
                        .any(|&at| ports.contains(&(at, net.is_a_bus)))
            })
    }
}

type Ports = BTreeMap<(Id, String, bool), Point>;

/// Rigid child groups keep every internal segment. Only the focused group
/// and its ancestors can contain independently moving elements.
#[derive(Default)]
struct GroupMove {
    ports: Ports,
    rigid: BTreeMap<Id, (Point, Point)>,
    fixed: BTreeSet<SiteKey>,
    moving: BTreeSet<SiteKey>,
    keep_tail: BTreeSet<Id>,
    active_ports: BTreeSet<SiteKey>,
    lead_owners: BTreeMap<SiteKey, Id>,
    wire_drag: bool,
}

impl GroupMove {
    fn plan(doc: &Document, shift: Shift, wire_drag: bool) -> Result<Self, String> {
        let mut plan = Self {
            wire_drag,
            ..Self::default()
        };
        if doc.groups().is_empty() {
            return Ok(plan);
        }
        let mut open = BTreeSet::new();
        let mut cursor = doc.active_group();
        while let Some(id) = cursor {
            if !open.insert(id) {
                return Err("Invalid group hierarchy.".into());
            }
            cursor = doc
                .groups()
                .iter()
                .find(|g| g.id == id)
                .and_then(|g| g.parent);
        }
        let mut rigid = BTreeSet::new();
        let editable: BTreeSet<_> = doc
            .groups()
            .iter()
            .filter(|g| open.contains(&g.id))
            .flat_map(|g| g.members.iter().copied())
            .collect();
        let locked: BTreeSet<_> = doc
            .parts
            .iter()
            .filter(|p| p.locked)
            .map(|p| p.id)
            .collect();
        let wires: BTreeMap<_, _> = doc.wires.iter().map(|w| (w.id, w)).collect();
        for group in doc.group_views() {
            if !open.contains(&group.id) {
                if group.members.iter().any(|id| doc.is_selected(*id))
                    && group
                        .members
                        .iter()
                        .any(|id| !doc.is_selected(*id) || locked.contains(id))
                {
                    return Err(
                        "Select the entire unlocked group or enter it to move a member.".into(),
                    );
                }
                rigid.extend(group.members);
            }
            for port in group.ports {
                let key = (port.at, port.bus);
                let target = if doc.is_selected(port.owner) && !locked.contains(&port.owner) {
                    plan.moving.insert(key);
                    if editable.contains(&port.owner) {
                        plan.active_ports.insert(key);
                    }
                    shift.point(port.at)?
                } else {
                    plan.fixed.insert(key);
                    port.at
                };
                if wires
                    .get(&port.owner)
                    .is_some_and(|wire| wire.to == port.at)
                {
                    plan.keep_tail.insert(port.owner);
                }
                plan.ports.insert((group.id, port.key, port.bus), target);
            }
        }
        for wire in doc.wires() {
            let selected = doc.is_selected(wire.id);
            if rigid.contains(&wire.id) || (wire_drag && selected) {
                let ends = [wire.from, wire.to].map(|p| (p, wire.kind == WireKind::Bus));
                if selected {
                    if wire_drag {
                        for end in ends {
                            plan.lead_owners.insert(end, wire.id);
                        }
                    }
                    plan.moving.extend(ends);
                    plan.rigid
                        .insert(wire.id, (shift.point(wire.from)?, shift.point(wire.to)?));
                } else {
                    plan.fixed.extend(ends);
                }
            }
        }
        for part in doc
            .parts()
            .iter()
            .filter(|p| editable.contains(&p.id) && doc.is_selected(p.id))
        {
            for at in part.joins() {
                if !plan.active_ports.contains(&(at, false)) {
                    plan.lead_owners.entry((at, false)).or_insert(part.id);
                }
            }
        }
        Ok(plan)
    }

    fn validate(&self, doc: &Document) -> Result<(), String> {
        if doc.groups().is_empty() {
            return Ok(());
        }
        let mut actual = BTreeMap::new();
        for group in doc.group_views() {
            for port in group.ports {
                actual.insert((group.id, port.key, port.bus), port.at);
            }
        }
        if actual != self.ports {
            return Err(
                "The move would change a group connection. Choose another position.".into(),
            );
        }
        Ok(())
    }
}

struct Plan {
    destinations: BTreeMap<SiteKey, Point>,
    leads: Vec<(Point, Point, WireKind)>,
}

impl Plan {
    fn new(
        doc: &Document,
        pins: &Anchors,
        nets: &[netlist::Net],
        shift: Shift,
        groups: &GroupMove,
    ) -> Result<Self, String> {
        let mut sites = BTreeMap::<SiteKey, Site>::new();
        let buses: Vec<_> = doc
            .wires
            .iter()
            .filter(|w| w.kind == WireKind::Bus)
            .collect();
        for wire in &doc.wires {
            for at in [wire.from, wire.to] {
                let site = sites.entry((at, wire.kind == WireKind::Bus)).or_default();
                if doc.is_selected(wire.id) {
                    site.selected += 1;
                } else {
                    site.fixed += 1;
                }
            }
        }
        let mut destinations = BTreeMap::new();
        let mut leads = Vec::new();
        for (&(at, bus), site) in &sites {
            // At a bus tap the scalar and bundle remain independent. Keep
            // the tap stationary and stretch the scalar side only.
            let scalar = bus && sites.contains_key(&(at, false));
            let pin = (!scalar && pins.moving.contains(&at)) || groups.moving.contains(&(at, bus));
            if !pin && site.selected == 0 {
                continue;
            }
            let tap =
                scalar || (!bus && buses.iter().any(|w| netlist::on_segment(at, w.from, w.to)));
            let target = shift.point(at)?;
            if pins.fixed.contains(&at)
                || (site.fixed > 1 && !groups.active_ports.contains(&(at, bus)))
                || tap
                || groups.fixed.contains(&(at, bus))
                || (groups.wire_drag && site.fixed > 0 && site.selected > 1)
            {
                if pin {
                    leads.push((at, target, if bus { WireKind::Bus } else { WireKind::Wire }));
                }
            } else {
                destinations.insert((at, bus), target);
            }
        }
        // Translate complete internal paths, including their unselected
        // bends. A loose endpoint or stationary branch anchors the path.
        for net in netlist::wire_nets(&doc.wires) {
            let bus = net.is_a_bus;
            if net.places.iter().all(|&p| {
                destinations.contains_key(&(p, bus))
                    || (!pins.fixed.contains(&p)
                        && !pins.moving.contains(&p)
                        && !groups.fixed.contains(&(p, bus))
                        && !groups.moving.contains(&(p, bus))
                        && sites[&(p, bus)].fixed == 2)
            }) && net
                .places
                .iter()
                .any(|&p| destinations.contains_key(&(p, bus)))
            {
                for p in net.places {
                    destinations.insert((p, bus), shift.point(p)?);
                }
            }
        }
        // A verified pin-to-pin contact has no prior segment to stretch.
        for &at in pins.moving.intersection(&pins.fixed) {
            if !sites.contains_key(&(at, false))
                && !sites.contains_key(&(at, true))
                && nets.iter().any(|net| !net.is_a_bus && net.holds(at))
            {
                leads.push((at, shift.point(at)?, WireKind::Wire));
            }
        }
        Ok(Self {
            destinations,
            leads,
        })
    }

    fn endpoint(&self, at: Point, kind: WireKind) -> Point {
        self.destinations
            .get(&(at, kind == WireKind::Bus))
            .copied()
            .unwrap_or(at)
    }

    fn route(
        &self,
        doc: &mut Document,
        bodies: &[Body],
        moved: usize,
        groups: &GroupMove,
    ) -> Result<(), String> {
        let mut obstacles = Vec::new();
        let mut targets = BTreeMap::new();
        for wire in &mut doc.wires {
            if let Some(&(from, to)) = groups.rigid.get(&wire.id) {
                if bodies[moved..].iter().any(|body| body.intersects(from, to)) {
                    return Err("The moved wire would overlap a component.".into());
                }
                wire.from = from;
                wire.to = to;
                obstacles.push(wire.clone());
                continue;
            }
            let from = self.endpoint(wire.from, wire.kind);
            let to = self.endpoint(wire.to, wire.kind);
            if (from, to) == (wire.from, wire.to) {
                if bodies[..moved].iter().any(|body| body.intersects(from, to)) {
                    return Err("The moved component would overlap an existing wire.".into());
                }
                obstacles.push(wire.clone());
            } else {
                targets.insert(wire.id, (from, to));
            }
        }
        let templates = route_templates(doc, targets.keys().copied())?;
        for wire in std::mem::take(&mut doc.wires) {
            if let Some(&(from, to)) = targets.get(&wire.id) {
                let segments = clear_path(from, to, wire.kind, bodies, &obstacles)?;
                let template = templates.get(&wire.id.number());
                append_path(
                    doc,
                    &mut obstacles,
                    &wire,
                    segments,
                    template,
                    groups.keep_tail.contains(&wire.id),
                )?;
            } else {
                doc.wires.push(wire);
            }
        }
        for &(from, to, kind) in &self.leads {
            let segments = clear_path(from, to, kind, bodies, &obstacles)?;
            let wire = Wire {
                from,
                to,
                id: free_id(doc)?,
                kind,
                identifier: None,
            };
            if let Some(&owner) = groups.lead_owners.get(&(from, kind == WireKind::Bus)) {
                doc.inherit_wire_group(owner, wire.id);
            }
            append_path(doc, &mut obstacles, &wire, segments, None, false)?;
        }
        Ok(())
    }
}

fn free_id(doc: &mut Document) -> Result<Id, String> {
    doc.next_id
        .checked_add(1)
        .ok_or("No IDs left for additional wire bends.")?;
    Ok(doc.take_id())
}

fn route_templates(
    doc: &Document,
    changed: impl IntoIterator<Item = Id>,
) -> Result<BTreeMap<u32, schematic_file::NativeRecord>, String> {
    let ids: BTreeSet<_> = changed.into_iter().map(Id::number).collect();
    if ids.is_empty() {
        return Ok(BTreeMap::new());
    }
    let mut records: BTreeMap<_, _> = schematic_file::source_records(doc, &ids)
        .map_err(|why| why.to_string())?
        .into_iter()
        .collect();
    for id in ids.into_iter().map(Id) {
        if let Some(record) = doc.native_paste_record(id) {
            records.insert(id.number(), record.clone());
        }
    }
    for template in records.values() {
        if !schematic_file::wire_template_on_grid(template).map_err(|why| why.to_string())? {
            return Err("Auto Wire cannot reroute a native wire between grid positions.".into());
        }
    }
    Ok(records)
}

fn append_path(
    doc: &mut Document,
    obstacles: &mut Vec<Wire>,
    original: &Wire,
    segments: Vec<(Point, Point)>,
    template: Option<&schematic_file::NativeRecord>,
    keep_tail: bool,
) -> Result<(), String> {
    if segments.is_empty() {
        return Err("The move would collapse an existing wire.".into());
    }
    // Virtual labels address the original ID at its first endpoint. Keep
    // this ID, the native identifier group and the segment's drawing order.
    let retained = if keep_tail { segments.len() - 1 } else { 0 };
    for (index, (from, to)) in segments.into_iter().enumerate() {
        let mut wire = Wire {
            from,
            to,
            ..original.clone()
        };
        if index != retained {
            wire.id = free_id(doc)?;
            doc.inherit_wire_group(original.id, wire.id);
            if doc.selection.contains(&original.id) {
                doc.selection.insert(wire.id);
            }
            if let Some(record) = template {
                doc.native_paste_records
                    .insert(wire.id, record.clone().into());
            }
        }
        obstacles.push(wire.clone());
        doc.wires.push(wire);
    }
    Ok(())
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Membership {
    bus: bool,
    wires: Vec<Id>,
    parts: Vec<Id>,
    pins: Vec<(Id, String)>,
    markers: Vec<(Id, bool)>,
}

// Compare electrical membership, not coordinates or transient net numbers.
// Original wire IDs distinguish loose nets even when neither has a terminal.
fn topology(doc: &Document, nets: &[netlist::Net], last: u32) -> Vec<Membership> {
    let mut index = BTreeMap::new();
    let mut groups = Vec::with_capacity(nets.len());
    for (n, net) in nets.iter().enumerate() {
        for &place in &net.places {
            index.insert((place, net.is_a_bus), n);
        }
        let mut pins = net.pins.clone();
        let mut parts = net.parts.clone();
        pins.sort_unstable();
        parts.sort_unstable();
        groups.push(Membership {
            bus: net.is_a_bus,
            wires: Vec::new(),
            parts,
            pins,
            markers: Vec::new(),
        });
    }
    for wire in &doc.wires {
        if wire.id.number() <= last
            && let Some(&n) = index.get(&(wire.from, wire.kind == WireKind::Bus))
        {
            groups[n].wires.push(wire.id);
        }
    }
    for note in &doc.notes {
        if let Some(marker) = note.marker {
            for (at, reference) in [(note.at, false), (marker.reference, true)] {
                if let Some(&n) = index.get(&(at, false)) {
                    groups[n].markers.push((note.id, reference));
                }
            }
        }
    }
    groups.sort_unstable();
    groups
}
