//! Template payloads use the same validated formats as drafts and native
//! selections. Neither storage nor preview needs access to a system clipboard.
use super::{SchematicClipboard, Snapshot, Workspace};
use tiara_circuit::{schematic_document::Sheet, schematic_file};
use tiara_core::macro_file;
use tiara_format_ports::Export;

const DRAFT: &[u8] = b"TSM\x01";
const NATIVE: &[u8] = b"TSC\x01";

impl Workspace {
    pub(crate) fn capture_template(&self, owner: &str) -> Result<(Vec<u8>, usize, usize), String> {
        self.check_template_owner(owner)?;
        let editor = self.active();
        let selection = editor.sheet.template_selection()?;
        let document = selection.document();
        let mut data;
        if editor.native_file {
            data = NATIVE.to_vec();
            data.extend(
                schematic_file::encode_clipboard(&selection)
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
            schematic_file::decode_clipboard(payload, Some(&mut editor.symbols))
                .map_err(|why| format!("Cannot read this native template: {why}"))?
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

fn decode_draft(payload: &[u8]) -> Result<SchematicClipboard, String> {
    let model = macro_file::decode(payload)
        .map_err(|why| format!("Cannot read this draft template: {why}"))?;
    let mut sheet = Sheet::holding(model.circuit);
    sheet.select_all();
    sheet.capture_selection().map_err(|why| why.to_string())?;
    Ok(sheet.clipboard().clone())
}

#[cfg(test)]
mod tests;
