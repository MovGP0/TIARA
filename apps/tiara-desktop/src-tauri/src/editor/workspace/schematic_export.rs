//! Export a single active electrical sheet without changing the open document.
use super::{DocumentContext, Workspace};
use std::path::Path;
use tiara_circuit::altium_schematic::Mapper;
use tiara_circuit::schematic_xml::Draft;
use tiara_format_altium_schematic::Altium;
use tiara_format_ports::{Export, ExportMapper};
use tiara_format_schematic_xml::Xml;

#[derive(Clone, Copy)]
enum Target {
    Altium,
    Xml,
}
impl Target {
    const fn extension(self) -> &'static str {
        match self {
            Self::Altium => "SchDoc",
            Self::Xml => "xml",
        }
    }
}

pub struct SchematicExport {
    target: Target,
    context: DocumentContext,
    pub(crate) filename: String,
}

impl Workspace {
    pub(crate) fn prepare_altium(&self, source: &str) -> Result<SchematicExport, String> {
        self.prepare_schematic_export(source, Target::Altium)
    }

    pub(crate) fn prepare_xml(&self, source: &str) -> Result<SchematicExport, String> {
        let metadata = &self.active().macro_metadata;
        if !metadata.parameters.is_empty()
            || !metadata.label.is_empty()
            || !metadata.name.is_empty()
        {
            return Err("XML export cannot preserve macro metadata.".into());
        }
        self.prepare_schematic_export(source, Target::Xml)
    }

    fn prepare_schematic_export(
        &self,
        source: &str,
        target: Target,
    ) -> Result<SchematicExport, String> {
        let stem = self.export_stem(source, "schematic export")?;
        let context = DocumentContext::capture(self.active());
        let doc = context.document();
        if matches!(target, Target::Altium) && doc.parts().is_empty() && doc.wires().is_empty() {
            return Err("Altium export needs a component or a wire.".into());
        }
        Ok(SchematicExport {
            context,
            target,
            filename: format!("{stem}.{}", target.extension()),
        })
    }
}

impl SchematicExport {
    // Preflight on a worker before showing the picker, outside the document lock.
    pub(crate) fn encode(&self) -> Result<Vec<u8>, String> {
        let mut bytes = Vec::new();
        let doc = self.context.document();
        match self.target {
            Target::Altium => Mapper
                .to_record(doc)
                .and_then(|sheet| Altium.export(&sheet, &mut bytes)),
            Target::Xml => Draft
                .to_record(doc)
                .and_then(|sheet| Xml.export(&sheet, &mut bytes)),
        }
        .map_err(|why| why.to_string())?;
        Ok(bytes)
    }

    pub(crate) fn write(
        &self,
        workspace: &Workspace,
        path: &Path,
        bytes: &[u8],
    ) -> Result<(), String> {
        if !self.context.is_current(workspace.active()) {
            return Err("The schematic changed. Start schematic export again.".into());
        }
        let extension = self.target.extension();
        if !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case(extension))
        {
            return Err(format!("Choose a .{extension} file for schematic export."));
        }
        workspace.protect_output_path(path)?;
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
    fn changing_sheet_or_destination_before_save_preserves_the_original_file()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut workspace = Workspace::default();
        let sheet = workspace.new_document(true);
        let source = sheet.picture_source.ok_or("no source")?;
        let export = workspace.prepare_altium(&source)?;
        let bytes = export.encode()?;
        let path = super::super::super::editor_tests::test_file("altium-guard.schdoc")?;
        std::fs::write(&path, b"existing")?;
        assert!(
            export
                .write(&workspace, &path.with_extension("tsm"), &bytes)
                .is_err()
        );
        workspace.new_document(true);
        assert!(workspace.prepare_altium(&source).is_err());
        assert!(export.write(&workspace, &path, &bytes).is_err());
        workspace.active_mut().path = Some(path.clone());
        workspace.activate(&sheet.document_id)?;
        assert!(
            export
                .write(&workspace, &path, &bytes)
                .is_err_and(|why| why.contains("open circuit"))
        );
        workspace.edit_schematic(
            Edit::Wire {
                from: Point::new(0, 0),
                to: Point::new(1, 0),
            },
            false,
        )?;
        assert!(
            export
                .write(&workspace, &path, &bytes)
                .is_err_and(|why| why.contains("changed"))
        );
        assert_eq!(std::fs::read(&path)?, b"existing");
        std::fs::remove_file(path)?;
        Ok(())
    }
}
