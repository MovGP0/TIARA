use super::{
    Acquisition, BTreeMap, CircuitId, DocumentContext, Editor, Engine, InstrumentSession,
    NEXT_INSTANCE, Ordering, Rack, impedance::Bridge,
};
use crate::ComponentLibrary;
use std::path::PathBuf;
use tiara_circuit::{
    schematic_document::Document,
    spice_netlist::{self, Analysis},
};
use tiara_simulation::{digital_solver::timing, instrument::TransientOptions};

#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum InstrumentMode {
    Dc,
    Transient,
    /// Simulated instruments choose sampling times independently of the plot.
    Waveform,
    Quick,
    Digital {
        end_seconds: f64,
        ideal: bool,
    },
    Impedance,
}

#[derive(Debug)]
pub struct InstrumentSetup {
    session: InstrumentSession,
    document: Document,
    native: bool,
    directory: Option<PathBuf>,
    mode: InstrumentMode,
    transient: Option<Analysis>,
    classes: BTreeMap<String, String>,
}

#[derive(Debug)]
pub struct PreparedInstruments {
    pub(super) session: InstrumentSession,
    pub(super) engine: Result<Engine, String>,
}

impl Editor {
    /// Start a new instrument clock. Execute the returned job outside the editor lock.
    ///
    /// # Errors
    /// Refuses unprocessed SPICE commands, ambiguous logic classes or invalid transient settings.
    pub fn prepare_instruments(
        &mut self,
        mode: InstrumentMode,
        library: &ComponentLibrary,
    ) -> Result<InstrumentSetup, String> {
        let document = self.sheet.document();
        if let Some(error) = document.virtual_connection_errors().into_iter().next() {
            return Err(error);
        }
        if document.has_spice_command_data() {
            return Err(tiara_circuit::spice_commands::PROCESSING_UNSUPPORTED.into());
        }
        let session = InstrumentSession {
            circuit: CircuitId(self.document_generation),
            serial: NEXT_INSTANCE.fetch_add(1, Ordering::Relaxed),
        };
        let digital = matches!(mode, InstrumentMode::Digital { .. });
        let job = InstrumentSetup {
            session,
            document: document.clone(),
            native: self.native_file,
            directory: self
                .path
                .as_ref()
                .and_then(|path| path.parent())
                .map(std::path::Path::to_path_buf),
            mode,
            transient: matches!(
                mode,
                InstrumentMode::Transient | InstrumentMode::Quick | InstrumentMode::Waveform
            )
            .then(|| self.analysis_settings.transient.request())
            .transpose()?,
            classes: if digital {
                library.logic_classes(document)?
            } else {
                BTreeMap::new()
            },
        };
        self.instrument_revision = self.instrument_revision.wrapping_add(1);
        self.instruments = Some(Box::new(Rack {
            session,
            context: DocumentContext::capture(self),
            mode,
            engine: None,
            devices: BTreeMap::new(),
        }));
        Ok(job)
    }
}

impl InstrumentSetup {
    #[must_use]
    pub const fn session(&self) -> InstrumentSession {
        self.session
    }

    #[must_use]
    pub fn execute(self) -> PreparedInstruments {
        PreparedInstruments {
            session: self.session,
            engine: if matches!(self.mode, InstrumentMode::Impedance) {
                Bridge::new(self.session.circuit, self.document, self.native).map(Engine::Impedance)
            } else {
                self.build()
            },
        }
    }

    fn build(self) -> Result<Engine, String> {
        let circuit = self.session.circuit;
        if let InstrumentMode::Digital { end_seconds, ideal } = self.mode {
            let logic = timing::analyze(
                &self.document,
                &|kind| self.classes.get(kind).cloned(),
                end_seconds,
                ideal,
            )?;
            #[cfg(feature = "desktop")]
            return super::logic::Circuit::new(circuit, self.document, self.classes, logic)
                .map(Box::new)
                .map(Engine::Logic);
            #[cfg(not(feature = "desktop"))]
            return Acquisition::new(circuit, spice_netlist::Netlist::default(), Some(logic))
                .map(Engine::Samples);
        }
        let title = "TIARA instruments";
        let deck = match (self.native, self.transient) {
            (true, Some(request)) => spice_netlist::native_transient_in(
                &self.document,
                title,
                request,
                self.directory.as_deref(),
            )?,
            (true, None) => spice_netlist::native_operating_point(&self.document, title)?,
            (false, request) => {
                let mut deck = spice_netlist::of(&self.document, title);
                if let Some(request) = request {
                    deck.asking = Some(spice_netlist::draft_transient_request(
                        &self.document,
                        request,
                    )?);
                }
                deck
            }
        };
        if !deck.wanting.is_empty() {
            return Err(deck.wanting.join("\n"));
        }
        if matches!(self.mode, InstrumentMode::Dc) {
            return Acquisition::sparse_dc(circuit, deck).map(Engine::Samples);
        }
        let Some(Analysis::TransientConfigured {
            initial_state,
            integration,
            max_step,
            step,
            ..
        }) = &deck.asking
        else {
            return Err("Missing instrument transient settings".into());
        };
        let seconds =
            |value: &str| tiara_core::expression::evaluate(value).map_err(|why| why.to_string());
        let interval = seconds(step)?;
        let explicit_limit = max_step.as_deref().map(seconds).transpose()?;
        let limit = explicit_limit.unwrap_or(interval);
        if !limit.is_finite() || limit <= 0.0 || !interval.is_finite() || interval <= 0.0 {
            return Err("Invalid instrument transient step".into());
        }
        // The thousand intervals across an analysis plot are unrelated to
        // instrument timebases. Honor explicit integration limits in all modes.
        let options = TransientOptions {
            initial_state: *initial_state,
            integration: *integration,
            max_step_seconds: if matches!(self.mode, InstrumentMode::Transient) {
                Some(limit.min(interval))
            } else {
                explicit_limit
            },
        };
        if matches!(self.mode, InstrumentMode::Quick | InstrumentMode::Waveform) {
            // A parallel ammeter would short the load even when the user
            // has only opened a voltmeter on this circuit.
            for (_, kind, port) in spice_netlist::schematic_probes(&self.document) {
                if kind == spice_netlist::ProbeKind::Ammeter {
                    port?;
                }
            }
        }
        if matches!(self.mode, InstrumentMode::Quick) {
            let step_ps = tiara_simulation::instrument::meter_interval_ps(&deck)?;
            return Acquisition::transient(circuit, deck, None, options)
                .map(|clock| Engine::Quick(clock, step_ps));
        }
        if matches!(self.mode, InstrumentMode::Waveform) {
            let interval = tiara_simulation::instrument::meter_interval_ps(&deck);
            let waveform = super::Waveform {
                interval,
                #[cfg(feature = "desktop")]
                counter_interval: tiara_simulation::instrument::counter_interval_ps(&deck),
                #[cfg(feature = "desktop")]
                sweep: super::analysis::Sweep::new(deck.clone()),
            };
            return Acquisition::transient(circuit, deck, None, options)
                .map(|clock| Engine::Waveform(clock, waveform));
        }
        Acquisition::transient(circuit, deck, None, options).map(Engine::Samples)
    }
}
