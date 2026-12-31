use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

use serde::Serialize;
use tiara_simulation::noise::{
    NoiseDiagram, NoiseEngine, NoiseResult, NoiseSettings, PreparedNoise,
};

use super::{
    AnalysisRequest, AnalysisRun, Editor,
    analysis::{RunTable, next_result_id},
    context::DocumentContext,
};

static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoiseDialog {
    session: String,
    settings: NoiseSettings,
    help_available: bool,
}

#[derive(Debug)]
pub(super) struct NoiseSession {
    id: String,
    source: DocumentContext,
    accepted: Option<NoiseSettings>,
}

#[derive(Debug, Clone, Serialize)]
pub(in crate::editor) struct ComputedNoise {
    pub diagram: NoiseDiagram,
    #[serde(skip)]
    pub result: Arc<NoiseResult>,
}

impl Editor {
    /// # Errors
    /// Validates native model and source selection before opening the dialog.
    pub fn open_noise_analysis(&mut self) -> Result<NoiseDialog, String> {
        if self.native_file {
            tiara_circuit::spice_netlist::noise_deck(self.sheet.document())?;
        }
        let session = format!("noise-{}", NEXT_SESSION.fetch_add(1, Ordering::Relaxed));
        self.noise_session = Some(NoiseSession {
            id: session.clone(),
            source: DocumentContext::capture(self),
            accepted: None,
        });
        Ok(NoiseDialog {
            session,
            settings: self.analysis_settings.noise.clone(),
            help_available: true,
        })
    }

    fn noise_session(&self, id: &str, accepted: bool) -> Result<&NoiseSession, String> {
        self.noise_session
            .as_ref()
            .filter(|session| session.id == id && session.accepted.is_some() == accepted)
            .filter(|session| session.source.is_current(self))
            .ok_or_else(|| "The Noise Analysis dialog or its source is no longer current.".into())
    }

    /// # Errors
    /// Refuses invalid settings and dialogs that no longer belong to the active circuit.
    pub fn accept_noise_analysis(
        &mut self,
        id: &str,
        settings: NoiseSettings,
    ) -> Result<(), String> {
        self.noise_session(id, false)?;
        settings.validate_schematic(self.native_file)?;
        self.analysis_settings.noise = settings.clone();
        if let Some(session) = &mut self.noise_session {
            session.accepted = Some(settings);
        }
        Ok(())
    }

    pub fn cancel_noise_analysis(&mut self, id: &str) {
        if self
            .noise_session
            .as_ref()
            .is_some_and(|session| session.id == id)
        {
            self.noise_session = None;
        }
    }

    /// # Errors
    /// Refuses stale, unaccepted and already consumed dialog requests.
    pub fn take_noise_analysis(&mut self, id: &str) -> Result<AnalysisRequest, String> {
        self.noise_session(id, true)?;
        self.noise_session
            .take()
            .and_then(|session| session.accepted)
            .map(|settings| AnalysisRequest::Noise { settings })
            .ok_or_else(|| "Noise Analysis was not accepted.".into())
    }
}

pub(super) fn result_pages(
    prepared: &PreparedNoise,
    settings: &NoiseSettings,
) -> Result<Vec<AnalysisRun>, String> {
    let (engine, spectra) = prepared.run()?;
    let engine = match engine {
        NoiseEngine::BuiltIn => "Built-in solver",
        NoiseEngine::External => "External simulator",
    };
    let result = Arc::new(spectra.summarize(prepared.signal_amplitude())?);
    let views = result.views(&settings.diagrams);
    let omitted = settings.diagrams.contains(&NoiseDiagram::Input)
        && !views.iter().any(|v| v.diagram == NoiseDiagram::Input);
    let warning =
        "Input Noise is unavailable because the transfer gain is zero at one or more samples.";
    if omitted && views.is_empty() {
        return Err(warning.into());
    }
    Ok(views
        .into_iter()
        .map(|view| AnalysisRun {
            processing: super::post_processor::Page::default(),
            id: next_result_id(),
            curve_groups: Vec::new(),
            output_groups: Vec::new(),
            sample_revision: None,
            speaker_audio: None,
            curve_width: 0,
            title: view.plot.title.into(),
            engine,
            summary: {
                let mut summary = tiara_simulation::run_results::described(&view.table);
                if omitted {
                    summary.push(' ');
                    summary.push_str(warning);
                }
                summary
            },
            domain: "frequency",
            table: RunTable {
                columns: view.table.columns,
                rows: view.table.rows,
            },
            plots: Some(vec![view.plot]),
            archive: None,
            fourier_series: None,
            nodal: crate::editor::analysis::NodalSamples::default(),
            phasor_diagram: None,
            noise: Some(ComputedNoise {
                diagram: view.diagram,
                result: Arc::clone(&result),
            }),
        })
        .collect())
}

#[cfg(test)]
mod tests;
