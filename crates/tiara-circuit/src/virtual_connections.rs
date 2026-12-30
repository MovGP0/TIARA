//! Each draft label has its own identity and a stable electrical attachment.
//!
//! A name joins a set of terminals. A path addresses one pin or wire.
//! Geometry is resolved after moves and rotations, never serialized as a wire.

use super::{BTreeMap, BTreeSet, Document, Id, Part, Point, Sheet, WireKind};
use crate::device_catalogue::Symbol;
use serde::{Deserialize, Serialize};

#[path = "virtual_label_clipboard.rs"]
mod clipboard;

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
    #[serde(default = "Id::none")]
    pub(super) id: Id,
    pub(super) end: ConnectionEnd,
    #[serde(default)]
    pub(super) offset: Point,
    pub(super) label: String,
}

#[derive(Clone, Debug)]
pub(super) struct DetachedLabel {
    pub(super) anchor: Point,
    entry: VirtualLabel,
}

#[derive(Debug, Serialize)]
pub struct LabelStatus {
    pub id: Id,
    pub end: ConnectionEnd,
    /// Display offset from the electrical terminal or wire start.
    pub offset: Point,
    /// Absolute label position after applying the current terminal transform.
    pub at: Point,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct VirtualLink {
    pub from: ConnectionEnd,
    pub to: ConnectionEnd,
}

impl LabelStatus {
    /// Only ordinary net names may caption an exported net. A pin or wire
    /// address identifies an endpoint and is local to the source sheet.
    pub(crate) fn net_name(&self) -> Option<&str> {
        match parse(&self.label) {
            Ok(Address::Name(name)) => Some(name),
            _ => None,
        }
    }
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
        Self::pin_point(part, pin)
    }

    pub(crate) fn pin_point(part: &Part, pin: usize) -> Option<Point> {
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
    groups: BTreeMap<&'a str, BTreeSet<ConnectionEnd>>,
    direct: Vec<VirtualLink>,
    errors: BTreeMap<Id, String>,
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
                graph.errors.insert(entry.id, message);
            }
        }
        graph
    }

    fn connect(&mut self, document: &Document, entry: &'a VirtualLabel) -> Result<(), String> {
        let from = entry.end;
        let to = match parse(&entry.label)? {
            Address::Name(name) => {
                self.groups.entry(name).or_default().insert(from);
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
            let Some(from) = group
                .iter()
                .find(|e| selected.contains(&e.id))
                .or_else(|| group.first())
            else {
                continue;
            };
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
    // KiCad project labels carry their own scope. On ordinary drafts,
    // expose only names matching a rail. A lone unrelated label must not
    // create a synthetic connection, and paths are never rail names.
    pub(crate) fn project_labels(&self) -> impl Iterator<Item = (Point, &str)> {
        let project = self.is_kicad_project();
        let mut rails = BTreeSet::new();
        if !project && self.has_virtual_labels() {
            for part in self
                .parts()
                .iter()
                .filter(|p| !p.hidden && self.is_power_marker(p))
            {
                if let Some((tiara_parts::drawing::PowerScope::Global, name)) =
                    crate::library_symbol::power_label(part)
                {
                    rails.insert(name);
                }
            }
        }
        self.virtual_labels.iter().filter_map(move |entry| {
            if entry.end.pin.is_some()
                && self.parts.iter().any(|p| p.id == entry.end.id && p.hidden)
            {
                return None;
            }
            let Address::Name(name) = parse(&entry.label).ok()? else {
                return None;
            };
            (project || rails.contains(name)).then_some((entry.end.point(self)?, name))
        })
    }

    /// Resolve a picked label without rebuilding electrical connectivity.
    #[must_use]
    pub fn virtual_label_id(&self, number: u32) -> Option<Id> {
        self.virtual_label_ids().find(|id| id.number() == number)
    }

    /// Label identifiers in insertion order, independent of the current selection.
    pub fn virtual_label_ids(&self) -> impl Iterator<Item = Id> {
        self.virtual_labels.iter().map(|label| label.id)
    }

    /// Returns per-label diagnostic information and endpoints for rendering.
    /// The caller draws a guide only when one endpoint is selected.
    #[must_use]
    pub fn virtual_connections(&self) -> (Vec<LabelStatus>, Vec<VirtualLink>) {
        let mut graph = Connections::resolve(self);
        let mut selected = self.selection.clone();
        let labels = self
            .virtual_labels
            .iter()
            .map(|entry| {
                if self.selection.contains(&entry.id) {
                    selected.insert(entry.end.id);
                }
                let anchor = entry.end.point(self).unwrap_or_default();
                LabelStatus {
                    id: entry.id,
                    end: entry.end,
                    offset: entry.offset,
                    at: anchor.moved(entry.offset.x, entry.offset.y),
                    label: entry.label.clone(),
                    error: graph.errors.remove(&entry.id),
                }
            })
            .collect();
        (labels, graph.links(&selected))
    }

    pub(crate) fn unpaired_virtual_name(&self) -> Option<String> {
        Connections::resolve(self)
            .groups
            .into_iter()
            .find_map(|(name, ends)| (ends.len() == 1).then(|| name.to_owned()))
    }

    #[must_use]
    pub const fn has_virtual_labels(&self) -> bool {
        !self.virtual_labels.is_empty()
    }

    /// Reject malformed addresses and missing source terminals on import.
    /// Unresolved destinations remain editable, with a diagnostic.
    #[must_use]
    pub fn valid_virtual_labels(&self) -> bool {
        if self.virtual_labels.is_empty() {
            return self.macro_bodies.values().all(Self::valid_virtual_labels);
        }
        let mut ids = self.physical_element_ids();
        let mut seen = BTreeSet::new();
        self.virtual_labels.iter().all(|entry| {
            entry.id != Id::none()
                && entry.id.number() <= self.next_id
                && ids.insert(entry.id)
                && seen.insert((entry.end, &entry.label))
                && entry.end.point(self).is_some()
                && entry.label == entry.label.trim()
                && parse(&entry.label).is_ok()
        }) && self.macro_bodies.values().all(Self::valid_virtual_labels)
    }

    /// Allocate IDs for pre-v43 drafts, whose labels were unique per endpoint.
    /// # Errors
    /// Rejects records mixing legacy and current fields or exhausting object IDs.
    pub fn upgrade_legacy_virtual_labels(&mut self) -> Result<(), &'static str> {
        let mut seen = BTreeSet::new();
        for entry in &mut self.virtual_labels {
            if entry.id != Id::none() || entry.offset != Point::default() || !seen.insert(entry.end)
            {
                return Err("Invalid legacy virtual label");
            }
            self.next_id = self
                .next_id
                .checked_add(1)
                .ok_or("No IDs available for labels")?;
            entry.id = Id(self.next_id);
        }
        for body in self.macro_bodies.values_mut() {
            body.upgrade_legacy_virtual_labels()?;
        }
        Ok(())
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

    /// Resolve against the whole old sheet, then verify the same terminal in
    /// the finished sheet. Applying individual renames would misdirect swaps.
    pub(super) fn renumber_pin_paths(&mut self, before: &Self) -> Result<(), String> {
        for (index, entry) in before.virtual_labels.iter().enumerate() {
            let Address::Pin {
                reference,
                selector,
            } = parse(&entry.label)?
            else {
                continue;
            };
            let target = pin_target(before, reference, selector)
                .map_err(|why| format!("Fix {} before renumbering. {why}", entry.label))?;
            let new_part = self
                .parts
                .iter()
                .find(|p| p.id == target.id)
                .ok_or("Renumbering lost a connection target.")?;
            let updated = format!("{}{selector}", new_part.label);
            let valid = matches!(parse(&updated),
                Ok(Address::Pin { reference, selector })
                    if pin_target(self, reference, selector) == Ok(target));
            if !valid {
                return Err(format!("Renumbering would disconnect {}.", entry.label));
            }
            self.virtual_labels[index].label = updated;
        }
        Ok(())
    }

    pub(super) fn paste_virtual_labels(&mut self, original: &Self, independent: Vec<VirtualLabel>) {
        if original.virtual_labels.is_empty() && independent.is_empty() {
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
                let label_id = self.take_id();
                self.selection.insert(label_id);
                self.virtual_labels.push(VirtualLabel {
                    id: label_id,
                    end: ConnectionEnd { id, ..entry.end },
                    offset: entry.offset,
                    label: original
                        .rewrite_reference(&entry.label, &ids, self)
                        .unwrap_or_else(|| entry.label.clone()),
                });
            }
        }
        for mut entry in independent {
            entry.id = self.take_id();
            if let Some(path) = original.rewrite_reference(&entry.label, &ids, self) {
                entry.label = path;
            }
            self.selection.insert(entry.id);
            self.virtual_labels.push(entry);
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
            if let Some(path) = before.rewrite_reference(&entry.label, &ids, &self.document)
                && let Some(current) = self.document.virtual_labels.get_mut(index)
                && current.id == entry.id
            {
                current.label = path;
            }
        }
    }

    fn check_label_endpoint(&self, end: ConnectionEnd) -> Result<(), String> {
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
        Ok(())
    }

    fn check_label(&self, end: ConnectionEnd, text: &str, except: Id) -> Result<(), String> {
        self.check_label_endpoint(end)?;
        parse(text)?;
        if self
            .document
            .virtual_labels
            .iter()
            .any(|v| v.id != except && v.end == end && v.label == text)
        {
            return Err("This terminal already has that label.".into());
        }
        Ok(())
    }

    /// Add a separately selectable label at an offset from a terminal.
    /// # Errors
    /// Rejects invalid terminals, duplicate or malformed labels and locked parts.
    pub fn add_virtual_label(
        &mut self,
        end: ConnectionEnd,
        label: &str,
        offset: Point,
    ) -> Result<Id, String> {
        let text = label.trim();
        self.check_label(end, text, Id::none())?;
        self.document
            .next_id
            .checked_add(1)
            .ok_or("No IDs left for labels.")?;
        self.remember();
        let id = self.document.take_id();
        self.document.virtual_labels.push(VirtualLabel {
            id,
            end,
            offset,
            label: text.into(),
        });
        self.select(id, false);
        Ok(id)
    }

    /// Replace the text and offset of one label without changing its attachment.
    /// # Errors
    /// Rejects absent labels, invalid text, duplicates and locked terminals.
    pub fn edit_virtual_label(&mut self, id: Id, label: &str, offset: Point) -> Result<(), String> {
        let text = label.trim();
        let index = self
            .document
            .virtual_labels
            .iter()
            .position(|v| v.id == id)
            .ok_or("Label not found.")?;
        let old = &self.document.virtual_labels[index];
        self.check_label(old.end, text, id)?;
        if old.offset == offset && old.label == text {
            return Ok(());
        }
        self.remember();
        let current = &mut self.document.virtual_labels[index];
        current.label = text.into();
        current.offset = offset;
        Ok(())
    }

    /// Remove one label, leaving its terminal and siblings intact.
    /// # Errors
    /// Rejects absent labels and locked terminals.
    pub fn remove_virtual_label(&mut self, id: Id) -> Result<(), String> {
        let entry = self
            .document
            .virtual_labels
            .iter()
            .find(|v| v.id == id)
            .ok_or("Label not found.")?;
        self.check_label_endpoint(entry.end)?;
        self.remember();
        self.document.selection.remove(&id);
        self.document.virtual_labels.retain(|v| v.id != id);
        for group in &mut self.document.groups {
            group.members.remove(&id);
        }
        Ok(())
    }

    /// Assign, replace or clear the sole label on a terminal as a single undo step.
    /// # Errors
    /// Ambiguous attachment, invalid terminal, malformed syntax, locked part or native sheet.
    pub fn set_virtual_label(&mut self, end: ConnectionEnd, label: &str) -> Result<(), String> {
        let mut labels = self.document.virtual_labels.iter().filter(|v| v.end == end);
        let prior = labels.next().map(|v| (v.id, v.offset));
        if labels.next().is_some() {
            return Err("Select the individual label to change on this terminal.".into());
        }
        match (prior, label.trim()) {
            (None, "") => self.check_label_endpoint(end),
            (None, text) => {
                let selection = self.document.selection.clone();
                self.add_virtual_label(end, text, Point::default())?;
                self.document.selection = selection;
                Ok(())
            }
            (Some((id, _)), "") => self.remove_virtual_label(id),
            (Some((id, offset)), text) => self.edit_virtual_label(id, text, offset),
        }
    }
}

#[cfg(test)]
#[path = "virtual_connection_tests.rs"]
mod tests;
