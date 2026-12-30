//! Template payloads use the same validated formats as drafts and native
//! selections. Neither storage nor preview needs access to a system clipboard.
use super::{SchematicClipboard, Snapshot, Workspace};
use crate::editor::Editor;
use tiara_circuit::{
    schematic_document::{Document, PasteLabels, Point, Sheet},
    schematic_file,
};
use tiara_core::macro_file;
use tiara_format_ports::Export;

const DRAFT: &[u8] = b"TSM\x01";
const NATIVE: &[u8] = b"TSC\x01";

impl Workspace {
    /// Decode into a detached editor. Even its symbol cache and selection
    /// are independent of the current circuit and pending clipboard paste.
    fn template_editor(&self, data: &[u8]) -> Result<Editor, String> {
        let mut editor = self.fresh_editor();
        let document = if let Some(payload) = data.strip_prefix(DRAFT) {
            decode_draft(payload)?
                .prepare_template(&Document::default())?
                .document()
                .clone()
        } else if let Some(payload) = data.strip_prefix(NATIVE) {
            // A native selection is an embedded clipboard stream, not a file
            // checkpoint. Paste into an empty TSC to retain its native records.
            let mut sheet =
                Sheet::holding(schematic_file::new_document().map_err(|why| why.to_string())?);
            let selection =
                decode_native(&mut editor, payload)?.prepare_template(sheet.document())?;
            sheet.set_clipboard(selection);
            sheet.paste_selection_with_labels(Point::default(), PasteLabels::Preserve)?;
            schematic_file::validate_write(&sheet).map_err(|why| why.to_string())?;
            editor.native_file = true;
            sheet.project_document()
        } else {
            return Err("Unknown or unsupported template format.".into());
        };
        editor.sheet = Sheet::imported(document);
        editor.sheet.set_faults_enabled(self.faults_enabled);
        editor.refresh_symbol_projection();
        Ok(editor)
    }

    pub(crate) fn preview_template(&self, data: &[u8]) -> Result<Snapshot, String> {
        Ok(self.template_editor(data)?.snapshot())
    }

    pub(crate) fn edit_template(
        &mut self,
        owner: &str,
        data: &[u8],
        name: &str,
    ) -> Result<Snapshot, String> {
        self.check_template_owner(owner)?;
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 80 || name.chars().any(char::is_control) {
            return Err("Choose a valid snippet name.".into());
        }
        // The tab name also supplies a suggested basename to Save As.
        let safe = name.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_");
        let title = format!("Snippet - {safe}");
        let mut editor = self.template_editor(data)?;
        editor.refresh_automatic_rules();
        let mut snapshot = self.append_new_document(editor);
        self.open[self.active].unnamed.clone_from(&title);
        snapshot.name.clone_from(&title);
        snapshot.documents[self.active].name = title;
        Ok(snapshot)
    }

    pub(crate) fn capture_whole_template(
        &self,
        owner: &str,
    ) -> Result<(Vec<u8>, usize, usize), String> {
        self.check_template_owner(owner)?;
        let editor = self.active();
        // Project pending edits inside a nested scope without leaving it or
        // touching the real sheet's undo history, selection or clipboard.
        let mut sheet = Sheet::holding(editor.sheet.project_document());
        sheet.select_all();
        let selection = sheet.template_selection()?;
        if !sheet.document().same_contents(selection.document())
            || sheet.document().opaque_native_text_records() != 0
            || !editor.macro_metadata.name.is_empty()
            || !editor.macro_metadata.label.is_empty()
            || !editor.macro_metadata.parameters.is_empty()
        {
            return Err("This snippet cannot preserve every object or sheet setting. Save the circuit separately.".into());
        }
        Self::encode_template(&selection, editor.native_file)
    }

    pub(crate) fn capture_template(&self, owner: &str) -> Result<(Vec<u8>, usize, usize), String> {
        self.check_template_owner(owner)?;
        let editor = self.active();
        let selection = editor.sheet.template_selection()?;
        Self::encode_template(&selection, editor.native_file)
    }

    fn encode_template(
        selection: &SchematicClipboard,
        native: bool,
    ) -> Result<(Vec<u8>, usize, usize), String> {
        let document = selection.document();
        let mut data;
        if native {
            data = NATIVE.to_vec();
            data.extend(
                schematic_file::encode_clipboard(selection)
                    .map_err(|why| format!("Cannot preserve this native template: {why}"))?,
            );
        } else {
            data = DRAFT.to_vec();
            let model = macro_file::Macro {
                circuit: document.clone(),
                ..macro_file::Macro::default()
            };
            macro_file::Tsm
                .export(&model, &mut data)
                .map_err(|why| format!("Cannot preserve this draft template: {why}"))?;
            let saved = decode_draft(&data[DRAFT.len()..])?;
            if !saved.document().same_contents(document) {
                return Err(
                    "The draft format cannot preserve every selected template object.".into(),
                );
            }
        }
        Ok((data, document.parts().len(), document.wires().len()))
    }

    pub(crate) fn stage_template(&mut self, owner: &str, data: &[u8]) -> Result<Snapshot, String> {
        self.check_template_owner(owner)?;
        let editor = self.active_mut();
        let selection = if let Some(payload) = data.strip_prefix(DRAFT) {
            if editor.native_file {
                return Err("Place this draft template on a TIARA draft (.tsm).".into());
            }
            decode_draft(payload)?
        } else if let Some(payload) = data.strip_prefix(NATIVE) {
            if !editor.native_file {
                return Err("Place this native template on a native circuit (.tsc).".into());
            }
            decode_native(editor, payload)?
        } else {
            return Err("Unknown or unsupported template format.".into());
        };
        let prepared = selection.prepare_template(editor.sheet.document())?;
        Ok(self.stage_selection(prepared, true))
    }

    fn check_template_owner(&self, owner: &str) -> Result<(), String> {
        if self.active().interactive_owner() == owner {
            Ok(())
        } else {
            Err("The template's schematic changed. Select the intended sheet again.".into())
        }
    }
}

fn decode_native(editor: &mut Editor, payload: &[u8]) -> Result<SchematicClipboard, String> {
    schematic_file::decode_clipboard(payload, Some(&mut editor.symbols))
        .map_err(|why| format!("Cannot read this native template: {why}"))
}

fn decode_draft(payload: &[u8]) -> Result<SchematicClipboard, String> {
    let model = macro_file::decode(payload)
        .map_err(|why| format!("Cannot read this draft template: {why}"))?;
    if !model.name.is_empty() || !model.label.is_empty() || !model.parameters.is_empty() {
        return Err("This draft contains macro metadata outside the snippet.".into());
    }
    let mut sheet = Sheet::holding(model.circuit);
    sheet.select_all();
    sheet.capture_selection().map_err(|why| why.to_string())?;
    if !sheet.document().same_contents(sheet.clipboard().document()) {
        return Err("This draft contains sheet settings outside the snippet.".into());
    }
    Ok(sheet.clipboard().clone())
}

#[cfg(test)]
mod tests;
