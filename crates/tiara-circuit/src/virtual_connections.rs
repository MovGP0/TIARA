//! Draft labels are declarations on stable object IDs.
//!
//! A name joins a set of terminals. A path addresses one pin or wire.
//! Geometry is resolved after moves and rotations, never serialized as a wire.

use super::{BTreeMap, BTreeSet, Document, Id, Part, Point, Sheet, WireKind};
use crate::device_catalogue::Symbol;
use serde::{Deserialize, Serialize};

/// A physical wire, or a component's 1-based position in its visible pin list.
/// Library pad numbers and displayed pin names are separate address spaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ConnectionEnd {
    pub id: Id,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pin: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct VirtualLabel {
    pub(super) end: ConnectionEnd,
    label: String,
}

#[derive(Debug, Serialize)]
pub struct LabelStatus {
    pub end: ConnectionEnd,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct VirtualLink {
    pub from: ConnectionEnd,
    pub to: ConnectionEnd,
}

enum Address<'a> {
    Name(&'a str),
    Wire(Id),
    Pin {
        reference: &'a str,
        selector: &'a str,
    },
}

fn parse(text: &str) -> Result<Address<'_>, &'static str> {
    if text.is_empty() || text.chars().count() > 256 || text.chars().any(char::is_control) {
        return Err("Use a single line of up to 256 characters for a connection.");
    }
    if let Some(name) = text.strip_prefix('@') {
        return if name.trim().is_empty() {
            Err("Enter a net name after @.")
        } else {
            Ok(Address::Name(name))
        };
    }
    // Preserve the full reference, including its =unit+assembly-frame-device
    // aspects. The colon takes precedence since pin names may contain dots.
    if let Some(at) = text.find(':').or_else(|| text.rfind('.')) {
        let (reference, selector) = text.split_at(at);
        if reference.trim().is_empty() || selector[1..].trim().is_empty() {
            return Err("Use a component reference and a pin, such as Q1.4 or Q1:OUT.");
        }
        return Ok(Address::Pin {
            reference,
            selector,
        });
    }
    if let Some(digits) = text.strip_prefix('W')
        && !digits.is_empty()
        && digits.bytes().all(|n| n.is_ascii_digit())
    {
        let id = digits
            .parse::<u32>()
            .ok()
            .filter(|id| *id != 0)
            .ok_or("Use W followed by a positive wire ID.")?;
        return Ok(Address::Wire(Id(id)));
    }
    Ok(Address::Name(text))
}

fn matches_pin(part: &Part, index: usize, selector: &str) -> bool {
    let by_name = selector.starts_with(':');
    let sought = &selector[1..];
    if let Some(Symbol::Library {
        numbers, pin_names, ..
    }) = part.catalogue.as_ref().map(|cat| &cat.symbol)
    {
        let fields = if by_name { pin_names } else { numbers };
        fields.get(index).is_some_and(|field| field == sought)
    } else if by_name {
        part.pins[index].name == sought
    } else {
        sought.parse::<usize>() == Ok(index + 1)
    }
}

fn pin_target(
    document: &Document,
    reference: &str,
    selector: &str,
) -> Result<ConnectionEnd, String> {
    let mut parts = document
        .parts
        .iter()
        .filter(|p| !p.hidden && p.label == reference);
    let Some(part) = parts.next() else {
        return Err(format!(
            "Component {reference} was not found on this sheet."
        ));
    };
    if parts.next().is_some() {
        return Err(format!("More than one component is named {reference}."));
    }
    let mut pins = (0..part.pins.len()).filter(|&i| matches_pin(part, i, selector));
    let index = pins
        .next()
        .ok_or_else(|| format!("Pin {reference}{selector} was not found."))?;
    if pins.next().is_some() {
        return Err(format!(
            "Pin {reference}{selector} is ambiguous. Use its pin number."
        ));
    }
    Ok(ConnectionEnd {
        id: part.id,
        pin: Some(index + 1),
    })
}

impl ConnectionEnd {
    fn point(self, document: &Document) -> Option<Point> {
        let Some(pin) = self.pin else {
            return document
                .wires
                .iter()
                .find(|w| w.id == self.id && w.kind == WireKind::Wire)
                .map(|w| w.from);
        };
        let part = document.parts.iter().find(|p| p.id == self.id)?;
        let terminal = part.pins.get(pin.checked_sub(1)?)?;
        if terminal.offset.x == i32::MIN || terminal.offset.y == i32::MIN {
            return None;
        }
        let offset = terminal.at(Point::default(), part.rotation, part.mirrored);
        Some(Point::new(
            part.at.x.checked_add(offset.x)?,
            part.at.y.checked_add(offset.y)?,
        ))
    }
}

#[derive(Default)]
struct Connections<'a> {
    groups: BTreeMap<&'a str, Vec<ConnectionEnd>>,
    direct: Vec<VirtualLink>,
    errors: BTreeMap<ConnectionEnd, String>,
}

impl<'a> Connections<'a> {
    fn resolve(document: &'a Document) -> Self {
        let mut graph = Self::default();
        for entry in &document.virtual_labels {
            if entry.end.pin.is_some()
                && document
                    .parts
                    .iter()
                    .any(|part| part.id == entry.end.id && part.hidden)
            {
                continue;
            }
            if let Err(message) = graph.connect(document, entry) {
                graph.errors.insert(entry.end, message);
            }
        }
        graph
    }

    fn connect(&mut self, document: &Document, entry: &'a VirtualLabel) -> Result<(), String> {
        let from = entry.end;
        let to = match parse(&entry.label)? {
            Address::Name(name) => {
                self.groups.entry(name).or_default().push(from);
                return Ok(());
            }
            Address::Wire(id) => {
                let wire = ConnectionEnd { id, pin: None };
                if wire.point(document).is_none() {
                    return Err(format!(
                        "Wire W{} was not found on this sheet.",
                        id.number()
                    ));
                }
                wire
            }
            Address::Pin {
                reference,
                selector,
            } => pin_target(document, reference, selector)?,
        };
        if from == to {
            return Err("A connection cannot target itself.".into());
        }
        self.direct.push(VirtualLink { from, to });
        Ok(())
    }

    // One spanning star per name is sufficient for the netlist. In the
    // inspector choose a selected endpoint as its center, so selecting any
    // wire or pin reveals all its peers without a quadratic tangle.
    fn links(mut self, selected: &BTreeSet<Id>) -> Vec<VirtualLink> {
        for group in self.groups.values() {
            let from = group
                .iter()
                .find(|e| selected.contains(&e.id))
                .unwrap_or(&group[0]);
            for to in group.iter().filter(|e| *e != from) {
                self.direct.push(VirtualLink {
                    from: *from,
                    to: *to,
                });
            }
        }
        self.direct
    }
}

impl Document {
    /// Returns per-label diagnostic information and endpoints for rendering.
    /// The caller draws a guide only when one endpoint is selected.
    #[must_use]
    pub fn virtual_connections(&self) -> (Vec<LabelStatus>, Vec<VirtualLink>) {
        let mut graph = Connections::resolve(self);
        let labels = self
            .virtual_labels
            .iter()
            .map(|entry| LabelStatus {
                end: entry.end,
                label: entry.label.clone(),
                error: graph.errors.remove(&entry.end),
            })
            .collect();
        (labels, graph.links(&self.selection))
    }

    #[must_use]
    pub const fn has_virtual_labels(&self) -> bool {
        !self.virtual_labels.is_empty()
    }

    /// Reject malformed addresses and missing source terminals on import.
    /// Unresolved destinations remain editable, with a diagnostic.
    #[must_use]
    pub fn valid_virtual_labels(&self) -> bool {
        let mut seen = BTreeSet::new();
        self.virtual_labels.iter().all(|entry| {
            seen.insert(entry.end)
                && entry.end.point(self).is_some()
                && entry.label == entry.label.trim()
                && parse(&entry.label).is_ok()
        }) && self.macro_bodies.values().all(Self::valid_virtual_labels)
    }

    /// Prevent a dangling path from silently producing a plausible simulation.
    #[must_use]
    pub fn virtual_connection_errors(&self) -> Vec<String> {
        Connections::resolve(self).errors.into_values().collect()
    }

    pub(crate) fn virtual_edges(&self) -> impl Iterator<Item = (Point, Point)> {
        Connections::resolve(self)
            .links(&BTreeSet::new())
            .into_iter()
            .filter_map(|edge| Some((edge.from.point(self)?, edge.to.point(self)?)))
    }

    pub(super) fn copy_virtual_labels(&mut self, source: &Self, ids: &BTreeSet<Id>) {
        self.virtual_labels.extend(
            source
                .virtual_labels
                .iter()
                .filter(|v| ids.contains(&v.end.id))
                .cloned(),
        );
    }

    // Rewrite only paths that resolved before a renumber or paste. A free net
    // name resembling a component must keep its original, sheet-wide meaning.
    fn rewrite_reference(
        &self,
        label: &str,
        ids: &BTreeMap<Id, Id>,
        destination: &Self,
    ) -> Option<String> {
        match parse(label).ok()? {
            Address::Name(_) => None,
            Address::Wire(id) => Some(format!("W{}", ids.get(&id)?.number())),
            Address::Pin {
                reference,
                selector,
            } => {
                let target = pin_target(self, reference, selector).ok()?;
                let id = ids.get(&target.id)?;
                let part = destination.parts.iter().find(|part| part.id == *id)?;
                let updated = format!("{}{selector}", part.label);
                matches!(parse(&updated), Ok(Address::Pin { .. })).then_some(updated)
            }
        }
    }

    pub(super) fn paste_virtual_labels(&mut self, original: &Self) {
        if original.virtual_labels.is_empty() {
            return;
        }
        // paste_part and paste_wires append in clipboard order.
        let parts = original
            .parts
            .iter()
            .zip(&self.parts[self.parts.len() - original.parts.len()..])
            .map(|(old, new)| (old.id, new.id));
        let wires = original
            .wires
            .iter()
            .zip(&self.wires[self.wires.len() - original.wires.len()..])
            .map(|(old, new)| (old.id, new.id));
        let ids = parts.chain(wires).collect::<BTreeMap<_, _>>();
        for entry in &original.virtual_labels {
            if let Some(&id) = ids.get(&entry.end.id) {
                self.virtual_labels.push(VirtualLabel {
                    end: ConnectionEnd { id, ..entry.end },
                    label: original
                        .rewrite_reference(&entry.label, &ids, self)
                        .unwrap_or_else(|| entry.label.clone()),
                });
            }
        }
    }

    pub(super) fn virtual_wire_in_use(&self, id: Id) -> bool {
        self.virtual_labels.iter().any(|entry| {
            entry.end.id == id
                || matches!(parse(&entry.label), Ok(Address::Wire(target)) if target == id)
        })
    }
}

impl Sheet {
    pub(super) fn refresh_virtual_paths(&mut self) {
        let Some(before) = self.behind.last() else {
            return;
        };
        if self.document.virtual_labels.is_empty() {
            return;
        }
        let ids = before.parts.iter().map(|part| (part.id, part.id)).collect();
        for (index, entry) in before.virtual_labels.iter().enumerate() {
            if let Some(path) = before.rewrite_reference(&entry.label, &ids, &self.document) {
                self.document.virtual_labels[index].label = path;
            }
        }
    }

    /// Assign, replace or clear one terminal label as a single undo step.
    /// # Errors
    /// Invalid terminal, malformed syntax, locked part or native sheet.
    pub fn set_virtual_label(&mut self, end: ConnectionEnd, label: &str) -> Result<(), String> {
        if self.document.native_source().is_some() {
            return Err("Virtual connections require a TIARA draft (.tsm).".into());
        }
        if end.point(&self.document).is_none() {
            return Err("Select a component pin or scalar wire on this sheet.".into());
        }
        if self
            .document
            .parts
            .iter()
            .any(|part| part.id == end.id && part.locked)
        {
            return Err("Unlock the component before changing its connections.".into());
        }
        let text = label.trim();
        if !text.is_empty() {
            parse(text)?;
        }
        let prior = self.document.virtual_labels.iter().find(|v| v.end == end);
        if prior.map_or("", |v| v.label.as_str()) == text {
            return Ok(());
        }
        self.remember();
        self.document.virtual_labels.retain(|v| v.end != end);
        if !text.is_empty() {
            self.document.virtual_labels.push(VirtualLabel {
                end,
                label: text.into(),
            });
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "virtual_connection_tests.rs"]
mod tests;
