use serde::Serialize;
use tiara_circuit::schematic_document::{
    Note, Part, PasteLabels, Point, SchematicClipboard, Shape, Wire,
};
use tiara_circuit::schematic_file::EmbeddedPicture;

mod templates;

use super::super::{
    Edit, FormattedNote, PartSymbol, PictureProjection, formatted_text, schematic_pictures, symbols,
};
use super::{Snapshot, Workspace};

#[cfg(any(all(windows, feature = "desktop"), test))]
use std::collections::{BTreeSet, hash_map::DefaultHasher};
#[cfg(any(all(windows, feature = "desktop"), test))]
use std::hash::{Hash, Hasher};

#[cfg(any(all(windows, feature = "desktop"), test))]
pub(super) fn artwork_source(snapshot: &Snapshot) -> Option<String> {
    if snapshot.selected.is_empty() {
        return None;
    }
    let ids = snapshot.selected.iter().copied().collect::<BTreeSet<_>>();
    // Hash the geometry and symbol projection used by the webview. Recheck
    // it after rendering, before a Cut can mutate the source sheet.
    let mut hasher = DefaultHasher::new();
    snapshot.interactive_owner.hash(&mut hasher);
    snapshot.selected.hash(&mut hasher);
    let selected = |id| ids.contains(&id);
    hash_artwork_items(&mut hasher, &snapshot.parts, |part| {
        selected(part.id.number())
    })?;
    hash_artwork_items(&mut hasher, &snapshot.wires, |wire| {
        selected(wire.id.number())
    })?;
    hash_artwork_items(&mut hasher, &snapshot.shapes, |shape| {
        selected(shape.id.number())
    })?;
    hash_artwork_items(&mut hasher, &snapshot.notes, |note| {
        selected(note.id.number())
    })?;
    hash_artwork_items(&mut hasher, &snapshot.title_blocks, |b| selected(b.id))?;
    hash_artwork_items(&mut hasher, &snapshot.pictures, |picture| {
        selected(picture.id)
    })?;
    hash_artwork_items(&mut hasher, &snapshot.symbols, |symbol| selected(symbol.id))?;
    serde_json::to_string(&snapshot.net_names)
        .ok()?
        .hash(&mut hasher);
    Some(format!("{:016x}", hasher.finish()))
}

#[cfg(any(all(windows, feature = "desktop"), test))]
fn hash_artwork_items<T: Serialize>(
    hasher: &mut DefaultHasher,
    items: &[T],
    selected: impl Fn(&T) -> bool,
) -> Option<()> {
    for item in items.iter().filter(|item| selected(item)) {
        serde_json::to_string(item).ok()?.hash(hasher);
    }
    Some(())
}

#[derive(Debug, Default)]
pub(super) struct ClipboardState {
    selection: SchematicClipboard,
    pending: Option<PendingSelection>,
    next_id: u32,
    #[cfg(any(all(windows, feature = "desktop"), test))]
    sequence_at_copy: Option<u32>,
    #[cfg(all(windows, feature = "desktop"))]
    revision: u64,
}

#[derive(Debug)]
struct PendingSelection {
    id: u32,
    owner: String,
    selection: SchematicClipboard,
    duplicate_wire_ids: Vec<String>,
    template: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectionPlacementPreview {
    id: u32,
    anchor: Point,
    parts: Vec<Part>,
    wires: Vec<Wire>,
    shapes: Vec<Shape>,
    notes: Vec<Note>,
    virtual_labels: Vec<super::super::LabelStatus>,
    pictures: Vec<PictureProjection>,
    title_blocks: Vec<super::super::title_blocks::Block>,
    symbols: Vec<PartSymbol>,
    formatted_notes: Vec<FormattedNote>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    duplicate_wire_ids: Vec<String>,
}

impl ClipboardState {
    pub(super) fn has_content(&self) -> bool {
        #[cfg(all(windows, feature = "desktop"))]
        if crate::result_image::schematic_sequence()
            .is_some_and(|sequence| Some(sequence) != self.sequence_at_copy)
        {
            return true;
        }
        !self.selection.is_empty()
    }
}

impl Workspace {
    pub(crate) fn edit_schematic(
        &mut self,
        edit: Edit,
        automatic: bool,
    ) -> Result<Snapshot, String> {
        self.apply_schematic_edit(edit, automatic)
            .map(|(snapshot, _)| snapshot)
    }

    fn apply_schematic_edit(
        &mut self,
        edit: Edit,
        automatic: bool,
    ) -> Result<(Snapshot, bool), String> {
        let captured = matches!(&edit, Edit::Copy {} | Edit::Cut {})
            && self.active().sheet.document().has_selection();
        #[cfg(all(windows, feature = "desktop"))]
        let sequence = captured
            .then(crate::result_image::schematic_sequence)
            .flatten();
        let snapshot = self.edit_at(self.active, edit, automatic)?;
        if captured {
            self.clipboard.selection = self.active().sheet.clipboard().clone();
            #[cfg(all(windows, feature = "desktop"))]
            {
                self.clipboard.sequence_at_copy = sequence;
                self.clipboard.revision = self.clipboard.revision.wrapping_add(1);
            }
        }
        Ok((self.decorate(snapshot), captured))
    }

    pub(super) fn edit_at(
        &mut self,
        index: usize,
        edit: Edit,
        automatic: bool,
    ) -> Result<Snapshot, String> {
        let footprints = matches!(edit, Edit::Footprints { .. });
        let snapshot = self.open[index]
            .editor
            .edit_in_library(edit, automatic, &self.packages)?;
        if footprints {
            // A successful replacement may have read newer catalogue data.
            self.packages.clear();
        }
        Ok(snapshot)
    }

    #[cfg(any(all(windows, feature = "desktop"), test))]
    pub(crate) fn edit_schematic_and_publish(
        &mut self,
        edit: Edit,
        expected_source: Option<&str>,
        publish: impl FnOnce(Result<Vec<u8>, String>) -> Result<(u32, Vec<String>), String>,
    ) -> Result<Snapshot, String> {
        if expected_source.is_some_and(|expected| {
            artwork_source(&self.active().snapshot()).as_deref() != Some(expected)
        }) {
            return Err("The schematic selection changed. Copy or cut it again.".into());
        }
        let (mut snapshot, captured) = self.apply_schematic_edit(edit, false)?;
        if captured {
            let bytes = tiara_circuit::schematic_file::encode_clipboard(&self.clipboard.selection)
                .map_err(|error| error.to_string());
            match publish(bytes) {
                Ok((sequence, notices)) => {
                    self.clipboard.sequence_at_copy = Some(sequence);
                    snapshot.notices.extend(notices);
                }
                Err(error) => snapshot.notices.push(format!(
                    "The selection is available in TIARA. Windows clipboard export failed: {error}"
                )),
            }
        }
        Ok(snapshot)
    }

    #[cfg(all(windows, feature = "desktop"))]
    pub(crate) fn clipboard_context(&self) -> (String, u64, Option<u32>) {
        (
            self.active().interactive_owner(),
            self.clipboard.revision,
            self.clipboard.sequence_at_copy,
        )
    }

    pub(crate) fn stage_clipboard_selection(&mut self) -> Snapshot {
        self.stage_selection(self.clipboard.selection.clone(), false)
    }

    #[cfg(any(all(windows, feature = "desktop"), test))]
    pub(crate) fn stage_external_clipboard_selection(
        &mut self,
        bytes: &[u8],
    ) -> Result<Snapshot, String> {
        let selection = tiara_circuit::schematic_file::decode_clipboard(
            bytes,
            Some(&mut self.active_mut().symbols),
        )
        .map_err(|error| format!("Could not paste the TINA schematic selection: {error}"))?;
        Ok(self.stage_selection(selection, false))
    }

    fn stage_selection(&mut self, selection: SchematicClipboard, template: bool) -> Snapshot {
        if selection.is_empty() {
            return self.snapshot();
        }
        self.clipboard.next_id = self.clipboard.next_id.wrapping_add(1);
        let id = self.clipboard.next_id;
        let editor = self.active_mut();
        let document = selection.document();
        symbols::warm_catalogue(document, &mut editor.symbols);
        let preview = SelectionPlacementPreview {
            id,
            anchor: selection.anchor(),
            parts: document.parts().to_vec(),
            wires: document.wires().to_vec(),
            shapes: document.shapes().to_vec(),
            notes: document.notes().to_vec(),
            virtual_labels: selection.virtual_labels(),
            pictures: schematic_pictures::project(document),
            title_blocks: super::super::title_blocks::project(document),
            symbols: symbols::project_catalogue(document, &editor.symbols),
            formatted_notes: formatted_text::project(document).notes,
            duplicate_wire_ids: selection.duplicate_wire_ids(editor.sheet.document()),
        };
        let owner = editor.interactive_owner();
        self.clipboard.pending = Some(PendingSelection {
            id,
            owner,
            selection,
            duplicate_wire_ids: preview.duplicate_wire_ids.clone(),
            template,
        });
        let mut snapshot = self.snapshot();
        snapshot.pending_selection = Some(preview);
        snapshot
    }

    pub(crate) fn selection_picture(
        &self,
        owner: &str,
        token: u32,
        id: u32,
    ) -> Result<EmbeddedPicture, String> {
        self.pending_selection(owner, token)?
            .selection
            .document()
            .pictures()
            .iter()
            .find(|picture| picture.id.number() == id)
            .map(|picture| picture.image().clone())
            .ok_or_else(|| "The picture is no longer in this clipboard selection.".into())
    }

    pub(crate) fn place_clipboard_selection(
        &mut self,
        owner: &str,
        token: u32,
        at: Point,
        labels: PasteLabels,
        rename_duplicate_wire_ids: Option<bool>,
    ) -> Result<Snapshot, String> {
        let pending = self.pending_selection(owner, token)?;
        let duplicates = pending
            .selection
            .duplicate_wire_ids(self.active().sheet.document());
        if duplicates != pending.duplicate_wire_ids {
            return Err(
                "The destination wire IDs changed. Paste again to review the selection.".into(),
            );
        }
        if !duplicates.is_empty() && rename_duplicate_wire_ids.is_none() {
            return Err(
                "Choose how to handle duplicate wire IDs before placing the selection.".into(),
            );
        }
        let anchor = pending.selection.anchor();
        let dx =
            at.x.checked_sub(anchor.x)
                .ok_or("Paste exceeds the document coordinate range")?;
        let dy =
            at.y.checked_sub(anchor.y)
                .ok_or("Paste exceeds the document coordinate range")?;
        let selection = pending.selection.clone();
        let labels = if pending.template {
            // Templates already carry the fresh names shown in the preview.
            // Never let a regular clipboard preference override their wiring.
            let current = selection.prepare_template(self.active().sheet.document())?;
            if !selection.document().same_contents(current.document()) {
                return Err("Template names changed. Start placement again.".into());
            }
            PasteLabels::Preserve
        } else {
            labels
        };
        let editor = self.active_mut();
        let mut candidate = editor.sheet.clone();
        let previous = candidate.clipboard().clone();
        candidate.set_clipboard(selection);
        let offset = super::super::movement::paste::offset(
            &candidate,
            &mut editor.symbols,
            editor.native_file,
            Point::new(dx, dy),
        )?;
        candidate.paste_selection_with_options(
            offset,
            labels,
            rename_duplicate_wire_ids.unwrap_or(false),
        )?;
        candidate.set_clipboard(previous);
        symbols::warm_catalogue(candidate.document(), &mut editor.symbols);
        let snapshot = editor.accept_sheet(candidate, false)?;
        self.clipboard.pending = None;
        Ok(self.decorate(snapshot))
    }

    pub(crate) fn discard_clipboard_selection(&mut self, owner: &str, token: u32) {
        if self
            .clipboard
            .pending
            .as_ref()
            .is_some_and(|pending| pending.owner == owner && pending.id == token)
        {
            self.clipboard.pending = None;
        }
    }

    fn pending_selection(&self, owner: &str, token: u32) -> Result<&PendingSelection, String> {
        self.clipboard
            .pending
            .as_ref()
            .filter(|pending| {
                pending.id == token
                    && pending.owner == owner
                    && self.active().interactive_owner() == owner
            })
            .ok_or_else(|| "The clipboard selection is no longer active on this sheet.".into())
    }
}

#[cfg(test)]
mod duplicate_references;

#[cfg(test)]
mod tests {
    use super::*;
    use tiara_circuit::schematic_document::{ShapeKind, Sheet, WireKind};
    use tiara_circuit::schematic_file::{self, EmbeddedPicture};

    #[test]
    fn staged_paste_keeps_the_wired_pair_together_and_undo_restores_the_original()
    -> Result<(), String> {
        let mut workspace = Workspace::default();
        for x in [0, 20] {
            workspace.edit_schematic(
                Edit::Place {
                    kind: "R".into(),
                    at: Point::new(x, 0),
                },
                false,
            )?;
        }
        workspace.edit_schematic(
            Edit::Wire {
                from: Point::new(3, 0),
                to: Point::new(17, 0),
            },
            false,
        )?;
        let before = workspace.edit_schematic(Edit::SelectAll {}, false)?;
        workspace.edit_schematic(Edit::Copy {}, false)?;
        let pending = workspace
            .stage_clipboard_selection()
            .pending_selection
            .ok_or("Missing selection")?;
        let placed = workspace.place_clipboard_selection(
            &before.interactive_owner,
            pending.id,
            pending.anchor,
            PasteLabels::AssignNew,
            None,
        )?;
        assert_eq!(placed.parts.len(), 4);
        assert_ne!(placed.parts[2].at, before.parts[0].at);
        assert_eq!(placed.wires[1].from, placed.parts[2].pin_places()[1].1);
        assert_eq!(placed.wires[1].to, placed.parts[3].pin_places()[0].1);
        assert_eq!(
            tiara_circuit::netlist::nets(workspace.active().sheet.document()).len(),
            2
        );
        let undo = workspace.edit_schematic(Edit::Undo {}, false)?;
        assert_eq!(undo.parts, before.parts);
        assert_eq!(undo.wires, before.wires);
        Ok(())
    }

    #[test]
    fn schematic_copy_and_cut_publish_the_selected_objects_with_local_history() -> Result<(), String>
    {
        let mut workspace = Workspace::default();
        let mut attempted = false;
        let empty_copy = workspace.edit_schematic_and_publish(Edit::Copy {}, None, |_| {
            attempted = true;
            Err("An empty selection should not reach Windows".into())
        })?;
        assert!(!attempted && empty_copy.notices.is_empty());

        workspace.active_mut().sheet.place("R", Point::new(1, 2));
        let selected = workspace.edit_schematic(Edit::SelectAll {}, false)?;

        let mut published = Vec::new();
        let copied = workspace.edit_schematic_and_publish(Edit::Copy {}, None, |bytes| {
            published = bytes?;
            Ok((99, Vec::new()))
        })?;
        let selection = schematic_file::decode_clipboard(&published, None)
            .map_err(|error| error.to_string())?;
        assert_eq!(copied.parts, selection.document().parts());
        assert_eq!(copied.notices, selected.notices);
        assert!(copied.can_paste);
        assert_eq!(workspace.clipboard.sequence_at_copy, Some(99));

        let cut = workspace.edit_schematic_and_publish(Edit::Cut {}, None, |bytes| {
            assert_eq!(bytes?, published);
            Err("Another application has the clipboard open".into())
        })?;
        assert!(cut.parts.is_empty() && cut.can_paste && cut.can_undo);
        assert!(cut.notices.iter().any(|message| message.contains("open")));
        let restored = workspace.edit_schematic(Edit::Undo {}, false)?;
        assert_eq!(restored.parts, copied.parts);
        let local = workspace
            .stage_clipboard_selection()
            .pending_selection
            .ok_or("Missing local copy after clipboard failure")?;
        assert_eq!(local.parts, copied.parts);
        Ok(())
    }

    #[test]
    fn unsupported_schematic_copy_keeps_the_local_selection() -> Result<(), String> {
        let mut workspace = Workspace::default();
        workspace.edit_schematic(
            Edit::Shape {
                kind: ShapeKind::Rectangle,
                from: Point::new(3, 5),
                to: Point::new(7, 9),
            },
            false,
        )?;
        workspace.edit_schematic(Edit::SelectAll {}, false)?;
        let selected = artwork_source(&workspace.snapshot()).ok_or("Missing artwork source")?;
        let copied =
            workspace.edit_schematic_and_publish(Edit::Copy {}, Some(&selected), |bytes| {
                assert!(bytes.is_err());
                Ok((88, vec!["Published the selection image.".into()]))
            })?;
        assert!(
            copied.can_paste
                && copied
                    .notices
                    .iter()
                    .any(|message| message.contains("selection image"))
        );
        assert_eq!(workspace.clipboard.sequence_at_copy, Some(88));
        let local = workspace
            .stage_clipboard_selection()
            .pending_selection
            .ok_or("Missing local rectangle")?;
        assert_eq!(local.shapes.len(), 1);
        Ok(())
    }

    #[test]
    fn artwork_from_an_earlier_geometry_cannot_cut_the_same_selection() -> Result<(), String> {
        let mut workspace = Workspace::default();
        workspace.active_mut().sheet.place("R", Point::new(1, 2));
        let original = workspace.edit_schematic(Edit::SelectAll {}, false)?;
        let source = artwork_source(&original).ok_or("Missing artwork source")?;
        let moved = workspace.edit_schematic(Edit::Move { dx: 2, dy: 3 }, false)?;
        assert_eq!(original.selected, moved.selected);
        let mut attempted = false;
        let result = workspace.edit_schematic_and_publish(Edit::Cut {}, Some(&source), |_| {
            attempted = true;
            Ok((90, Vec::new()))
        });
        assert!(result.is_err() && !attempted);
        assert_eq!(workspace.snapshot().parts, moved.parts);
        Ok(())
    }

    #[test]
    fn external_clipboard_selection_uses_placement_and_preserves_local_copy()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut source = Sheet::default();
        let resistor = source.place("R", Point::new(1, 2));
        source.rename(resistor, "R5");
        source
            .draw_wire(Point::new(1, 2), Point::new(1, 7), WireKind::Wire)
            .ok_or("Missing source wire")?;
        source.select_all();
        source.capture_selection()?;
        let bytes = schematic_file::encode_clipboard(source.clipboard())?;

        let mut workspace = Workspace::default();
        workspace.active_mut().sheet.place("C", Point::new(4, 4));
        workspace.edit_schematic(Edit::SelectAll {}, false)?;
        workspace.edit_schematic(Edit::Copy {}, false)?;
        let owner = workspace.new_document(false).interactive_owner;
        let preview = workspace.stage_external_clipboard_selection(&bytes)?;
        let stage = preview
            .pending_selection
            .ok_or("Missing native selection")?;
        assert_eq!(stage.parts[0].label, "R5");
        assert!(preview.parts.is_empty() && !preview.modified && !preview.can_undo);

        assert!(
            workspace
                .stage_external_clipboard_selection(b"invalid")
                .is_err()
        );
        let placed = workspace.place_clipboard_selection(
            &owner,
            stage.id,
            Point::new(10, -5),
            PasteLabels::Preserve,
            None,
        )?;
        assert_eq!(placed.parts[0].at, Point::new(10, -5));
        assert_eq!(placed.wires[0].to, Point::new(10, 0));
        let undone = workspace.edit_schematic(Edit::Undo {}, false)?;
        assert!(undone.parts.is_empty() && undone.wires.is_empty());

        let local = workspace
            .stage_clipboard_selection()
            .pending_selection
            .ok_or("Missing local selection")?;
        assert_eq!(local.parts[0].label, "C1");
        assert!(local.wires.is_empty());
        Ok(())
    }

    #[test]
    fn duplicate_wire_choices_are_required_before_native_placement_and_undo()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut workspace = Workspace::default();
        let document = serde_json::from_value(serde_json::json!({"next_id": 2, "wires": [
            {"id": 1, "from": {"x": 1, "y": 1}, "to": {"x": 3, "y": 1}, "kind": "Wire",
             "identifier": {"group": 1, "name": "OUT", "visible": true}},
            {"id": 2, "from": {"x": 3, "y": 1}, "to": {"x": 3, "y": 4}, "kind": "Wire",
             "identifier": {"group": 1, "name": "OUT", "visible": true}}
        ]}))?;
        workspace.active_mut().sheet = tiara_circuit::schematic_document::Sheet::holding(document);
        workspace.edit_schematic(Edit::SelectAll {}, false)?;
        workspace.edit_schematic(Edit::Copy {}, false)?;
        let owner = workspace.active().interactive_owner();
        let at = Point::new(8, 8);
        for (rename, expected) in [(false, "OUT"), (true, "Wire_1")] {
            let stage = workspace
                .stage_clipboard_selection()
                .pending_selection
                .ok_or("Missing stage")?;
            assert_eq!(stage.duplicate_wire_ids, ["OUT"]);
            assert!(
                workspace
                    .place_clipboard_selection(&owner, stage.id, at, PasteLabels::Preserve, None)
                    .is_err()
            );
            assert_eq!(workspace.snapshot().wires.len(), 2);
            assert!(!workspace.snapshot().can_undo);
            let placed = workspace.place_clipboard_selection(
                &owner,
                stage.id,
                at,
                PasteLabels::Preserve,
                Some(rename),
            )?;
            assert_eq!(placed.wires.len(), 4);
            let new_id = placed.wires[2]
                .identifier
                .as_ref()
                .ok_or("Missing placed ID")?;
            assert_eq!(new_id.name, expected);
            assert_eq!(placed.wires[3].identifier.as_ref(), Some(new_id));
            assert_eq!(placed.net_names.len(), 2);
            assert!(
                placed
                    .net_names
                    .iter()
                    .all(|label| label.visible && label.wire.is_some())
            );
            let restored = workspace.edit_schematic(Edit::Undo {}, false)?;
            assert_eq!(restored.wires.len(), 2);
            assert_eq!(restored.net_names.len(), 1);
        }
        Ok(())
    }

    #[test]
    fn clipboard_placement_honors_the_label_policy_and_undo() -> Result<(), String> {
        let mut workspace = Workspace::default();
        let source = &mut workspace.active_mut().sheet;
        let resistor = source.place("R", Point::new(1, 2));
        source.rename(resistor, "R5");
        let capacitor = source.place("C", Point::new(2, 2));
        source.rename(capacitor, "CFILTER");
        workspace.edit_schematic(Edit::SelectAll {}, false)?;
        workspace.edit_schematic(Edit::Copy {}, false)?;

        let owner = workspace.new_document(false).interactive_owner;
        let target = &mut workspace.active_mut().sheet;
        let existing = target.place("R", Point::new(4, 4));
        target.rename(existing, "R5");
        for (policy, expected) in [
            (PasteLabels::Preserve, "R5"),
            (PasteLabels::ResolveCollisions, "R1"),
        ] {
            let stage = workspace
                .stage_clipboard_selection()
                .pending_selection
                .ok_or("Missing selection preview")?;
            assert_eq!(stage.parts[0].label, "R5");
            let placed = workspace.place_clipboard_selection(
                &owner,
                stage.id,
                Point::new(10, 8),
                policy,
                None,
            )?;
            assert_eq!(
                placed
                    .parts
                    .iter()
                    .map(|part| part.label.as_str())
                    .collect::<Vec<_>>(),
                ["R5", expected, "CFILTER"]
            );
            assert_eq!(
                workspace.edit_schematic(Edit::Undo {}, false)?.parts.len(),
                1
            );
            assert_eq!(
                workspace.edit_schematic(Edit::Redo {}, false)?.parts[1].label,
                expected
            );
            workspace.edit_schematic(Edit::Undo {}, false)?;
        }
        Ok(())
    }

    #[test]
    fn clipboard_selection_is_shared_between_tabs_and_only_placement_adds_history()
    -> Result<(), String> {
        let mut workspace = Workspace::default();
        let source = workspace.new_document(false);
        workspace.edit_schematic(
            Edit::Wire {
                from: Point::new(1, 2),
                to: Point::new(1, 7),
            },
            false,
        )?;
        workspace.edit_schematic(
            Edit::Shape {
                kind: ShapeKind::Rectangle,
                from: Point::new(3, 5),
                to: Point::new(7, 9),
            },
            false,
        )?;
        let image =
            EmbeddedPicture::from_gif(b"GIF89a\x01\0\x01\0").map_err(|error| error.to_string())?;
        workspace
            .active_mut()
            .sheet
            .place_picture(Point::new(3, 5), image.clone())
            .ok_or("Missing picture")?;
        workspace.edit_schematic(Edit::SelectAll {}, false)?;
        workspace.edit_schematic(Edit::Copy {}, false)?;
        let empty = workspace.new_document(false);
        assert!(empty.can_paste);
        let preview = workspace.stage_clipboard_selection();
        let owner = preview.interactive_owner;
        let stage = preview
            .pending_selection
            .ok_or("Clipboard selection was not staged")?;
        assert_eq!(stage.anchor, Point::new(1, 2));
        assert_eq!(
            workspace.selection_picture(&owner, stage.id, stage.pictures[0].id)?,
            image
        );
        assert!(!preview.modified);
        workspace.discard_clipboard_selection(&owner, stage.id);
        assert!(
            workspace
                .place_clipboard_selection(
                    &owner,
                    stage.id,
                    Point::new(10, -5),
                    PasteLabels::ResolveCollisions,
                    None,
                )
                .is_err()
        );
        let stage = workspace
            .stage_clipboard_selection()
            .pending_selection
            .ok_or("Cannot paste again")?;
        assert!(
            workspace
                .place_clipboard_selection(
                    "stale",
                    stage.id,
                    Point::new(10, -5),
                    PasteLabels::ResolveCollisions,
                    None,
                )
                .is_err()
        );
        let placed = workspace.place_clipboard_selection(
            &owner,
            stage.id,
            Point::new(10, -5),
            PasteLabels::ResolveCollisions,
            None,
        )?;
        assert_eq!(placed.wires[0].from, Point::new(10, -5));
        assert_eq!(placed.shapes[0].to, Point::new(16, 2));
        assert!(placed.modified && placed.can_undo);
        assert_eq!(placed.selected.len(), 3);
        let undone = workspace.edit_schematic(Edit::Undo {}, false)?;
        assert!(undone.wires.is_empty() && undone.pictures.is_empty() && undone.shapes.is_empty());
        let original = workspace.activate(&source.document_id)?;
        assert_eq!(original.wires[0].from, Point::new(1, 2));
        Ok(())
    }

    #[test]
    fn external_native_text_keeps_its_font_and_subgrid_position_through_workspace_save()
    -> Result<(), Box<dyn std::error::Error>> {
        use super::super::super::editor_tests::test_file;
        use std::path::Path;

        let source = Path::new(env!("TIARA_TEST_FIXTURES")).join("notes/labels.tsc");
        let destination = test_file("clipboard-native-text-destination.tsc")?;
        schematic_file::write(&destination, &mut Sheet::default())?;
        let mut workspace = Workspace::default();
        let opened = workspace.open(&source)?;
        let title = opened.notes.first().ok_or("Missing native title")?;
        let native = title.native_text.as_ref().ok_or("Missing native style")?;
        workspace.edit_schematic(
            Edit::Select {
                id: Some(title.id.number()),
            },
            false,
        )?;
        workspace.edit_schematic(Edit::Copy {}, false)?;
        let bytes = schematic_file::encode_clipboard(&workspace.clipboard.selection)?;
        let owner = workspace.open(&destination)?.interactive_owner;
        let preview = workspace.stage_external_clipboard_selection(&bytes)?;
        let stage = preview
            .pending_selection
            .ok_or("Missing native text preview")?;
        assert_eq!(stage.notes[0].native_text.as_ref(), Some(native));
        assert!(!preview.modified && !preview.can_undo);
        let at = Point::new(-1, -2);
        let placed = workspace.place_clipboard_selection(
            &owner,
            stage.id,
            at,
            PasteLabels::Preserve,
            None,
        )?;
        assert_eq!(placed.notes[0].at, at);
        workspace.active_mut().save(&destination)?;
        let saved = schematic_file::read(&destination)?;
        std::fs::remove_file(destination)?;
        let title = saved.notes().first().ok_or("Missing reopened title")?;
        assert_eq!((title.text.as_str(), title.at), ("Test bench Δ", at));
        assert_eq!(title.native_text.as_ref(), Some(native));
        Ok(())
    }

    #[test]
    fn a_native_selection_survives_transfer_and_save_in_another_tsc()
    -> Result<(), Box<dyn std::error::Error>> {
        use super::super::super::editor_tests::test_file;

        let from = test_file("clipboard-native-source.tsc")?;
        let to = test_file("clipboard-native-destination.tsc")?;
        let mut source = tiara_circuit::schematic_document::Sheet::default();
        let mut target = tiara_circuit::schematic_document::Sheet::default();
        source.place("R", Point::new(2, 3));
        source
            .draw_wire(Point::new(2, 3), Point::new(2, 8), WireKind::Wire)
            .ok_or("Missing wire")?;
        let image = EmbeddedPicture::from_gif(b"GIF89a\x01\0\x01\0")?;
        source
            .place_picture(Point::new(6, 8), image.clone())
            .ok_or("Missing picture")?;
        schematic_file::write(&from, &mut source)?;
        schematic_file::write(&to, &mut target)?;

        let mut workspace = Workspace::default();
        workspace.open(&from)?;
        workspace.edit_schematic(Edit::SelectAll {}, false)?;
        workspace.edit_schematic(Edit::Copy {}, false)?;
        let destination = workspace.open(&to)?;
        let owner = destination.interactive_owner;
        let stage = workspace
            .stage_clipboard_selection()
            .pending_selection
            .ok_or("Missing native preview")?;
        let placed = workspace.place_clipboard_selection(
            &owner,
            stage.id,
            Point::new(15, 20),
            PasteLabels::ResolveCollisions,
            None,
        )?;
        assert_eq!(placed.parts[0].at, Point::new(15, 20));
        assert_eq!(placed.wires[0].to, Point::new(15, 25));
        workspace.active_mut().save(&to)?;
        let document = schematic_file::read(&to)?;
        std::fs::remove_file(to)?;
        std::fs::remove_file(from)?;
        assert_eq!(document.parts()[0].at, Point::new(15, 20));
        assert_eq!(document.wires()[0].from, document.parts()[0].at);
        assert_eq!(document.pictures()[0].image(), &image);
        Ok(())
    }
}
