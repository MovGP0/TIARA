//! Convert a selected `PSpice` project circuit using the existing deck mapper.
use super::{AnalysisKind, AnalysisSelection, DeckAdapter, GeneratedNetlist};
use std::io::{Error, Result, Write};
use tiara_format_ports::{Export, ExportMapper, Import, ImportMapper};
use tiara_format_pspice::PSpice;
use tiara_format_pspice_archive::Project;

#[derive(Debug, Default)]
pub struct PSpiceArchive<'a> {
    pub path: Option<&'a str>,
}

const fn deck() -> DeckAdapter<PSpice> {
    let mut analyses = AnalysisSelection::transient_default();
    analyses.set(AnalysisKind::AcTransfer, true);
    analyses.set(AnalysisKind::DcTransfer, true);
    DeckAdapter {
        dialect: PSpice,
        analyses,
    }
}

impl ImportMapper<Project, GeneratedNetlist> for PSpiceArchive<'_> {
    type Error = Error;
    fn to_model(&self, project: &Project) -> Result<GeneratedNetlist> {
        deck().to_model(&project.deck(self.path)?)
    }
}
impl ExportMapper<GeneratedNetlist, Project> for PSpiceArchive<'_> {
    type Error = Error;
    fn to_record(&self, model: &GeneratedNetlist) -> Result<Project> {
        Project::from_deck(self.path.unwrap_or("design.cir"), &deck().to_record(model)?)
    }
}
impl Import<GeneratedNetlist> for PSpiceArchive<'_> {
    type Error = Error;
    fn import(&self, bytes: &[u8]) -> Result<GeneratedNetlist> {
        self.to_model(&Project::parse(bytes)?)
    }
}
impl Export<GeneratedNetlist> for PSpiceArchive<'_> {
    type Error = Error;
    fn export(&self, model: &GeneratedNetlist, out: &mut dyn Write) -> Result<()> {
        out.write_all(self.to_record(model)?.encode())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn archive_deck_mapping_is_checked_before_output() -> Result<()> {
        let mut model = GeneratedNetlist {
            title: "Divider".into(),
            statements: vec!["R1 1 0 1k".into()],
            libraries: vec!["device.lib".into()],
            ..GeneratedNetlist::default()
        };
        model.analysis.ac_transfer = Some(".AC DEC 10 1 1k".into());
        let mapper = PSpiceArchive {
            path: Some("simulation/main.cir"),
        };
        let mut bytes = Vec::new();
        mapper.export(&model, &mut bytes)?;
        assert_eq!(mapper.import(&bytes)?, model);
        let mut output = Vec::new();
        assert!(
            PSpiceArchive {
                path: Some("../bad.cir")
            }
            .export(&model, &mut output)
            .is_err()
        );
        assert!(output.is_empty());
        Ok(())
    }
}
