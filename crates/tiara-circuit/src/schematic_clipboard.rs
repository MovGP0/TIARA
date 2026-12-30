//! Editable schematic selections and their placement on another sheet.

use super::virtual_connections::{DetachedLabel, LabelStatus};
use super::{
    Arc, BTreeMap, BTreeSet, Document, Id, NativeOrigin, Note, NoteKind, Part, Point, Sheet, Wire,
};
use crate::schematic_file::{self, Error};

/// How incoming component labels are assigned during placement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasteLabels {
    AssignNew,
    ResolveCollisions,
    Preserve,
}

/// A captured selection in sheet drawing order, independent of the source sheet.
#[derive(Debug, Clone, Default)]
pub struct SchematicClipboard(Arc<Document>, Arc<[DetachedLabel]>);

impl SchematicClipboard {
    /// Reserve independent references for the preview and committed template.
    /// Pin paths follow the renamed device, while equal net labels in the
    /// selection always receive the same replacement.
    ///
    /// # Errors
    /// Rejects ambiguous paths, unsupported global signals or exhausted names.
    pub fn prepare_template(&self, destination: &Document) -> Result<Self, String> {
        let original = self.document();
        validate_template(original)?;
        if !self.1.is_empty() {
            return Err("A standalone label cannot be placed as a template.".into());
        }
        let mut incoming = original.clone();
        resolve_label_collisions(
            &destination.parts,
            &mut incoming.parts,
            str::to_ascii_lowercase,
        )?;
        resolve_wire_id_collisions(&destination.wires, &mut incoming.wires)?;
        incoming.renumber_pin_paths(original)?;
        isolate_template_names(destination, &mut incoming)?;
        validate_template(&incoming)?;
        Ok(Self(Arc::new(incoming), Arc::default()))
    }

    pub(crate) fn from_native(
        mut document: Document,
        source: &[u8],
        templates: Vec<(u32, schematic_file::NativeRecord)>,
    ) -> Self {
        document.retain_native_source(source);
        document.native_paste_records = templates
            .into_iter()
            .map(|(id, record)| (Id(id), Arc::new(record)))
            .collect();
        Self(Arc::new(document), Arc::default())
    }

    #[must_use]
    pub fn document(&self) -> &Document {
        &self.0
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty() && self.1.is_empty()
    }

    /// Include standalone labels in the placement preview without copying
    /// their wires or devices into the destination.
    #[must_use]
    pub fn virtual_labels(&self) -> Vec<LabelStatus> {
        let mut labels = self.0.virtual_connections().0;
        labels.extend(self.1.iter().map(DetachedLabel::preview));
        labels
    }

    pub(crate) fn has_virtual_labels(&self) -> bool {
        self.0.has_virtual_labels() || !self.1.is_empty()
    }

    /// IDs shared by incoming and destination wires, in clipboard drawing order.
    #[must_use]
    pub fn duplicate_wire_ids(&self, destination: &Document) -> Vec<String> {
        let destination = wire_names(&destination.wires).collect::<BTreeSet<_>>();
        let mut seen = BTreeSet::new();
        self.0
            .wires
            .iter()
            .filter_map(|wire| {
                let id = wire.identifier.as_ref()?;
                let name = id.name.as_str();
                (destination.contains(name) && seen.insert(name)).then(|| id.name.clone())
            })
            .collect()
    }

    /// Top-left placement point, on the grid, with all sub-grid offsets retained.
    #[must_use]
    pub fn anchor(&self) -> Point {
        let units = schematic_file::NATIVE_UNITS_PER_GRID_SQUARE;
        points(&self.0)
            .chain(self.1.iter().map(|label| label.anchor))
            .chain(
                self.0
                    .pictures
                    .iter()
                    .map(super::Picture::native_anchor)
                    .chain(self.0.title_blocks.iter().map(|block| block.data.anchor))
                    .map(|anchor| {
                        let [x, y] = anchor.map(|value| i32::from(value).div_euclid(units));
                        Point::new(x, y)
                    }),
            )
            .reduce(|first, next| Point::new(first.x.min(next.x), first.y.min(next.y)))
            .unwrap_or_default()
    }

    fn fits(&self, offset: Point) -> bool {
        points(&self.0)
            .chain(self.1.iter().map(|label| label.anchor))
            .all(|point| {
                point.x.checked_add(offset.x).is_some() && point.y.checked_add(offset.y).is_some()
            })
            && self
                .0
                .pictures
                .iter()
                .all(|picture| picture.moved_anchor(offset.x, offset.y).is_some())
            && self
                .0
                .title_blocks
                .iter()
                .all(|block| block.data.moved_anchor(offset.x, offset.y).is_some())
    }
}

fn points(document: &Document) -> impl Iterator<Item = Point> + '_ {
    document
        .parts
        .iter()
        .map(|part| part.at)
        .chain(document.wires.iter().flat_map(|wire| [wire.from, wire.to]))
        .chain(
            document
                .shapes
                .iter()
                .flat_map(|shape| [shape.from, shape.to]),
        )
        .chain(document.notes.iter().flat_map(|note| {
            std::iter::once(note.at).chain(note.marker.map(|marker| marker.reference))
        }))
}

impl Sheet {
    #[must_use]
    pub const fn clipboard(&self) -> &SchematicClipboard {
        &self.clipboard
    }

    pub fn set_clipboard(&mut self, clipboard: SchematicClipboard) {
        self.clipboard = clipboard;
    }

    #[must_use]
    pub fn clipboard_has_content(&self) -> bool {
        !self.clipboard.is_empty()
    }

    #[must_use]
    pub fn clipboard_fits(&self, offset: Point) -> bool {
        self.clipboard.fits(offset)
    }

    /// Copies the selection without making a document edit.
    pub fn copy_selection(&mut self) {
        let _ = self.capture_selection();
    }

    /// Copies selected objects, including source records for native assets.
    ///
    /// # Errors
    /// Leaves the prior clipboard in place if its source cannot be read.
    pub fn capture_selection(&mut self) -> Result<(), Error> {
        if let Some(selection) = self.collect_selection(&self.document)? {
            self.clipboard = selection;
        }
        Ok(())
    }

    /// Capture selected parts, their internal wiring and explicitly selected
    /// objects without cloning undo history or disturbing the user's clipboard.
    ///
    /// # Errors
    /// Rejects missing components, dangling labels and incomplete wiring.
    pub fn template_selection(&self) -> Result<SchematicClipboard, String> {
        let source = &self.document;
        if source.selected_parts().len() < 2 {
            return Err("Select at least two components for a template.".into());
        }
        // Use the same boundary as editing the selected components in isolation.
        // Nets shared with outside components require explicit wire selection.
        let mut scope = source
            .editing_scope()
            .ok_or("Select the template components.")?;
        scope.selection = scope.element_ids();
        if source
            .virtual_labels
            .iter()
            .any(|entry| source.is_selected(entry.id) && !scope.is_selected(entry.end.id))
        {
            return Err("Select each template label's component or wire as well.".into());
        }
        let selection = self
            .collect_selection(&scope)
            .map_err(|why| why.to_string())?
            .ok_or("No components to save.")?;
        let copied = selection.document();
        validate_template(copied)?;
        if template_nets(source, &scope.selection) != template_nets(copied, &scope.selection) {
            return Err("The selection would disconnect template pins. Select the connecting wires and labels as well.".into());
        }
        Ok(selection)
    }

    fn collect_selection(&self, source: &Document) -> Result<Option<SchematicClipboard>, Error> {
        let selected = &source.selection;
        let mut copied = Document {
            parts: source
                .parts
                .iter()
                .filter(|part| source.is_selected(part.id))
                .cloned()
                .collect(),
            wires: source
                .wires
                .iter()
                .filter(|wire| source.is_selected(wire.id))
                .cloned()
                .collect(),
            shapes: source
                .shapes
                .iter()
                .filter(|shape| source.is_selected(shape.id))
                .cloned()
                .collect(),
            notes: source
                .notes
                .iter()
                .filter(|note| source.is_selected(note.id))
                .cloned()
                .collect(),
            title_blocks: source
                .title_blocks
                .iter()
                .filter(|block| source.is_selected(block.id))
                .cloned()
                .collect(),
            pictures: source
                .pictures
                .iter()
                .filter(|picture| source.is_selected(picture.id))
                .cloned()
                .collect(),
            native_classes: source
                .native_classes
                .iter()
                .filter(|(id, _)| selected.contains(id))
                .map(|(id, class)| (*id, *class))
                .collect(),
            macro_bodies: source
                .macro_bodies
                .iter()
                .filter(|(id, _)| selected.contains(id))
                .map(|(id, body)| (*id, body.clone()))
                .collect(),
            native_paste_records: source
                .native_paste_records
                .iter()
                .filter(|(id, _)| selected.contains(id))
                .map(|(id, record)| (*id, record.clone()))
                .collect(),
            next_id: source.next_id,
            ..Document::default()
        };
        let detached = source.detached_labels();
        if copied.is_empty() && detached.is_empty() {
            return Ok(None);
        }
        copied.copy_virtual_labels(source, selected);
        copied.groups = source.complete_groups(&copied.element_ids());
        if let Some(native) = std::iter::once(&self.document)
            .chain(
                self.outer
                    .iter()
                    .rev()
                    .take_while(|frame| frame.instance.is_none())
                    .map(|frame| &frame.document),
            )
            .find(|document| document.native_source().is_some())
        {
            let ids = copied.element_ids().into_iter().map(Id::number).collect();
            for (id, record) in schematic_file::source_records(native, &ids)? {
                copied
                    .native_paste_records
                    .entry(Id(id))
                    .or_insert_with(|| Arc::new(record));
            }
        }
        Ok(Some(SchematicClipboard(Arc::new(copied), detached.into())))
    }

    /// Cuts the selected objects, retaining the sheet's usual lock behavior.
    pub fn cut_selection(&mut self) {
        let _ = self.capture_cut_selection();
    }

    /// Captures the selected objects and removes the unlocked selection.
    ///
    /// # Errors
    /// If capture fails, the document and prior clipboard are left intact.
    pub fn capture_cut_selection(&mut self) -> Result<(), Error> {
        self.capture_selection()?;
        self.delete_selection();
        Ok(())
    }

    /// Pastes using the supplied offset from the original selection.
    pub fn paste(&mut self, offset: Point) {
        let _ = self.paste_selection_checked(offset);
    }

    /// Places a fresh copy as one undoable edit.
    ///
    /// # Errors
    /// Refuses unrepresentable offsets, ID exhaustion, or exhausted output slots.
    pub fn paste_selection_checked(&mut self, offset: Point) -> Result<(), String> {
        self.paste_selection_with_labels(offset, PasteLabels::AssignNew)
    }

    /// Places a fresh copy using the specified label policy as one undoable edit.
    ///
    /// # Errors
    /// Refuses unrepresentable offsets, ID exhaustion, or exhausted output slots.
    pub fn paste_selection_with_labels(
        &mut self,
        offset: Point,
        labels: PasteLabels,
    ) -> Result<(), String> {
        self.paste_selection_with_options(offset, labels, false)
    }

    /// Places a selection with the accepted component and duplicate wire ID options.
    ///
    /// # Errors
    /// Refuses unrepresentable offsets, ID or label exhaustion, and exhausted output slots.
    pub fn paste_selection_with_options(
        &mut self,
        offset: Point,
        labels: PasteLabels,
        rename_duplicate_wire_ids: bool,
    ) -> Result<(), String> {
        if self.clipboard.is_empty() {
            return Ok(());
        }
        if !self.clipboard_fits(offset) {
            return Err("Paste exceeds the document coordinate range".into());
        }
        let mut source = self.clipboard.0.as_ref().clone();
        let count = u32::try_from(
            source.element_ids().len() + self.clipboard.1.len() + source.groups.len(),
        )
        .map_err(|error| error.to_string())?;
        if self.document.next_id.checked_add(count).is_none() {
            return Err("The sheet has no IDs left for pasted objects.".into());
        }
        if labels == PasteLabels::ResolveCollisions {
            resolve_label_collisions(&self.document.parts, &mut source.parts, str::to_owned)?;
        }
        if rename_duplicate_wire_ids {
            resolve_wire_id_collisions(&self.document.wires, &mut source.wires)?;
        }
        let notes = translated_notes(&self.document, &source, offset)?;
        let native = self.validate_paste_target(&source)?;
        let independent = self.reattach_labels(&self.clipboard.1, offset)?;
        Self::offset_selection(&mut source, notes, offset, native)?;
        let pasted_groups = self
            .document
            .plan_group_paste(&source, self.clipboard.1.len())?;
        self.remember();
        self.document.selection.clear();
        let mut packages = BTreeMap::new();
        for part in source.parts.iter().cloned() {
            self.paste_part(
                &source,
                part,
                labels == PasteLabels::AssignNew,
                native,
                &mut packages,
            );
        }
        self.paste_wires(&source);
        self.document
            .paste_virtual_labels(&self.clipboard.0, independent);
        for mut shape in source.shapes.iter().cloned() {
            shape.id = self.pasted_id(&source, shape.id);
            self.document.shapes.push(shape);
        }
        for mut note in source.notes.iter().cloned() {
            note.id = self.pasted_id(&source, note.id);
            self.document.notes.push(note);
        }
        for block in &source.title_blocks {
            if let Some(anchor) = block.data.moved_anchor(offset.x, offset.y) {
                let id = self.pasted_id(&source, block.id);
                let mut data = block.data.clone();
                data.anchor = anchor;
                data.alignment = 0;
                self.document
                    .title_blocks
                    .push(super::TitleBlock { id, data });
            }
        }
        for picture in &source.pictures {
            if let Some(anchor) = picture.moved_anchor(offset.x, offset.y) {
                let id = self.pasted_id(&source, picture.id);
                self.document.pictures.push(super::Picture {
                    id,
                    anchor,
                    image: picture.image.clone(),
                });
            }
        }
        for group in pasted_groups {
            let id = self.document.take_id();
            debug_assert_eq!(id, group.id);
            self.document.groups.push(group);
        }
        Ok(())
    }

    /// Returns whether the target is native after checking format compatibility.
    fn validate_paste_target(&self, source: &Document) -> Result<bool, String> {
        let native = std::iter::once(&self.document)
            .chain(self.outer.iter().map(|frame| &frame.document))
            .any(|document| document.native_source().is_some());
        if native && self.clipboard.has_virtual_labels() {
            return Err("Paste virtual connections into a TIARA draft (.tsm).".into());
        }
        if native && !source.groups.is_empty() {
            return Err("Paste schematic groups into a TIARA draft (.tsm).".into());
        }
        if !native && source.has_bom_values() {
            return Err(
                "Paste components with bill of materials parameters into a native circuit (.tsc)."
                    .into(),
            );
        }
        if !native && source.has_unmapped_module_names() {
            return Err("Paste custom module names into a native circuit (.tsc).".into());
        }
        if !native
            && source.parts.iter().any(|part| {
                part.editable_fault()
                    .is_some_and(|fault| fault != schematic_file::ComponentFault::Normal)
            })
        {
            return Err(
                "Paste components with saved passive faults into a native circuit (.tsc).".into(),
            );
        }
        Ok(native)
    }

    fn paste_wires(&mut self, source: &Document) {
        let mut groups = BTreeMap::new();
        for mut wire in source.wires.iter().cloned() {
            wire.id = self.pasted_id(source, wire.id);
            if let Some(identifier) = &mut wire.identifier {
                identifier.group = *groups.entry(identifier.group).or_insert(wire.id);
            }
            self.document.wires.push(wire);
        }
    }

    fn pasted_id(&mut self, source: &Document, original: Id) -> Id {
        let id = self.document.take_id();
        if let Some(record) = source.native_paste_records.get(&original) {
            self.document
                .native_paste_records
                .insert(id, record.clone());
        }
        self.document.selection.insert(id);
        id
    }

    fn paste_part(
        &mut self,
        source: &Document,
        mut part: Part,
        assign_new_label: bool,
        native: bool,
        packages: &mut BTreeMap<u32, u32>,
    ) {
        let id = self.pasted_id(source, part.id);
        // Even a single pasted gate starts a fresh package, never a link to the original.
        if let Some(package) = crate::library_symbol::package_mut(&mut part) {
            package.instance = *packages
                .entry(package.instance)
                .or_insert_with(|| id.number());
        }
        let class = source.native_component_class(part.id);
        if let Some(class) = class {
            self.document.native_classes.insert(id, class);
        }
        if let Some(body) = source.macro_body(part.id) {
            self.document.macro_bodies.insert(id, body.clone());
        }
        if assign_new_label && (class.is_none() || !part.label.is_empty()) {
            part.label = self.next_label(part.reference_prefix());
        }
        if !native {
            part.native_bom = None;
        }
        // A newly placed stock part has a verified model but no source
        // record until first save. Its native writer rebuilds the template.
        let new_stock =
            native && (part.native_bom_parameters().is_some() || part.editable_fault().is_some());
        if !new_stock && source.native_paste_record(part.id).is_none() {
            // TSM timing data survives a draft-to-draft move. Only an actual
            // native template can transfer that evidence to a TSC sheet.
            if native || !class.is_some_and(|tag| part.retains_timing(tag)) {
                part.native_origin = NativeOrigin::Unverified;
                part.native_digital = None;
            }
            part.native_linear_model = None;
            part.native_startup_field = None;
        }
        part.id = id;
        self.document.parts.push(part);
    }

    fn offset_selection(
        source: &mut Document,
        notes: Vec<Note>,
        offset: Point,
        native: bool,
    ) -> Result<(), String> {
        let shift = |at: Point| at.moved(offset.x, offset.y);
        for part in &mut source.parts {
            part.at = shift(part.at);
        }
        for wire in &mut source.wires {
            wire.from = shift(wire.from);
            wire.to = shift(wire.to);
        }
        for shape in &mut source.shapes {
            if !shape.can_move(offset.x, offset.y) {
                return Err("Paste exceeds the shape coordinate range.".into());
            }
            shape.translate(offset.x, offset.y);
        }
        source.notes = notes;
        if native {
            offset_native_records(source).map_err(|error| error.to_string())?;
        }
        Ok(())
    }
}

fn template_nets(document: &Document, selected: &BTreeSet<Id>) -> Vec<Vec<(Id, String)>> {
    // Include wire identities and unpinned native components too. A missing
    // link to a selected dangling stub would be invisible in a pin-only check.
    let mut starts = BTreeMap::<Point, Vec<Id>>::new();
    for wire in document.wires.iter().filter(|w| selected.contains(&w.id)) {
        starts.entry(wire.from).or_default().push(wire.id);
    }
    let unpinned = document
        .parts
        .iter()
        .filter(|part| selected.contains(&part.id) && part.pins.is_empty())
        .map(|part| part.id)
        .collect::<BTreeSet<_>>();
    let mut groups = Vec::new();
    for mut net in crate::netlist::nets(document) {
        net.pins.retain(|(id, _)| selected.contains(id));
        for id in net.parts.iter().filter(|id| unpinned.contains(id)) {
            net.pins.push((*id, String::new()));
        }
        for point in net.places {
            if let Some(ids) = starts.remove(&point) {
                net.pins
                    .extend(ids.into_iter().map(|id| (id, String::new())));
            }
        }
        if net.pins.len() > 1 {
            net.pins.sort_unstable();
            groups.push(net.pins);
        }
    }
    groups.sort_unstable();
    groups
}

fn validate_template(document: &Document) -> Result<(), String> {
    if document.parts.len() < 2 {
        return Err("Select at least two components for a template.".into());
    }
    if let Some(error) = document.virtual_connection_errors().first() {
        return Err(format!(
            "Include the target of every template connection. {error}"
        ));
    }
    if document.parts.iter().any(|part| {
        document.is_jumper(part)
            // Templates have always allowed the common circuit reference.
            // Named returns, like other global rails, cannot be isolated.
            || (crate::library_symbol::power_label(part).is_some()
                && !(part.kind == "GND" && part.value.is_empty() && crate::draft_symbols::power_marker(part)))
            || !crate::library_symbol::supplies(part).is_empty()
    }) {
        return Err("Templates cannot isolate global jumpers, power labels or hidden supplies. Use explicit wires or local net labels.".into());
    }
    Ok(())
}

fn isolate_template_names(destination: &Document, incoming: &mut Document) -> Result<(), String> {
    if incoming.virtual_labels.is_empty() {
        return Ok(());
    }
    let existing = destination.virtual_connections().0;
    let labels = incoming.virtual_connections().0;
    let rails = destination
        .parts()
        .iter()
        .filter(|part| destination.is_power_marker(part))
        .filter_map(|part| crate::library_symbol::power_label(part).map(|(_, name)| name));
    let used: BTreeSet<_> = existing
        .iter()
        .filter_map(LabelStatus::net_name)
        .chain(rails)
        .collect();
    let mut reserved: BTreeSet<String> = used
        .iter()
        .copied()
        .chain(labels.iter().filter_map(LabelStatus::net_name))
        .map(str::to_owned)
        .collect();
    let mut replacements = BTreeMap::new();
    for (entry, status) in incoming.virtual_labels.iter_mut().zip(&labels) {
        let Some(name) = status.net_name().filter(|name| used.contains(name)) else {
            continue;
        };
        let replacement = match replacements.entry(name) {
            std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::btree_map::Entry::Vacant(entry) => entry.insert(
                (2..=u32::MAX)
                    .map(|n| format!("{name}_{n}"))
                    .find(|candidate| reserved.insert(candidate.clone()))
                    .ok_or("No available name for a template net.")?,
            ),
        };
        let prefix = if entry.label.starts_with('@') {
            "@"
        } else {
            ""
        };
        entry.label = format!("{prefix}{replacement}");
    }
    if !incoming.valid_virtual_labels() {
        return Err("A renamed template net is too long or invalid. Shorten its label.".into());
    }
    Ok(())
}

fn resolve_label_collisions(
    existing: &[Part],
    incoming: &mut [Part],
    key: fn(&str) -> String,
) -> Result<(), String> {
    let mut used: BTreeSet<_> = existing.iter().map(|part| key(&part.label)).collect();
    let mut first_available = BTreeMap::new();
    for part in incoming {
        if part.label.is_empty() || used.insert(key(&part.label)) {
            continue;
        }
        let designator = part.reference_prefix();
        let start = first_available.entry(designator.to_owned()).or_insert(1);
        let (number, label) = (*start..i32::MAX)
            .map(|number| (number, format!("{designator}{number}")))
            .find(|(_, label)| used.insert(key(label)))
            .ok_or("No available number for a pasted component label.")?;
        *start = number + 1;
        part.label = label;
    }
    Ok(())
}

fn wire_names(wires: &[Wire]) -> impl Iterator<Item = &str> {
    wires
        .iter()
        .filter_map(|wire| wire.identifier.as_ref())
        .filter(|id| !id.name.is_empty())
        .map(|id| id.name.as_str())
}

fn resolve_wire_id_collisions(existing: &[Wire], incoming: &mut [Wire]) -> Result<(), String> {
    let existing = wire_names(existing).collect::<BTreeSet<_>>();
    let mut reserved: BTreeSet<String> = existing
        .iter()
        .copied()
        .chain(wire_names(incoming))
        .map(str::to_owned)
        .collect();
    let mut replacements = BTreeMap::new();
    let mut candidates = (1..=u32::MAX).map(|number| format!("Wire_{number}"));
    for identifier in incoming
        .iter_mut()
        .filter_map(|wire| wire.identifier.as_mut())
    {
        if !existing.contains(identifier.name.as_str()) {
            continue;
        }
        let name = match replacements.entry(identifier.group) {
            std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::btree_map::Entry::Vacant(entry) => entry.insert(
                candidates
                    .find(|name| reserved.insert(name.clone()))
                    .ok_or("No available identifier for a pasted wire.")?,
            ),
        };
        identifier.name.clone_from(name);
    }
    Ok(())
}

fn offset_native_records(source: &mut Document) -> Result<(), Error> {
    let records = &mut source.native_paste_records;
    for part in &mut source.parts {
        if let Some(record) = records.get_mut(&part.id) {
            *record = Arc::new(schematic_file::place_clipboard_component(record, part)?);
        }
    }
    for wire in &mut source.wires {
        if let Some(record) = records.get_mut(&wire.id) {
            *record = Arc::new(schematic_file::place_clipboard_wire(record, wire)?);
        }
    }
    for note in &mut source.notes {
        if let Some(record) = records.get_mut(&note.id) {
            *record = Arc::new(schematic_file::place_clipboard_note(record, note)?);
        }
    }
    Ok(())
}

fn translated_notes(
    destination: &Document,
    source: &Document,
    offset: Point,
) -> Result<Vec<Note>, String> {
    let mut used = destination
        .notes
        .iter()
        .filter(|note| note.kind == NoteKind::Output)
        .filter_map(|note| note.marker.map(|marker| marker.subtype))
        .collect::<BTreeSet<_>>();
    let shift = |at: Point| at.moved(offset.x, offset.y);
    let mut notes = source.notes.clone();
    for note in &mut notes {
        note.at = shift(note.at);
        if let Some(marker) = &mut note.marker {
            marker.reference = shift(marker.reference);
            if note.kind == NoteKind::Output && !used.insert(marker.subtype) {
                marker.subtype = (0..100)
                    .find(|slot| used.insert(*slot))
                    .ok_or("All 100 output marker slots are in use")?;
            }
        }
    }
    Ok(notes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schematic_document::{ShapeKind, WireKind};
    use crate::schematic_file::EmbeddedPicture;

    #[test]
    fn mixed_selection_pastes_into_another_sheet_with_new_ids_and_one_undo()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut source = Sheet::default();
        let part = source.place("R", Point::new(1, 2));
        let wire = source
            .draw_wire(Point::new(1, 2), Point::new(1, 8), WireKind::Wire)
            .ok_or("Missing wire")?;
        let shape = source
            .draw_shape(ShapeKind::Rectangle, Point::new(3, 4), Point::new(6, 8))
            .ok_or("Missing rectangle")?;
        let text = source.write_equation_text("x=1".into(), Point::new(2, 3))?;
        let image = EmbeddedPicture::from_gif(b"GIF89a\x01\0\x01\0")?;
        let picture = source.load_picture([5, -3], image.clone());
        source.write_text("Separate".into(), Point::new(60, 92));
        source.clear_selection();
        for id in [part, wire, shape, text, picture] {
            source.select(id, true);
        }
        source.capture_selection()?;
        assert_eq!(source.clipboard().anchor(), Point::new(0, -1));

        let mut target = Sheet::default();
        target.place("R", Point::new(-8, -8));
        let prior = target.document().clone();
        target.set_clipboard(source.clipboard().clone());
        assert!(target.paste_selection_checked(Point::new(4096, 0)).is_err());
        assert!(target.document().same_contents(&prior));
        target.paste_selection_checked(Point::new(10, -5))?;
        let pasted = target.document();
        assert_eq!(pasted.parts()[1].label, "R2");
        assert_eq!(pasted.parts()[1].at, Point::new(11, -3));
        assert_eq!(pasted.wires()[0].from, pasted.parts()[1].at);
        assert_eq!(pasted.wires()[0].to, Point::new(11, 3));
        assert_eq!(pasted.shapes()[0].from, Point::new(13, -1));
        assert_eq!(pasted.notes().len(), 1);
        assert_eq!(pasted.notes()[0].text, "x=1");
        assert_eq!(
            pasted.notes()[0].text_format,
            source.document().notes()[0].text_format
        );
        assert_eq!(pasted.pictures()[0].native_anchor(), [85, -43]);
        assert_eq!(pasted.pictures()[0].image(), &image);
        assert_eq!(pasted.selection.len(), 5);
        let pasted = pasted.clone();
        target.undo();
        assert!(target.document().same_contents(&prior));
        target.redo();
        assert!(target.document().same_contents(&pasted));
        target.paste_selection_checked(Point::new(20, 0))?;
        assert_eq!(target.document().parts()[2].label, "R3");
        assert!(target.document().selection.is_disjoint(&pasted.selection));
        Ok(())
    }

    #[test]
    fn a_cut_without_components_pastes_both_marker_terminals_and_reserves_output_slots()
    -> Result<(), String> {
        let mut source = Sheet::default();
        source
            .place_analysis_marker(NoteKind::Output, Point::new(0, 0), Point::new(0, 2))
            .ok_or("Missing output")?;
        let shape = source
            .draw_shape(ShapeKind::Line, Point::new(2, 1), Point::new(2, 2))
            .ok_or("Missing line")?;
        source.select(shape, true);
        source
            .capture_cut_selection()
            .map_err(|error| error.to_string())?;
        assert!(source.document().is_empty());
        source.undo();
        assert_eq!(source.document().notes().len(), 1);
        assert_eq!(source.document().shapes().len(), 1);

        let mut target = Sheet::default();
        target
            .place_analysis_marker(NoteKind::Output, Point::new(3, 5), Point::new(4, 5))
            .ok_or("Missing existing output")?;
        target.set_clipboard(source.clipboard().clone());
        target.paste_selection_checked(Point::new(8, -2))?;
        let notes = target.document().notes();
        assert_eq!(notes[1].at, Point::new(8, -2));
        let marker = notes[1].marker.ok_or("Clipboard lost its output marker")?;
        assert_eq!(marker.reference, Point::new(8, 0));
        assert_eq!(marker.subtype, 1);
        assert_eq!(target.document().shapes().len(), 1);
        Ok(())
    }
}
