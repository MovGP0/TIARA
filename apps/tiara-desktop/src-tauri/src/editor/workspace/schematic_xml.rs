use super::{OpenDocument, Snapshot, Workspace};
use tiara_circuit::schematic_document::{Document, Sheet};

impl Workspace {
    pub(crate) fn check_import_owner(&self, owner: &str) -> Result<(), String> {
        if self.active().interactive_owner() != owner {
            return Err("The active schematic changed. Start import again.".into());
        }
        Ok(())
    }

    pub(crate) fn adopt_import(
        &mut self,
        owner: &str,
        unnamed: String,
        document: Document,
    ) -> Result<Snapshot, String> {
        self.check_import_owner(owner)?;
        let mut editor = self.fresh_editor();
        editor.sheet = Sheet::imported(document);
        editor.refresh_symbol_projection();
        editor.refresh_automatic_rules();
        self.stop_interactive();
        self.open.push(OpenDocument { editor, unnamed });
        self.active = self.open.len() - 1;
        Ok(self.snapshot())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn xml_cannot_claim_a_different_tab_or_overwrite_a_stale_target()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut workspace = Workspace::default();
        let sheet = workspace.new_document(true);
        let owner = workspace.active().interactive_owner();
        let export =
            workspace.prepare_xml(sheet.picture_source.as_deref().ok_or("missing drawing")?)?;
        let bytes = export.encode()?;
        let path = super::super::super::editor_tests::test_file("preserve.xml")?;
        std::fs::write(&path, b"old")?;
        let next = workspace.new_document(false);
        assert!(export.write(&workspace, &path, &bytes).is_err());
        assert!(
            workspace
                .adopt_import(&owner, "other".into(), Document::default())
                .is_err()
        );
        assert_eq!(workspace.snapshot().document_id, next.document_id);
        workspace.active_mut().path = Some(path.clone());
        workspace.activate(&sheet.document_id)?;
        assert!(
            export
                .write(&workspace, &path, &bytes)
                .is_err_and(|e| e.contains("open circuit"))
        );
        assert!(
            export
                .write(&workspace, &path.with_extension("tsm"), &bytes)
                .is_err()
        );
        assert_eq!(std::fs::read(&path)?, b"old");
        std::fs::remove_file(path)?;
        Ok(())
    }
}
