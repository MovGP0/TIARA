//! An immutable analysis input owned by one exact editor document.
use super::{AnalysisCommand, AnalysisRequest, NetlistEditorDocument};
use crate::editable_netlist::{self, Diagnostic, Program};
use std::path::PathBuf;

#[derive(Debug)]
pub struct AnalysisRun {
    request: AnalysisRequest,
    file: PathBuf,
    generation: u64,
    source_revision: u64,
}

impl AnalysisRun {
    /// Bind an editor action to the source acknowledged by the host.
    ///
    /// # Errors
    /// Reject unacknowledged edits and replaced documents.
    pub fn capture(
        document: &NetlistEditorDocument,
        command: AnalysisCommand,
        generation: u64,
        text: String,
    ) -> Result<Self, String> {
        if generation != document.reset_generation || text != document.editor.text {
            return Err("The netlist source changed before analysis.".into());
        }
        Ok(Self {
            request: AnalysisRequest::new(command, text),
            file: document.file_name.clone(),
            generation,
            source_revision: document.editor.source_revision(),
        })
    }

    #[must_use]
    pub const fn request(&self) -> &AnalysisRequest {
        &self.request
    }

    #[must_use]
    pub fn is_current(&self, document: &NetlistEditorDocument) -> bool {
        self.generation == document.reset_generation
            && self.source_revision == document.editor.source_revision()
            && self.file == document.file_name
            && self.request.source == document.editor.text
    }

    /// Run the DC nodal voltage command on this exact captured draft.
    ///
    /// # Errors
    /// Reject a mismatched analysis or any compiler or solver diagnostic.
    pub fn dc_nodal_voltages(&self) -> Result<Vec<editable_netlist::NodeVoltage>, Diagnostic> {
        if self.request.command != AnalysisCommand::DcNodalVoltages
            || self.request.result_route != super::AnalysisResultRoute::ShowResultForm
        {
            return Err(Diagnostic {
                bytes: 0..0,
                message: "Expected a DC nodal voltage request.".into(),
            });
        }
        self.compile()?.dc_nodal_voltages()
    }

    /// Compute small-signal phasors for the captured draft at one frequency.
    ///
    /// # Errors
    /// Reject mismatched commands, invalid frequencies and unsolvable decks.
    pub fn ac_nodal_voltages(
        &self,
        hertz: f64,
    ) -> Result<Vec<editable_netlist::AcNodeVoltage>, Diagnostic> {
        if self.request.command != AnalysisCommand::AcNodalVoltages
            || self.request.result_route != super::AnalysisResultRoute::ShowResultForm
        {
            return Err(Diagnostic {
                bytes: 0..0,
                message: "Expected an AC nodal voltage request.".into(),
            });
        }
        self.compile()?.ac_nodal_voltages(hertz)
    }

    /// Execute an authored DC sweep or request settings for this exact input.
    ///
    /// # Errors
    /// Reject mismatched commands, invalid settings and incomplete sweep families.
    pub fn dc_transfer(
        &self,
        settings: Option<&crate::analysis_request::DcTransferSettings>,
    ) -> Result<editable_netlist::DcTransfer, Diagnostic> {
        if self.request.command != AnalysisCommand::DcTransferCharacteristic
            || self.request.result_route != super::AnalysisResultRoute::DcTransfer
        {
            return Err(Diagnostic {
                bytes: 0..0,
                message: "Expected a DC transfer request.".into(),
            });
        }
        self.compile()?.dc_transfer(settings)
    }

    /// Run Temperature Analysis for this exact editor draft.
    ///
    /// # Errors
    /// Rejects a mismatched request or invalid source, settings or response.
    pub fn temperature(
        &self,
        settings: Option<&crate::analysis_request::TemperatureSettings>,
    ) -> Result<editable_netlist::TemperatureRun, Diagnostic> {
        if self.request.command != AnalysisCommand::Temperature
            || self.request.result_route != super::AnalysisResultRoute::Temperature
        {
            return Err(Diagnostic {
                bytes: 0..0,
                message: "Expected a temperature analysis request.".into(),
            });
        }
        self.compile()?.temperature(settings)
    }

    /// Evaluate the bound noise request on this exact editor draft.
    ///
    /// # Errors
    /// Return a located deck or solver diagnostic, or reject a mismatched request.
    pub fn noise(&self) -> Result<editable_netlist::NoiseRun, Diagnostic> {
        if self.request.command != AnalysisCommand::Noise
            || self.request.result_route != super::AnalysisResultRoute::Noise
        {
            return Err(Diagnostic {
                bytes: 0..0,
                message: "Expected a noise analysis request.".into(),
            });
        }
        self.compile()?.noise()
    }

    /// Execute an authored AC sweep or request settings for this exact input.
    ///
    /// # Errors
    /// Reject mismatched commands, invalid settings and incomplete sweeps.
    pub fn ac_transfer(
        &self,
        settings: Option<&crate::analysis_request::AcTransferSettings>,
    ) -> Result<editable_netlist::AcTransfer, Diagnostic> {
        if self.request.command != AnalysisCommand::AcTransferCharacteristic
            || self.request.result_route != super::AnalysisResultRoute::AcResults
        {
            return Err(Diagnostic {
                bytes: 0..0,
                message: "Expected an AC transfer request.".into(),
            });
        }
        self.compile()?.ac_transfer(settings)
    }

    /// Integrate the captured draft or ask for missing timing settings.
    ///
    /// # Errors
    /// Reject mismatched commands, invalid settings and incomplete runs.
    pub fn transient(
        &self,
        settings: Option<&crate::analysis_request::TransientSettings>,
    ) -> Result<editable_netlist::TransientRun, Diagnostic> {
        self.transient_with_omissions(settings).map(|p| p.0)
    }

    /// Run the captured transient and report requested times that had
    /// unbounded line responses.
    ///
    /// # Errors
    /// Reject mismatched commands, invalid settings and incomplete runs.
    pub fn transient_with_omissions(
        &self,
        settings: Option<&crate::analysis_request::TransientSettings>,
    ) -> Result<(editable_netlist::TransientRun, Vec<f64>), Diagnostic> {
        if self.request.command != AnalysisCommand::Transient
            || self.request.result_route != super::AnalysisResultRoute::Transient
        {
            return Err(Diagnostic {
                bytes: 0..0,
                message: "Expected a transient request.".into(),
            });
        }
        self.compile()?.transient_with_omissions(settings)
    }

    /// Compile inside the worker using only the captured editor input.
    ///
    /// # Errors
    /// Report malformed or unsupported cards at their original byte ranges.
    pub fn compile(&self) -> Result<Program, Diagnostic> {
        editable_netlist::compile(&self.request.source)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::netlist_editor::{EditorCompileKind, compile_request};
    use crate::netlist_viewer::{ReplaceMode, SearchOptions, replace_matches};

    const SOURCE: &str = "Divider\nV9 a 0 2\nR7 a 0 1k\n.END";
    const DC: AnalysisCommand = AnalysisCommand::DcNodalVoltages;
    fn setup() -> (NetlistEditorDocument, AnalysisRun) {
        let mut doc = NetlistEditorDocument::default();
        doc.load("a.cir".into(), SOURCE.into());
        let run = AnalysisRun::capture(&doc, DC, doc.reset_generation, SOURCE.into()).unwrap();
        (doc, run)
    }

    #[test]
    fn ac_and_dc_requests_cannot_be_interchanged() {
        let (doc, dc) = setup();
        let ac = AnalysisRun::capture(
            &doc,
            AnalysisCommand::AcNodalVoltages,
            doc.reset_generation,
            SOURCE.into(),
        )
        .unwrap();
        assert!(ac.dc_nodal_voltages().is_err());
        assert!(dc.ac_nodal_voltages(1e3).is_err());
        assert!((ac.ac_nodal_voltages(1e3).unwrap()[0].magnitude - 2.).abs() < 1e-12);
    }

    #[test]
    fn exact_source_survives_selection_and_save_but_never_edit_then_undo() {
        let (mut doc, run) = setup();
        let request = compile_request(&doc, EditorCompileKind::Compile);
        assert!(AnalysisRun::capture(&doc, DC, doc.reset_generation, "different".into()).is_err());
        assert!(AnalysisRun::capture(&doc, DC, 0, SOURCE.into()).is_err());
        doc.editor.select_all();
        doc.editor.mark_saved();
        assert!(run.is_current(&doc));
        doc.editor.record_editor_text("Changed".into());
        assert!(!run.is_current(&doc));
        assert!(doc.editor.undo());
        assert_eq!(doc.editor.text, SOURCE);
        assert!(!run.is_current(&doc));
        assert!(request.compile(&doc).is_err());
        assert_eq!(run.compile().unwrap().netlist.title, "Divider");
    }

    #[test]
    fn replacing_all_or_reopening_the_same_text_never_reactivates_an_old_run() {
        let (mut doc, run) = setup();
        replace_matches(
            &mut doc.editor,
            &SearchOptions {
                query: "1k".into(),
                replacement: "2k".into(),
                replace_mode: ReplaceMode::All,
                ..SearchOptions::default()
            },
        );
        assert!(doc.editor.undo());
        assert!(!run.is_current(&doc));
        let (mut doc, run) = setup();
        for path in ["b.cir", "a.cir"] {
            let save = doc.plan_save_as(path.into());
            doc.complete_save(&save);
            assert!(!run.is_current(&doc));
        }
        let (mut doc, run) = setup();
        doc.load("a.cir".into(), SOURCE.into());
        assert!(!run.is_current(&doc));
    }
}
