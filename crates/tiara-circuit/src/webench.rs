//! Select a native schematic from a WEBENCH package without extracting files.
use crate::{schematic_document::Document, schematic_file::Tsc};
use std::io::{Error, Result, Write};
use tiara_format_ports::{Export, ExportMapper, Import, ImportMapper};
use tiara_format_webench_archive::Project;

/// An unspecified path requires a unique TSC on import and writes design.tsc on export.
#[derive(Debug, Default)]
pub struct Webench<'a> {
    pub path: Option<&'a str>,
}

impl ImportMapper<Project, Document> for Webench<'_> {
    type Error = Error;
    fn to_model(&self, project: &Project) -> Result<Document> {
        Tsc.to_model(&project.circuit(self.path)?)
            .map_err(Error::other)
    }
}
impl ExportMapper<Document, Project> for Webench<'_> {
    type Error = Error;
    fn to_record(&self, doc: &Document) -> Result<Project> {
        Project::from_circuit(
            self.path.unwrap_or("design.tsc"),
            &Tsc.to_record(doc).map_err(Error::other)?,
        )
    }
}
impl Import<Document> for Webench<'_> {
    type Error = Error;
    fn import(&self, bytes: &[u8]) -> Result<Document> {
        self.to_model(&Project::parse(bytes)?)
    }
}
impl Export<Document> for Webench<'_> {
    type Error = Error;
    fn export(&self, doc: &Document, out: &mut dyn Write) -> Result<()> {
        out.write_all(self.to_record(doc)?.encode())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiara_format_webench_archive::File;
    #[test]
    fn native_documents_must_be_selected_when_multiple_are_present() -> Result<()> {
        let adapter = Webench::default();
        let doc = crate::schematic_file::new_document().map_err(Error::other)?;
        let mut bytes = Vec::new();
        adapter.export(&doc, &mut bytes)?;
        let reopened = adapter.import(&bytes)?;
        let left = Tsc.to_record(&doc).map_err(Error::other)?;
        let right = Tsc.to_record(&reopened).map_err(Error::other)?;
        assert_eq!(left.records, right.records);
        let mut contents = Vec::new();
        Tsc.export(&doc, &mut contents).map_err(Error::other)?;
        let package = Project::pack(
            &[
                File {
                    path: "a.tsc".into(),
                    contents: contents.clone(),
                },
                File {
                    path: "dir/b.tsc".into(),
                    contents,
                },
            ],
            b"",
        )?;
        assert!(adapter.to_model(&package).is_err());
        Webench {
            path: Some("dir/b.tsc"),
        }
        .to_model(&package)?;
        Ok(())
    }
}
