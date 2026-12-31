//! Toggle a junction between two crossing wires without changing their routes.

use super::{BTreeMap, Point, Sheet, Wire, WireKind};
use crate::netlist::on_segment;
use crate::schematic_file::{self, Error, NativeRecord};

impl Sheet {
    /// Connects or separates an orthogonal wire crossing as one undoable edit.
    ///
    /// Returns false when the location does not identify a crossing.
    ///
    /// # Errors
    /// Refuses a merge that would discard a wire label or native metadata, or
    /// an edit where native sub-grid coordinates cannot be preserved.
    pub fn toggle_wire_crossing(&mut self, at: Point) -> Result<bool, Error> {
        let mut horizontal = Vec::new();
        let mut vertical = Vec::new();
        for wire in self
            .document
            .wires
            .iter()
            .filter(|wire| on_segment(at, wire.from, wire.to))
        {
            if wire.kind != WireKind::Wire
                || wire.from == wire.to
                || self
                    .document
                    .groups()
                    .iter()
                    .any(|g| g.members.contains(&wire.id))
            {
                return Ok(false);
            }
            if wire.from.y == wire.to.y {
                horizontal.push(wire);
            } else if wire.from.x == wire.to.x {
                vertical.push(wire);
            } else {
                return Ok(false);
            }
        }

        match (horizontal.as_slice(), vertical.as_slice()) {
            ([across], [along])
                if [across, along]
                    .iter()
                    .all(|wire| wire.from != at && wire.to != at) =>
            {
                let pair = [(*across).clone(), (*along).clone()];
                self.connect_crossing(at, pair)?;
            }
            ([left, right], [top, bottom])
                if opposite_arms(at, left, right) && opposite_arms(at, top, bottom) =>
            {
                if self.crossing_has_terminal(at) {
                    return Ok(false);
                }
                let pairs = [
                    [(*left).clone(), (*right).clone()],
                    [(*top).clone(), (*bottom).clone()],
                ];
                self.separate_crossing(at, pairs)?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn crossing_has_terminal(&self, at: Point) -> bool {
        self.document.parts.iter().any(|part| {
            !part.hidden
                && ((part.joins_at_origin() && part.at == at)
                    || part.pin_places().iter().any(|(_, pin)| *pin == at))
        }) || self.document.notes.iter().any(|note| {
            note.marker
                .is_some_and(|marker| note.at == at || marker.reference == at)
        })
    }

    fn crossing_templates<'a>(
        &self,
        wires: impl Iterator<Item = &'a Wire> + Clone,
    ) -> Result<BTreeMap<u32, NativeRecord>, Error> {
        let selected = wires.clone().map(|wire| wire.id.number()).collect();
        let mut templates: BTreeMap<_, _> =
            schematic_file::source_records(self.document(), &selected)?
                .into_iter()
                .collect();
        for wire in wires {
            if let Some(record) = self.document.native_paste_record(wire.id) {
                templates.insert(wire.id.number(), record.clone());
            }
        }
        for template in templates.values() {
            if !schematic_file::wire_template_on_grid(template)? {
                return Err(Error::NativeWriteUnsupported);
            }
        }
        Ok(templates)
    }

    fn connect_crossing(&mut self, at: Point, pair: [Wire; 2]) -> Result<(), Error> {
        let mut templates = self.crossing_templates(pair.iter())?;
        self.remember();
        for wire in pair {
            if let Some(leading) = self
                .document
                .wires
                .iter_mut()
                .find(|item| item.id == wire.id)
            {
                leading.to = at;
            }
            let id = self.document.take_id();
            if self.document.selection.contains(&wire.id) {
                self.document.selection.insert(id);
            }
            if let Some(template) = templates.remove(&wire.id.number()) {
                self.document
                    .native_paste_records
                    .insert(id, template.into());
            }
            self.document.wires.push(Wire {
                id,
                from: at,
                ..wire
            });
        }
        Ok(())
    }

    fn separate_crossing(&mut self, at: Point, mut pairs: [[Wire; 2]; 2]) -> Result<(), Error> {
        let templates = self.crossing_templates(pairs.iter().flatten())?;
        for pair in &mut pairs {
            let [first, second] = pair;
            let left = templates.get(&first.id.number());
            let right = templates.get(&second.id.number());
            if wire_label(first) != wire_label(second) {
                return Err(Error::NativeWriteUnsupported);
            }
            if let (Some(left), Some(right)) = (left, right)
                && !schematic_file::same_wire_metadata(left, right)?
            {
                return Err(Error::NativeWriteUnsupported);
            }
            if left.is_none() && right.is_some() {
                pair.swap(0, 1);
            }
            if self.document.virtual_wire_in_use(pair[1].id) {
                if self.document.virtual_wire_in_use(pair[0].id) {
                    return Err(Error::NativeWriteUnsupported);
                }
                pair.swap(0, 1);
            }
        }

        self.remember();
        for [first, second] in pairs {
            let other = if second.from == at {
                second.to
            } else {
                second.from
            };
            for wire in &mut self.document.wires {
                if wire.id == first.id {
                    if wire.from == at {
                        wire.from = other;
                    } else {
                        wire.to = other;
                    }
                }
                if let Some(identifier) = &mut wire.identifier
                    && identifier.group == second.id
                {
                    identifier.group = first.id;
                }
            }
            self.document.wires.retain(|wire| wire.id != second.id);
            self.document.native_paste_records.remove(&second.id);
            if self.document.selection.remove(&second.id) {
                self.document.selection.insert(first.id);
            }
        }
        Ok(())
    }
}

fn opposite_arms(at: Point, first: &Wire, second: &Wire) -> bool {
    let tip = |wire: &Wire| match (wire.from == at, wire.to == at) {
        (true, false) => Some(wire.to),
        (false, true) => Some(wire.from),
        _ => None,
    };
    match (tip(first), tip(second)) {
        (Some(a), Some(b)) => on_segment(at, a, b),
        _ => false,
    }
}

fn wire_label(wire: &Wire) -> Option<(&str, bool)> {
    wire.identifier
        .as_ref()
        .map(|id| (id.name.as_str(), id.visible))
}
