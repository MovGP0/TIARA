//! Edits to one generated macro symbol. Resolve pin identity before changing
//! either sheet. Never infer a new electrical connection from a visual move.
use super::{Document, Id, Part, Pin, Point, Rotation, Sheet, block::BlockSymbol};
use crate::macro_interface::{Interface, PinBinding, Source};
use std::collections::{BTreeMap, BTreeSet};

const UNSUPPORTED: &str = "Select one unlocked block or generated macro symbol.";
const OUTSIDE: &str = "Move the symbol farther inside the sheet before enlarging it.";
const AMBIGUOUS: &str =
    "Rename pins in their current positions before moving, adding or removing pins.";
const CONNECTED: &str = "Disconnect the pin on both sheets before removing it.";
const CONTACT: &str =
    "This change would join or detach another terminal. Move the connection first.";

impl Document {
    /// Return the current visual layout, independent of source terminal order.
    /// # Errors
    /// Refuses locked, hidden, library-owned or inconsistent symbols.
    pub fn editable_symbol(&self, id: Id) -> Result<BlockSymbol, &'static str> {
        let part = self.parts.iter().find(|p| p.id == id).ok_or(UNSUPPORTED)?;
        if part.hidden || part.locked || part.kind != "Macro" || self.native_source().is_some() {
            return Err(UNSUPPORTED);
        }
        let body = self.macro_body(id).ok_or(UNSUPPORTED)?;
        let interface = body.macro_interface().ok_or(UNSUPPORTED)?;
        if interface.device.is_some() || !interface.matches_pins(&part.pins) {
            return Err(UNSUPPORTED);
        }
        interface.validate(body)?;
        let count = interface.pins.len();
        let counts = match interface.source {
            Source::Block { counts, .. } => counts,
            _ => interface
                .layout
                .unwrap_or_else(|| [0, count / 2, 0, count.div_ceil(2)]),
        };
        let mut pins: Vec<_> = interface.pins.iter().map(|p| p.name.clone()).collect();
        if interface.layout.is_none() && !matches!(interface.source, Source::Block { .. }) {
            // Automatic symbols enumerate the left side first. Block layouts start at the top.
            pins.rotate_left(count.div_ceil(2));
        }
        let layout = BlockSymbol {
            name: interface.name.clone(),
            counts,
            pins,
        };
        validate_labels(&layout)?;
        Ok(layout)
    }

    fn with_symbol(&self, id: Id, layout: &BlockSymbol) -> Result<Self, &'static str> {
        let previous = self.editable_symbol(id)?;
        validate_labels(layout)?;
        let drawing = layout.drawing()?;
        if previous == *layout {
            return Ok(self.clone());
        }
        let mut next = self.clone();
        let body = next.macro_bodies.get_mut(&id).ok_or(UNSUPPORTED)?;
        let mut interface = body.macro_interface().ok_or(UNSUPPORTED)?.clone();
        let mut mapping = pin_mapping(&previous, layout)?;
        if interface.layout.is_none() && !matches!(interface.source, Source::Block { .. }) {
            for index in mapping.iter_mut().flatten() {
                *index = (*index + previous.pins.len().div_ceil(2)) % previous.pins.len();
            }
        }
        let part = next
            .parts
            .iter_mut()
            .find(|part| part.id == id)
            .ok_or(UNSUPPORTED)?;
        if part.value == interface.name {
            part.value.clone_from(&layout.name);
        }
        interface.name.clone_from(&layout.name);
        if matches!(interface.source, Source::Block { .. }) {
            update_block(body, &mut interface, layout, &drawing.pins, &mapping)?;
        } else {
            if mapping.len() != interface.pins.len() {
                return Err("A macro symbol must keep one pin for every source terminal.");
            }
            interface.pins = mapping
                .iter()
                .zip(&layout.pins)
                .map(|(index, name)| {
                    let old = interface
                        .pins
                        .get(index.ok_or(AMBIGUOUS)?)
                        .ok_or(AMBIGUOUS)?;
                    Ok(PinBinding {
                        terminal: old.terminal,
                        name: name.clone(),
                    })
                })
                .collect::<Result<_, &'static str>>()?;
            interface.layout = Some(layout.counts);
        }
        body.macro_interface = Some(interface.into());
        part.pins = drawing.pins;
        next.route_symbol_wires(self, id, &mapping)?;
        next.validate_macro_interfaces()?;
        Ok(next)
    }

    pub(super) fn route_symbol_wires(
        &mut self,
        before: &Self,
        id: Id,
        mapping: &[Option<usize>],
    ) -> Result<(), &'static str> {
        let part = self.parts.iter().find(|p| p.id == id).ok_or(UNSUPPORTED)?;
        let reroute = wire_moves(before, part, mapping)?;
        for wire in &mut self.wires {
            let from = reroute.get(&wire.from).copied().unwrap_or(wire.from);
            let to = reroute.get(&wire.to).copied().unwrap_or(wire.to);
            if from == to && wire.from != wire.to {
                return Err(CONTACT);
            }
            wire.from = from;
            wire.to = to;
        }
        Ok(())
    }
}

impl Sheet {
    /// Replace the selected symbol, its terminal map and affected wires together.
    /// # Errors
    /// Invalid geometry, stale selection and ambiguous or unsafe connections are refused.
    pub fn edit_symbol(&mut self, id: Id, layout: &BlockSymbol) -> Result<(), &'static str> {
        if self.document.selection.len() != 1 || !self.document.is_selected(id) {
            return Err(UNSUPPORTED);
        }
        let mut next = self.document.with_symbol(id, layout)?;
        if next != self.document {
            self.remember();
            next.modified = true;
            self.document = next;
        }
        Ok(())
    }
}

fn validate_labels(layout: &BlockSymbol) -> Result<(), &'static str> {
    let mut names = BTreeSet::new();
    if layout
        .pins
        .iter()
        .any(|name| name.contains(',') || name.trim() != name || !names.insert(name.to_lowercase()))
    {
        return Err("The symbol needs distinct pin labels without commas or surrounding spaces.");
    }
    Ok(())
}

// Unchanged names carry identity across edges. Unmatched names are renames
// only when the old slot remains available on an unchanged edge layout.
fn pin_mapping(old: &BlockSymbol, new: &BlockSymbol) -> Result<Vec<Option<usize>>, &'static str> {
    let mut remaining: BTreeMap<_, _> = old
        .pins
        .iter()
        .enumerate()
        .map(|(i, name)| (name.to_lowercase(), i))
        .collect();
    let mut result: Vec<_> = new
        .pins
        .iter()
        .map(|name| remaining.remove(&name.to_lowercase()))
        .collect();
    if !remaining.is_empty() && result.iter().any(Option::is_none) {
        if old.counts != new.counts {
            return Err(AMBIGUOUS);
        }
        for (i, index) in result.iter_mut().enumerate() {
            if index.is_none() {
                *index = Some(
                    remaining
                        .remove(&old.pins[i].to_lowercase())
                        .ok_or(AMBIGUOUS)?,
                );
            }
        }
    }
    Ok(result)
}

fn endpoints(document: &Document) -> BTreeSet<Point> {
    document
        .wires()
        .iter()
        .flat_map(|w| [w.from, w.to])
        .collect()
}

fn wire_moves(
    document: &Document,
    part: &Part,
    mapping: &[Option<usize>],
) -> Result<BTreeMap<Point, Point>, &'static str> {
    let old = document
        .parts
        .iter()
        .find(|p| p.id == part.id)
        .ok_or(UNSUPPORTED)?;
    let old_places = old.joins();
    let occupied: BTreeSet<_> = document
        .parts()
        .iter()
        .filter(|p| p.id != part.id)
        .flat_map(Part::joins)
        .collect();
    let wires = endpoints(document);
    let mut moves = BTreeMap::new();
    for (&index, pin) in mapping.iter().zip(&part.pins) {
        // The new drawing's local coordinates fit the grid, but its instance
        // may sit at the edge of the range of sheet coordinates.
        let delta = pin.at(Point::new(0, 0), part.rotation, part.mirrored);
        let at = Point::new(
            part.at.x.checked_add(delta.x).ok_or(OUTSIDE)?,
            part.at.y.checked_add(delta.y).ok_or(OUTSIDE)?,
        );
        let before = index.map(|i| old_places[i]);
        if before == Some(at) {
            continue;
        }
        if occupied.contains(&at) || (wires.contains(&at) && !old_places.contains(&at)) {
            return Err(CONTACT);
        }
        if let Some(from) = before {
            if occupied.contains(&from) {
                return Err(CONTACT);
            }
            moves.insert(from, at);
        }
    }
    for (i, at) in old_places.iter().enumerate() {
        if !mapping.contains(&Some(i)) && (occupied.contains(at) || wires.contains(at)) {
            return Err(CONNECTED);
        }
    }
    Ok(moves)
}

fn update_block(
    body: &mut Document,
    interface: &mut Interface,
    layout: &BlockSymbol,
    pins: &[Pin],
    mapping: &[Option<usize>],
) -> Result<(), &'static str> {
    let Source::Block { ports, counts } = &mut interface.source else {
        return Err(UNSUPPORTED);
    };
    let mut occupied = endpoints(body);
    let mut terminals = BTreeMap::new();
    for part in std::mem::take(&mut body.parts) {
        if part.kind == "BlockPin" {
            terminals.insert(part.id, part);
        } else {
            occupied.extend(part.joins());
            body.parts.push(part);
        }
    }
    let mut reserved = occupied.clone();
    reserved.extend(terminals.values().map(|p| p.at));
    let mut updated = Vec::new();
    for (pin, index) in pins.iter().zip(mapping) {
        let mut part = if let Some(i) = *index {
            terminals.remove(&ports[i]).ok_or(UNSUPPORTED)?
        } else {
            if body.next_id == u32::MAX {
                return Err("No free terminal ID.");
            }
            let at = (0..=reserved.len())
                .filter_map(|delta| Some(pin.offset.moved(0, i32::try_from(delta).ok()?)))
                .find(|at| reserved.insert(*at))
                .ok_or(CONTACT)?;
            let mut terminal = Part::loaded(
                body.take_id(),
                "BlockPin",
                at,
                Rotation::None,
                false,
                &pin.name,
                "",
            );
            terminal.locked = true;
            terminal
        };
        part.label.clone_from(&pin.name);
        part.pins = vec![Pin::new(&pin.name, Point::new(0, 0)).facing(pin.facing)];
        updated.push(part);
    }
    if terminals.values().any(|part| occupied.contains(&part.at)) {
        return Err(CONNECTED);
    }
    *ports = updated.iter().map(|p| p.id).collect();
    *counts = layout.counts;
    body.parts.extend(updated);
    interface.terminals.clone_from(&layout.pins);
    interface.pins = layout
        .pins
        .iter()
        .enumerate()
        .map(|(terminal, name)| PinBinding {
            name: name.clone(),
            terminal,
        })
        .collect();
    Ok(())
}

#[cfg(test)]
#[path = "schematic_symbol_edit_tests.rs"]
mod tests;
