//! Whole-sheet capture identity and the final atomic write boundary.
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::Path;

use super::{Snapshot, Workspace};

pub(super) fn picture_source(sheet: &Snapshot) -> Option<String> {
    if sheet.parts.is_empty()
        && sheet.wires.is_empty()
        && sheet.shapes.is_empty()
        && sheet.notes.is_empty()
        && sheet.pictures.is_empty()
        && sheet.title_blocks.is_empty()
    {
        return None;
    }
    // A picture belongs to one sheet and its projected drawing, independent
    // of the camera, selected objects, pending placement and undo history.
    let mut hasher = DefaultHasher::new();
    sheet.document_id.hash(&mut hasher);
    sheet.interactive_owner.hash(&mut hasher);
    sheet.name.hash(&mut hasher);
    serde_json::to_vec(&(
        &sheet.parts,
        &sheet.wires,
        &sheet.shapes,
        &sheet.notes,
        &sheet.pictures,
        &sheet.title_blocks,
        &sheet.symbols,
        &sheet.net_names,
        &sheet.formatted_notes,
    ))
    .ok()?
    .hash(&mut hasher);
    Some(format!("{:016x}", hasher.finish()))
}

impl Workspace {
    pub(crate) fn picture_name(&self, source: &str) -> Result<String, String> {
        self.export_stem(source, "Export Picture")
    }

    pub(super) fn export_stem(&self, source: &str, action: &str) -> Result<String, String> {
        let sheet = self.snapshot();
        if sheet.picture_source.as_deref() != Some(source) {
            return Err(format!("The schematic changed. Start {action} again."));
        }
        let stem = Path::new(&sheet.name)
            .file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or("Schematic");
        Ok(stem.to_owned())
    }

    pub(crate) fn write_picture(
        &self,
        source: &str,
        path: &Path,
        bytes: &[u8],
    ) -> Result<(), String> {
        self.picture_name(source)?;
        self.protect_output_path(path)?;
        tiara_formats::atomic_file::write(path, bytes)
            .map_err(|why| format!("{}: {why}", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Edit;
    use tiara_circuit::schematic_document::Point;

    #[test]
    fn picture_write_requires_the_same_drawing_and_owner_but_ignores_selection()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut workspace = Workspace::default();
        let sheet = workspace.new_document(false);
        assert!(sheet.picture_source.is_none());
        let wire = |x| Edit::Wire {
            from: Point::new(x, 2),
            to: Point::new(x, 7),
        };
        let drawn = workspace.edit_schematic(wire(1), false)?;
        let source = drawn.picture_source.ok_or("no picture")?;
        workspace.edit_schematic(Edit::SelectAll {}, false)?;
        workspace.picture_name(&source)?;
        let path = super::super::super::editor_tests::test_file("sheet-picture.png")?;
        workspace.write_picture(&source, &path, b"first")?;
        workspace.new_document(false);
        workspace.edit_schematic(wire(1), false)?;
        assert!(
            workspace
                .write_picture(&source, &path, b"other tab")
                .is_err()
        );
        workspace.activate(&sheet.document_id)?;
        workspace.edit_schematic(wire(2), false)?;
        assert!(workspace.write_picture(&source, &path, b"changed").is_err());
        assert_eq!(std::fs::read(&path)?, b"first");
        std::fs::remove_file(path)?;
        Ok(())
    }
}
