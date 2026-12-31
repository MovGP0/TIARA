//! Circuit-owned frequency analyses. A rejected or stale result cannot
//! replace Repeat or affect a placed instrument's recorder.
use super::{
    AcTransferSettings, AnalysisRun, Editor, Plan, PreparedAnalysis, RunTable, Spacing, Table,
    ac_response, next_result_id, run_results, spice_netlist, validate_table, value,
};
use serde::Deserialize;
use tiara_instrument_network_analyzer::{Analyzer, NetworkMode, Settings};
use tiara_simulation::{
    instrument::{ChannelId, InstrumentId, Port},
    multisine,
};

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum FrequencyRequest {
    Multisine(multisine::Settings),
    Network {
        sweep: AcTransferSettings,
        analyzer: String,
        mode: NetworkMode,
        entry: usize,
        reference: String,
        #[serde(default)]
        smith: bool,
    },
}

impl Editor {
    pub(super) fn prepare_frequency(
        &self,
        settings: Box<FrequencyRequest>,
    ) -> Result<PreparedAnalysis, String> {
        let title = match &*settings {
            FrequencyRequest::Multisine(_) => "AC Multisine Analysis",
            FrequencyRequest::Network { .. } => "Network Analysis",
        };
        if self.native_file {
            return Err(format!(
                "{title} needs a draft circuit. Native excitation and network port bindings are unavailable."
            ));
        }
        let document = self.sheet.document();
        if matches!(*settings, FrequencyRequest::Multisine(_)) {
            crate::analysis_parameters::check_run(document, false, true)?;
        }
        let netlist = spice_netlist::of(document, title);
        if !netlist.wanting.is_empty() {
            return Err(netlist.wanting.join("\n"));
        }
        Ok(self.capture_plan(Plan::Frequency(settings), title, netlist))
    }
}

impl PreparedAnalysis {
    fn analyzer(&self, label: &str) -> Result<Analyzer, String> {
        let document = self.source.document();
        let mut devices = document.parts().iter().filter(|part| {
            !part.hidden
                && part.kind == "NetworkAnalyzer"
                && part.label.eq_ignore_ascii_case(label.trim())
        });
        let part = devices
            .next()
            .ok_or("Place a Network analyzer and connect both port pairs.")?;
        if devices.next().is_some() {
            return Err(format!("Ambiguous analyzer {label}."));
        }
        let circuit = self.source.circuit();
        let instrument = InstrumentId {
            circuit,
            instance: u64::from(part.id.number()),
        };
        let pins = part.pin_places();
        let node = |key: &str| {
            pins.iter()
                .find(|(name, _)| *name == key)
                .and_then(|(_, at)| spice_netlist::node_at(document, *at))
                .filter(|number| {
                    self.netlist
                        .lines
                        .iter()
                        .any(|line| line.split_whitespace().skip(1).take(2).any(|n| n == number))
                })
                .map(Some)
                .ok_or_else(|| format!("{label} needs a connected {key} terminal."))
        };
        let bind = |channel, positive, negative| {
            circuit.connect(
                ChannelId {
                    instrument,
                    channel,
                },
                Port::Terminals([node(positive)?, node(negative)?]),
            )
        };
        Analyzer::new([bind(1, "P1+", "P1-")?, bind(2, "P2+", "P2-")?])
    }

    pub(super) fn frequency_result(
        &self,
        settings: &FrequencyRequest,
    ) -> Result<AnalysisRun, String> {
        let (table, sweep, unit) = match settings {
            FrequencyRequest::Multisine(setup) => {
                let outputs = spice_netlist::voltage_outputs(self.source.document())?;
                (setup.run(&self.netlist, &outputs)?, &setup.sweep, "")
            }
            FrequencyRequest::Network {
                sweep,
                analyzer,
                mode,
                entry,
                reference,
                smith,
            } => {
                if *smith && *mode != NetworkMode::S {
                    return Err("Smith charts require S parameters.".into());
                }
                let mut device = self.analyzer(analyzer)?;
                if sweep.points.trim().parse::<u16>().is_err() {
                    return Err("Use an integer point count.".into());
                }
                let range = sweep.spice_grid_request()?.setup;
                let reference_ohms = value(reference)?;
                device.configure(Settings {
                    start_hz: range.start,
                    stop_hz: range.stop,
                    points: u32::from(range.points),
                    logarithmic: sweep.sweep_type == Spacing::Logarithmic,
                    reference_ohms,
                    ..Settings::default()
                })?;
                if *smith {
                    return crate::editor::smith::page(
                        self.title.into(),
                        "Built-in solver",
                        reference_ohms,
                        device.smith_rows(&self.netlist)?,
                    );
                }
                let table = device.network_response(&self.netlist, *mode, *entry)?;
                (table, sweep, mode.unit(*entry))
            }
        };
        self.frequency_page(table, sweep, unit)
    }

    fn frequency_page(
        &self,
        table: Table,
        sweep: &AcTransferSettings,
        unit: &str,
    ) -> Result<AnalysisRun, String> {
        validate_table(&table)?;
        if sweep.diagrams.is_empty() {
            return Err("Choose at least one diagram.".into());
        }
        let mut plots = ac_response::plots(&table, sweep)?;
        for plot in &mut plots {
            let ohms = unit == "Ω";
            if !unit.is_empty() {
                match plot.ac_quantity() {
                    Some(ac_response::Quantity::Amplitude) => {
                        plot.y_label = if ohms {
                            "Magnitude [Ω]"
                        } else {
                            "Magnitude [S]"
                        }
                        .into();
                    }
                    Some(ac_response::Quantity::Decibels) => {
                        plot.y_label = if ohms {
                            "Magnitude [dB re 1 Ω]"
                        } else {
                            "Magnitude [dB re 1 S]"
                        }
                        .into();
                    }
                    Some(ac_response::Quantity::Nyquist) => {
                        plot.x_label = if ohms { "Real [Ω]" } else { "Real [S]" }.into();
                        plot.y_label = if ohms {
                            "Imaginary [Ω]"
                        } else {
                            "Imaginary [S]"
                        }
                        .into();
                    }
                    _ => {}
                }
            }
        }
        let summary = format!("{} {unit}", run_results::described(&table));
        Ok(AnalysisRun {
            id: next_result_id(),
            title: self.title.into(),
            summary,
            engine: "Built-in solver",
            domain: "frequency",
            table: RunTable {
                columns: table.columns,
                rows: table.rows,
            },
            plots: Some(plots),
            curve_groups: Vec::new(),
            output_groups: Vec::new(),
            sample_revision: None,
            processing: crate::editor::post_processor::Page::default(),
            curve_width: 0,
            archive: None,
            fourier_series: None,
            noise: None,
            phasor_diagram: None,
            speaker_audio: None,
            nodal: super::NodalSamples::default(),
        })
    }
}
