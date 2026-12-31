//! What is joined to what.
//!
//! A circuit is not a picture of parts and lines: it is a set of nets, each
//! one everything that is electrically the same point. Nothing electrical
//! can be said about a sheet until that is worked out - not a simulation,
//! not a rules check, not a netlist to export - so this is the first of it.
//!
//! Two wires are the same net when they touch. Touching means sharing an
//! end, or one ending where another ends: the sheet draws wires between
//! whole grid squares, so touching is two places being the same place, and
//! there is no question of nearly.
//!
//! A part joins a net at each of its pins. Where the symbol is not known
//! the part carries none, and then it joins at its own place - which is all
//! that could be said before [`crate::ddb_device`] worked out where a pin
//! sits.

use std::collections::{BTreeMap, BTreeSet};

use crate::library_symbol::{embedded, power_label, supplies};
use crate::schematic_document::virtual_connections::ConnectionEnd;
use crate::schematic_document::{Document, Id, Part, Point, Wire, WireKind};
use tiara_parts::drawing::PowerScope;

/// One net: everything that is electrically the same point.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Net {
    /// What the net is called. Numbered from one, in the order the nets
    /// are found, which follows the order the wires were drawn.
    pub number: u32,
    /// Every place on the sheet that is this net.
    pub places: Vec<Point>,
    /// The parts that join it, each named once however many of its pins
    /// land on this net.
    pub parts: Vec<Id>,
    /// Which pin of which part joins it, for the parts that carry pins.
    ///
    /// This is what a netlist for a simulator is written from: a part on a
    /// net is not enough, it has to say which of its pins.
    pub pins: Vec<(Id, String)>,
    /// Buses and scalar wires are separate even where their endpoints coincide.
    pub is_a_bus: bool,
    // Direct native pin contacts stay restricted to verified terminals
    // even when a jumper also connects them to a wire elsewhere.
    contacts: Vec<Point>,
}

impl Net {
    /// What the net is called on the sheet.
    #[must_use]
    pub fn name(&self) -> String {
        format!("N{}", self.number)
    }

    /// Whether a place is on this net.
    #[must_use]
    pub fn holds(&self, place: Point) -> bool {
        self.places.contains(&place)
    }

    /// True if every connection is a direct pin contact without wire segments.
    #[must_use]
    pub const fn terminal_only(&self) -> bool {
        self.contacts.len() == self.places.len()
    }

    /// A physical wire endpoint, excluding contacts reached only through a bond.
    #[must_use]
    pub fn has_wire_at(&self, at: Point) -> bool {
        self.holds(at) && !self.is_contact(at)
    }

    pub(crate) fn is_contact(&self, at: Point) -> bool {
        self.contacts.contains(&at)
    }

    pub(crate) fn holds_pin(&self, at: Point, id: Id, pin: &str) -> bool {
        self.holds(at)
            && (!self.is_contact(at)
                || self
                    .pins
                    .iter()
                    .any(|(part, name)| *part == id && name == pin))
    }
}

/// Wire connectivity, without component pin attachment or pin arithmetic.
/// This preserves drawing order before [`nets`] resolves jumper labels.
#[must_use]
pub fn wire_nets(wires: &[Wire]) -> Vec<Net> {
    joined_wires(wires, std::iter::empty())
}

/// Return the two physical ends of each scalar wire, including a bent
/// native wire projected onto several segments.
///
/// A disconnected fragment
/// after editing has its own ends. Pass the sheet's wires in drawing order.
pub fn scalar_wire_endpoints(wires: &[Wire]) -> impl Iterator<Item = (&Wire, Point)> {
    let continues = |a: &Wire, b: &Wire| {
        let consecutive = a.to == b.from;
        consecutive && a.kind == b.kind && a.identifier.is_some() && a.identifier == b.identifier
    };
    wires
        .iter()
        .enumerate()
        .filter(|(_, w)| w.kind == WireKind::Wire)
        .flat_map(move |(i, wire)| {
            let start = i == 0 || !continues(&wires[i - 1], wire);
            let end = wires.get(i + 1).is_none_or(|next| !continues(wire, next));
            [
                start.then_some((wire, wire.from)),
                end.then_some((wire, wire.to)),
            ]
            .into_iter()
            .flatten()
        })
}

fn sheet_wires(document: &Document) -> Vec<Net> {
    // A project label can land directly on a single pin. It needs a site
    // even if its only peer is a power symbol or an invisible input.
    let sites = document.project_labels().map(|(at, _)| (at, at));
    let taps = document.parts().iter().filter_map(|part| {
        if part.hidden || !document.is_power_marker(part) {
            return None;
        }
        let at = ConnectionEnd::pin_point(part, 1)?;
        // A marker can tap a wire mid-span. At a crossing only an existing
        // endpoint is authoritative. Never solder unrelated through wires.
        let mut wires = document
            .wires()
            .iter()
            .filter(|w| w.kind == WireKind::Wire && on_segment(at, w.from, w.to));
        let wire = wires.next()?;
        (wire.from != at && wire.to != at && wires.next().is_none()).then_some((at, wire.from))
    });
    joined_wires(
        document.wires(),
        document.virtual_edges().chain(sites).chain(taps),
    )
}

fn joined_wires(wires: &[Wire], links: impl Iterator<Item = (Point, Point)>) -> Vec<Net> {
    // Every wire joins its two ends. Places are given a number and the
    // numbers are merged until nothing more merges, which is the whole of
    // working out what is joined to what.
    let mut of_place = BTreeMap::new();
    let mut joined: Vec<usize> = Vec::new();

    for wire in wires {
        let bus = wire.kind == WireKind::Bus;
        let from = number_of((wire.from, bus), &mut of_place, &mut joined);
        let to = number_of((wire.to, bus), &mut of_place, &mut joined);
        merge(&mut joined, from, to);
    }

    // Virtual edges only join endpoints. Their dashed display routes must
    // never solder intervening wires or change the order of physical nets.
    for (a, b) in links {
        let from = number_of((a, false), &mut of_place, &mut joined);
        let to = number_of((b, false), &mut of_place, &mut joined);
        merge(&mut joined, from, to);
    }

    // Gather the places under the number each ended up with, keeping the
    // order they were first seen so the numbering follows the drawing.
    let mut order = Vec::new();
    let mut places: BTreeMap<usize, Vec<Point>> = BTreeMap::new();
    let mut seen: Vec<_> = of_place.into_iter().collect();
    seen.sort_by_key(|(_, number)| *number);

    for ((place, is_a_bus), number) in seen {
        let root = root_of(&joined, number);
        if number == root {
            order.push((root, is_a_bus));
        }
        places.entry(root).or_default().push(place);
    }

    order
        .into_iter()
        .enumerate()
        .map(|(at, (root, is_a_bus))| Net {
            #[allow(
                clippy::cast_possible_truncation,
                reason = "a sheet does not hold four thousand million nets"
            )]
            number: at as u32 + 1,
            places: places.remove(&root).unwrap_or_default(),
            parts: Vec::new(),
            pins: Vec::new(),
            is_a_bus,
            contacts: Vec::new(),
        })
        .collect()
}

/// The nets of a sheet, with attached component pins, in the order found.
#[must_use]
pub fn nets(document: &Document) -> Vec<Net> {
    let mut found = connected(document, document.parts().iter());
    attach_supplies(document, &mut found);
    found
}

/// Wire segments joined by jumpers and internal pad connections, in the
/// same order as the wired portion of [`nets`].
#[must_use]
pub fn connected_wires(document: &Document) -> Vec<Net> {
    let ground = has_ground_supply(document);
    let bridges = document.parts().iter().filter(|part| {
        if label(document, part, ground).is_none() && !has_bonds(part) {
            return false;
        }
        // Rotation can negate either coordinate. A malformed terminal
        // outside the grid cannot belong to a drawn wire.
        part.pins.iter().all(|pin| {
            if pin.offset.x == i32::MIN || pin.offset.y == i32::MIN {
                return false;
            }
            let offset = pin.at(Point::default(), part.rotation, part.mirrored);
            part.at.x.checked_add(offset.x).is_some() && part.at.y.checked_add(offset.y).is_some()
        })
    });
    if bridges.clone().next().is_none() {
        return sheet_wires(document);
    }
    let mut found = connected(document, bridges);
    found.retain(|net| !net.terminal_only());
    found
}

// A scalar pin at a bus tap belongs to the scalar net regardless of drawing
// order. Keep a bus-only attachment for diagnostics when there is no wire.
fn attachment(nets: &[Net], accepts: impl Fn(&Net) -> bool) -> Option<usize> {
    let mut bus = None;
    for (index, net) in nets.iter().enumerate() {
        if accepts(net) {
            if !net.is_a_bus {
                return Some(index);
            }
            bus = Some(index);
        }
    }
    bus
}

fn connected<'a>(document: &Document, parts: impl Iterator<Item = &'a Part> + Clone) -> Vec<Net> {
    let mut found = sheet_wires(document);
    let power_sites = add_contacts(document, parts.clone(), &mut found);

    // Only legacy parts with an unknown pinout join a net at their origin.
    let mut bonded = Contacts {
        groups: bond_groups(parts.clone()),
        ..Contacts::default()
    };
    for part in parts {
        if part.hidden {
            continue;
        }
        if part.pins.is_empty() {
            if part.joins_at_origin()
                && let Some(index) =
                    attachment(&found, |net| !net.terminal_only() && net.holds(part.at))
            {
                found[index].parts.push(part.id);
            }
            continue;
        }
        let body = embedded(part);
        let repeated = body
            .and_then(tiara_parts::drawing::Drawing::repeated_pads)
            .unwrap_or_default();
        let bonded_part = body.is_some_and(|b| !b.bonds.is_empty() || b.package.is_some());
        for (name, at) in part.pin_places() {
            if repeated.contains(name) {
                bonded.common.entry((part.id, name)).or_default().push(at);
                continue;
            }
            if bonded_part {
                bonded.locations.insert((part.id, name), at);
            }
            let Some(index) = attachment(&found, |net| {
                net.holds(at)
                    && (!net.terminal_only()
                        || direct_contact(document, part)
                        || (power_sites.contains(&at)
                            && document.native_component_class(part.id).is_none()))
            }) else {
                continue;
            };
            let net = &mut found[index];
            if !net.parts.contains(&part.id) {
                net.parts.push(part.id);
            }
            net.pins.push((part.id, name.to_owned()));
            if bonded_part {
                bonded.wired.insert((part.id, name), index);
            }
        }
    }

    join_connections(document, found, &bonded)
}

fn has_bonds(part: &Part) -> bool {
    embedded(part).is_some_and(|body| {
        !body.bonds.is_empty()
            || body.package.is_some()
            || body.repeated_pads().is_some_and(|pads| !pads.is_empty())
    })
}

type Pad<'a> = (Id, &'a str);

/// Resolve permanent contacts within a unit and across explicitly grouped units.
/// The first present pad represents the logical endpoint for ERC.
#[must_use]
pub fn internal_bonds(document: &Document) -> Vec<Vec<Pad<'_>>> {
    bond_groups(document.parts().iter())
}

fn bond_groups<'a>(parts: impl Iterator<Item = &'a Part>) -> Vec<Vec<Pad<'a>>> {
    let mut groups = Vec::new();
    let mut packages = BTreeMap::new();
    for part in parts.filter(|p| !p.hidden) {
        let Some(body) = embedded(part) else { continue };
        for group in &body.bonds {
            let mut pads: Vec<_> = group.iter().map(|n| (part.id, n.as_str())).collect();
            // A wire at the feedback tap alone also reaches every pad of
            // the validated output stack. Keep the logical driver first.
            if let Some(first) = group.first().and_then(|n| body.terminal(n)) {
                pads.extend(
                    body.pins
                        .iter()
                        .filter(|p| p.hidden && p.position_nm == first.position_nm)
                        .map(|p| (part.id, p.number.as_str())),
                );
            }
            groups.push(pads);
        }
        let Some(package) = &body.package else {
            continue;
        };
        // A unit-zero terminal belongs to the actual section placed on this sheet.
        let Some(crate::device_catalogue::Symbol::Library { unit: owner, .. }) =
            part.catalogue.as_ref().map(|identity| &identity.symbol)
        else {
            continue;
        };
        for (index, group) in package.bonds.iter().enumerate() {
            for (priority, (unit, n)) in group.iter().enumerate() {
                if unit == owner
                    && body
                        .terminal(n)
                        .is_some_and(|p| p.unit == 0 || p.unit == *unit)
                {
                    packages
                        .entry((package.instance, index))
                        .or_insert_with(BTreeMap::new)
                        .insert(priority, (part.id, n.as_str()));
                }
            }
        }
    }
    groups.extend(
        packages
            .into_values()
            .filter(|g| g.len() > 1)
            .map(|g| g.into_values().collect()),
    );
    groups
}

#[derive(Default)]
struct Contacts<'a> {
    common: BTreeMap<Pad<'a>, Vec<Point>>,
    groups: Vec<Vec<Pad<'a>>>,
    locations: BTreeMap<Pad<'a>, Point>,
    wired: BTreeMap<Pad<'a>, usize>,
}

// A repeated passive pad has multiple wire sites but a single logical terminal.
// Attach it after normal pins so an unwired site cannot collect unrelated pins.
fn join_common_pad((id, name): Pad<'_>, sites: &[Point], nets: &mut [Net], joined: &mut [usize]) {
    let mut first: Option<usize> = None;
    let mut free = Vec::new();
    for &at in sites {
        let Some(index) = attachment(nets, |net| net.has_wire_at(at)) else {
            free.push(at);
            continue;
        };
        if let Some(other) = first
            && !nets[index].is_a_bus
        {
            merge(joined, other, index);
            continue;
        }
        let net = &mut nets[index];
        if !net.parts.contains(&id) {
            net.parts.push(id);
        }
        if !net
            .pins
            .iter()
            .any(|(part, pad)| *part == id && pad == name)
        {
            net.pins.push((id, name.to_owned()));
        }
        if !net.is_a_bus {
            first = Some(index);
        }
    }
    if let Some(index) = first {
        nets[index].places.extend_from_slice(&free);
        nets[index].contacts.extend(free);
    }
}

// Add unwired members only after all physical pin assignments have been made.
fn join_bonds(contacts: &Contacts<'_>, nets: &mut [Net], joined: &mut [usize]) {
    for group in &contacts.groups {
        let mut wired = group
            .iter()
            .filter_map(|pad| contacts.wired.get(pad).copied());
        let Some(first) = wired.next() else { continue };
        if nets[first].is_a_bus || wired.clone().any(|i| nets[i].is_a_bus) {
            continue;
        }
        for index in wired {
            merge(joined, first, index);
        }
        for pad in group.iter().filter(|p| !contacts.wired.contains_key(*p)) {
            if let Some(&at) = contacts.locations.get(pad) {
                let net = &mut nets[first];
                if !net.parts.contains(&pad.0) {
                    net.parts.push(pad.0);
                }
                net.pins.push((pad.0, pad.1.to_owned()));
                if !net.contacts.contains(&at) {
                    net.places.push(at);
                    net.contacts.push(at);
                }
            }
        }
    }
}

// A draft ground is a reference for an imported GND rail. Never give a
// native jumper called GND this meaning just because of its display name.
fn has_ground_supply(document: &Document) -> bool {
    document.parts().iter().any(|part| {
        !part.hidden
            && ((document.is_power_marker(part)
                && power_label(part) == Some((PowerScope::Global, "GND")))
                || supplies(part).iter().any(|p| p.name == "GND"))
    })
}

fn label<'a>(document: &Document, part: &'a Part, ground: bool) -> Option<(PowerScope, &'a str)> {
    if part.hidden || part.pins.len() != 1 {
        return None;
    }
    if document.is_jumper(part) && !part.label.trim().is_empty() {
        return Some((PowerScope::Global, &part.label));
    }
    if document.is_power_marker(part) {
        return power_label(part);
    }
    if ground
        && part.kind == "GND"
        && part.catalogue.is_none()
        && part.registry.is_none()
        && document.native_component_class(part.id).is_none()
    {
        return Some((PowerScope::Global, "GND"));
    }
    None
}

fn labels(document: &Document) -> BTreeMap<Id, (PowerScope, &str)> {
    let ground = has_ground_supply(document);
    document
        .parts()
        .iter()
        .filter_map(|p| Some((p.id, label(document, p, ground)?)))
        .collect()
}

// Local names in a tiled project use the instance-qualified /sheet/name
// spelling. Global names retain their spelling, including numeric strings.
fn project_names(document: &Document) -> BTreeMap<Point, BTreeSet<(PowerScope, &str)>> {
    let mut names = BTreeMap::<_, BTreeSet<_>>::new();
    for (point, name) in document.project_labels() {
        let scope = if document.is_kicad_project() && name.starts_with('/') {
            PowerScope::Local
        } else {
            PowerScope::Global
        };
        names.entry(point).or_default().insert((scope, name));
    }
    names
}

// Resolve logical pads only after physical nets and labels have settled.
// Never consult the hidden pin's source coordinate or a generated N number.
fn attach_supplies(document: &Document, nets: &mut Vec<Net>) {
    let mut pads = BTreeMap::<&str, Vec<(Id, String)>>::new();
    for part in document.parts().iter().filter(|p| !p.hidden) {
        for pin in supplies(part) {
            pads.entry(&pin.name)
                .or_default()
                .push((part.id, pin.number.clone()));
        }
    }
    if pads.is_empty() {
        return;
    }
    let labels = labels(document);
    let names = project_names(document);
    for net in nets.iter_mut().filter(|n| !n.is_a_bus) {
        let rails: BTreeSet<_> = net
            .parts
            .iter()
            .filter_map(|id| labels.get(id))
            .chain(net.places.iter().filter_map(|at| names.get(at)).flatten())
            .filter_map(|&(scope, name)| (scope == PowerScope::Global).then_some(name))
            .collect();
        for name in rails {
            if let Some(members) = pads.remove(name) {
                for (id, number) in members {
                    if !net.parts.contains(&id) {
                        net.parts.push(id);
                    }
                    net.pins.push((id, number));
                }
            }
        }
    }
    // A group of hidden supply pins shares a logical net even without a
    // drawn supply. A single unmatched pin remains loose.
    for pins in pads.into_values().filter(|p| p.len() > 1) {
        let parts: BTreeSet<_> = pins.iter().map(|p| p.0).collect();
        nets.push(Net {
            number: u32::try_from(nets.len() + 1).unwrap_or(u32::MAX),
            places: Vec::new(),
            contacts: Vec::new(),
            is_a_bus: false,
            parts: parts.into_iter().collect(),
            pins,
        });
    }
}

// TINA 17 manual, p. 98 (PDF). A jumper connects all occurrences
// of the same label. Different labels can also share a physical net.
fn join_connections(
    document: &Document,
    mut physical: Vec<Net>,
    bonded: &Contacts<'_>,
) -> Vec<Net> {
    let labels = labels(document);
    let names = project_names(document);
    if names.is_empty() && labels.len() < 2 && bonded.groups.is_empty() && bonded.common.is_empty()
    {
        return physical;
    }
    let mut joined: Vec<_> = (0..physical.len()).collect();
    for (&pad, sites) in &bonded.common {
        join_common_pad(pad, sites, &mut physical, &mut joined);
    }
    join_bonds(bonded, &mut physical, &mut joined);
    let mut first = BTreeMap::new();
    for (index, net) in physical.iter().enumerate().filter(|(_, net)| !net.is_a_bus) {
        for label in net
            .parts
            .iter()
            .filter_map(|id| labels.get(id))
            .chain(net.places.iter().filter_map(|at| names.get(at)).flatten())
        {
            let other = *first.entry(*label).or_insert(index);
            merge(&mut joined, other, index);
        }
    }
    // Roots always precede the nets that join them. Assign numbers in
    // drawing order so the first place of each surviving net is stable.
    let mut result: Vec<Net> = Vec::new();
    let mut positions = vec![0; physical.len()];
    for (index, mut net) in physical.into_iter().enumerate() {
        let root = root_of(&joined, index);
        if root == index {
            positions[root] = result.len();
            net.number = u32::try_from(result.len() + 1).unwrap_or(net.number);
            result.push(net);
        } else {
            let target = &mut result[positions[root]];
            target.places.append(&mut net.places);
            target.contacts.append(&mut net.contacts);
            target.pins.append(&mut net.pins);
            for id in net.parts {
                if !target.parts.contains(&id) {
                    target.parts.push(id);
                }
            }
        }
    }
    result
}

/// Check the electrical connection of a scalar jumper before omitting it
/// from the list of simulated devices.
///
/// # Errors
/// Reports an invalid pin count, a disconnected jumper or a bus connection.
pub fn validate_jumper(part: &crate::schematic_document::Part, nets: &[Net]) -> Result<(), String> {
    let kind = if crate::library_symbol::power_marker(part) {
        if (crate::draft_symbols::power_marker(part)
            || crate::library_symbol::embedded(part)
                .is_some_and(|body| body.pins.iter().any(|pin| pin.electrical == "power_in")))
            && power_label(part).is_none()
        {
            return Err(format!(
                "Power symbol {} needs a valid net name",
                part.label
            ));
        }
        "Power symbol"
    } else {
        "Jumper"
    };
    let [pin] = part.pins.as_slice() else {
        return Err(format!("{kind} {} needs one terminal", part.label));
    };
    let Some(net) = nets.iter().find(|net| {
        net.pins
            .iter()
            .any(|(id, name)| *id == part.id && *name == pin.name)
    }) else {
        return Err(format!("{kind} {} is not connected", part.label));
    };
    if net.is_a_bus {
        return Err(format!("{kind} {} needs a scalar wire", part.label));
    }
    Ok(())
}

fn direct_contact(document: &Document, part: &Part) -> bool {
    part.has_verified_grid_origin() || (document.is_kicad_project() && embedded(part).is_some())
}

// A draft marker can land directly on a component pin. It can also
// designate a rail shared by distant markers with no physical wire.
// Only the marker's actual pin is a contact, never a line in its artwork.
fn power_contacts(document: &Document) -> (BTreeSet<Point>, BTreeSet<Point>) {
    let mut sites = BTreeSet::new();
    let mut shared = BTreeSet::new();
    let mut first = BTreeMap::new();
    for part in document
        .parts()
        .iter()
        .filter(|p| !p.hidden && document.is_power_marker(p))
    {
        let Some((PowerScope::Global, name)) = power_label(part) else {
            continue;
        };
        let Some(at) = ConnectionEnd::pin_point(part, 1) else {
            continue;
        };
        sites.insert(at);
        if let Some(other) = first.insert(name, at) {
            shared.extend([at, other]);
        }
    }
    if !first.is_empty() {
        for (_, name) in document.project_labels() {
            if let Some(at) = first.get(name) {
                shared.insert(*at);
            }
        }
    }
    (sites, shared)
}

fn add_contacts<'a>(
    document: &Document,
    parts: impl Iterator<Item = &'a Part>,
    nets: &mut Vec<Net>,
) -> BTreeSet<Point> {
    let (power_sites, shared) = power_contacts(document);
    let marker_points: BTreeSet<_> = document
        .notes()
        .iter()
        .filter(|note| !note.rounded_native_terminals)
        .filter_map(|note| note.marker.map(|marker| [note.at, marker.reference]))
        .flatten()
        .collect();
    let mut places: BTreeMap<Point, BTreeSet<Id>> = BTreeMap::new();
    for part in parts.filter(|part| !part.hidden) {
        let direct = direct_contact(document, part);
        if !direct && (power_sites.is_empty() || document.native_component_class(part.id).is_some())
        {
            continue;
        }
        for (_, at) in part.pin_places() {
            if direct || power_sites.contains(&at) {
                places.entry(at).or_default().insert(part.id);
            }
        }
    }
    // FUN_01997220 registers ordinary component and analysis terminals.
    // A marker can name a single pin. It cannot join two coordinates or
    // create a node on its own. Wired nets keep their original numbers.
    for (place, parts) in places {
        if parts.len() < 2 && !marker_points.contains(&place) && !shared.contains(&place) {
            continue;
        }
        if nets
            .iter()
            .any(|net| (parts.len() < 2 || !net.is_a_bus) && net.holds(place))
            || document.wires().iter().any(|wire| {
                (parts.len() < 2 || wire.kind == WireKind::Wire)
                    && on_segment(place, wire.from, wire.to)
            })
        {
            continue;
        }
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a sheet does not hold four thousand million nets"
        )]
        let number = nets.len() as u32 + 1;
        nets.push(Net {
            number,
            places: vec![place],
            parts: Vec::new(),
            pins: Vec::new(),
            is_a_bus: false,
            contacts: vec![place],
        });
    }
    power_sites
}

/// Exact grid hit test for a wire or bus, including both endpoints.
#[must_use]
pub fn on_segment(at: Point, from: Point, to: Point) -> bool {
    if !(from.x.min(to.x)..=from.x.max(to.x)).contains(&at.x)
        || !(from.y.min(to.y)..=from.y.max(to.y)).contains(&at.y)
    {
        return false;
    }
    let dx = i128::from(to.x) - i128::from(from.x);
    let dy = i128::from(to.y) - i128::from(from.y);
    let x = i128::from(at.x) - i128::from(from.x);
    let y = i128::from(at.y) - i128::from(from.y);
    x * dy == y * dx
}

/// The net at a place, if there is one.
#[must_use]
pub fn net_at(document: &Document, place: Point) -> Option<Net> {
    nets(document)
        .into_iter()
        .filter(|net| net.holds(place))
        .min_by_key(|net| net.is_a_bus)
}

/// The parts that join no net at all.
///
/// A part on its own is what a rules check complains about first, and what
/// tells a circuit that has been drawn from one that has only been laid
/// out. A part that carries pins counts as joined once any one of them is,
/// so a chip with one pin left loose is reported by [`loose_pins`] rather
/// than here.
#[must_use]
pub fn unjoined(document: &Document) -> Vec<Id> {
    let found = nets(document);
    document
        .parts()
        .iter()
        .filter(|part| !part.hidden)
        .filter(|part| !found.iter().any(|net| net.parts.contains(&part.id)))
        .map(|part| part.id)
        .collect()
}

/// Implicit inputs that have no matching scalar supply wire in this scope.
/// Two hidden pads can share an isolated logical net and still need a supply.
#[must_use]
pub fn missing_supplies<'a>(
    document: &'a Document,
    nets: &[Net],
) -> Vec<(&'a Part, &'a tiara_parts::Terminal)> {
    document
        .parts()
        .iter()
        .filter(|part| !part.hidden)
        .flat_map(|part| supplies(part).iter().map(move |pin| (part, pin)))
        .filter(|(part, pin)| {
            !nets.iter().any(|net| {
                !net.places.is_empty()
                    && !net.is_a_bus
                    && net
                        .pins
                        .iter()
                        .any(|(id, number)| *id == part.id && number == &pin.number)
            })
        })
        .collect()
}

/// The pins that are on no net, as part and pin name.
///
/// A rules check wants these: a chip whose other pins are wired but whose
/// reset is loose is a mistake that a part-level check cannot see.
#[must_use]
pub fn loose_pins(document: &Document) -> Vec<(Id, String)> {
    let found = nets(document);
    let mut loose = Vec::new();
    for part in document.parts() {
        if part.hidden {
            continue;
        }
        for pin in supplies(part) {
            if !found.iter().any(|net| {
                net.pins
                    .iter()
                    .any(|(id, number)| *id == part.id && number == &pin.number)
            }) {
                loose.push((part.id, pin.number.clone()));
            }
        }
        let mut reported = BTreeSet::new();
        for (name, at) in part.pin_places() {
            if !found.iter().any(|net| net.holds_pin(at, part.id, name)) && reported.insert(name) {
                loose.push((part.id, name.to_owned()));
            }
        }
    }
    loose
}

/// The number a place goes by, giving it one if it has none yet.
fn number_of(
    place: (Point, bool),
    of_place: &mut BTreeMap<(Point, bool), usize>,
    joined: &mut Vec<usize>,
) -> usize {
    let next = joined.len();
    *of_place.entry(place).or_insert_with(|| {
        joined.push(next);
        next
    })
}

/// Which net a number has ended up merged into.
fn root_of(joined: &[usize], mut number: usize) -> usize {
    while joined.get(number).copied().unwrap_or(number) != number {
        number = joined[number];
    }
    number
}

/// Puts two numbers on the same net.
fn merge(joined: &mut [usize], left: usize, right: usize) {
    let left = root_of(joined, left);
    let right = root_of(joined, right);
    if left == right {
        return;
    }
    // The earlier one wins, so the numbering follows the order things were
    // drawn rather than the order they happened to merge.
    let (keep, drop) = if left < right {
        (left, right)
    } else {
        (right, left)
    };
    if let Some(slot) = joined.get_mut(drop) {
        *slot = keep;
    }
}

#[cfg(test)]
#[path = "netlist_tests.rs"]
mod netlist_tests;
