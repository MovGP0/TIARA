//! Interpreter draws share one grid. A frequency run publishes the complete
//! amplitude and phase pair or leaves the active notebook untouched.
use super::{AnalysisRun, AnalysisStatus, Editor, NodalSamples, RunTable, next_result_id};
use tiara_core::interpreter::{Bindings, Drawing, Projection, Trace};
use tiara_format_ipr::Configuration;
use tiara_simulation::ac_response::{Curve, Plot};

fn label(name: &str, unit: &str) -> String {
    if unit.is_empty() {
        name.to_owned()
    } else if name.is_empty() {
        unit.to_owned()
    } else {
        format!("{name} [{unit}]")
    }
}

struct Diagram {
    title: &'static str,
    domain: &'static str,
    x_label: String,
    y_label: String,
    logarithmic: bool,
}

impl Diagram {
    fn primary(cfg: &Configuration, drawing: &Drawing) -> Self {
        let time = cfg.parameter_name.eq_ignore_ascii_case("t") && cfg.parameter_unit == "s";
        let (title, y_label) = match drawing.projection {
            Projection::Real => {
                return Self {
                    title: "Interpreter",
                    domain: if time { "time" } else { "sweep" },
                    x_label: label(&cfg.parameter_name, &cfg.parameter_unit),
                    y_label: label(&cfg.result_name, &cfg.result_unit),
                    logarithmic: drawing.logarithmic,
                };
            }
            Projection::Bode => ("Interpreter Bode amplitude", "Amplitude [dB]".to_owned()),
            Projection::Magnitude => {
                // The original Amplitude & Phase preset shares Bode's dB|deg
                // caption. A linear magnitude must never be labelled in dB.
                let unit = cfg.result_unit.split('|').next().unwrap_or_default().trim();
                let unit = if unit.eq_ignore_ascii_case("dB") {
                    ""
                } else {
                    unit
                };
                let name = match cfg.result_name.as_str() {
                    "" | "Out" => "Amplitude",
                    name => name,
                };
                ("Interpreter amplitude", label(name, unit))
            }
        };
        Self {
            title,
            domain: "frequency",
            x_label: "Frequency [Hz]".to_owned(),
            y_label,
            logarithmic: drawing.logarithmic,
        }
    }

    fn page(self, table: RunTable) -> AnalysisRun {
        let curves = table
            .columns
            .iter()
            .enumerate()
            .skip(1)
            .map(|(index, column)| Curve {
                name: column.clone(),
                points: table
                    .rows
                    .iter()
                    .map(|row| {
                        let value = row[index];
                        value.is_finite().then_some([row[0], value])
                    })
                    .collect(),
            })
            .collect::<Vec<_>>();
        let count = curves.len();
        let unit = if count == 1 { "curve" } else { "curves" };
        AnalysisRun {
            id: next_result_id(),
            curve_groups: Vec::new(),
            output_groups: Vec::new(),
            sample_revision: None,
            processing: crate::editor::post_processor::Page::default(),
            speaker_audio: None,
            archive: None,
            fourier_series: None,
            phasor_diagram: None,
            noise: None,
            nodal: NodalSamples::default(),
            curve_width: 0,
            title: self.title.into(),
            engine: "Interpreter",
            summary: format!("{count} {unit} · {} samples", table.rows.len()),
            domain: self.domain,
            table,
            plots: Some(vec![Plot {
                title: self.title,
                x_label: self.x_label,
                y_label: self.y_label,
                logarithmic: self.logarithmic,
                logarithmic_y: false,
                curves,
            }]),
        }
    }
}

impl Editor {
    pub(crate) fn interpreter_bindings(&self) -> Bindings {
        let mut bindings = Bindings::default();
        bindings.bind_circuit(self.sheet.document());
        self.result_pages.bind_curves(&mut bindings);
        bindings
    }

    pub(crate) fn publish_interpreter(
        &mut self,
        owner: &str,
        cfg: &Configuration,
        drawing: &Drawing,
        traces: Vec<Trace>,
    ) -> Result<AnalysisStatus, String> {
        if self.interactive_owner() != owner {
            return Err("The active circuit changed while the Interpreter was drawing.".into());
        }
        let first = traces.first().ok_or("Draw produced no curves.")?;
        let diagram = Diagram::primary(cfg, drawing);
        let columns = std::iter::once(diagram.x_label.clone())
            .chain(traces.iter().map(|trace| trace.label.clone()))
            .collect::<Vec<_>>();
        let make_rows = || {
            first
                .points
                .iter()
                .map(|point| {
                    let mut row = Vec::with_capacity(columns.len());
                    row.push(point[0]);
                    row
                })
                .collect::<Vec<_>>()
        };
        let mut rows = make_rows();
        let mut phase = (drawing.projection != Projection::Real).then(make_rows);
        for trace in traces {
            if trace.points.len() != rows.len() {
                return Err("The Interpreter curves have different lengths.".into());
            }
            for (row, [x, y]) in rows.iter_mut().zip(&trace.points) {
                if row[0].to_bits() != x.to_bits() {
                    return Err("The Interpreter curves have different sample grids.".into());
                }
                row.push(*y);
            }
            match (&mut phase, trace.phase_degrees) {
                (Some(phase), Some(values)) if values.len() == rows.len() => {
                    for (row, value) in phase.iter_mut().zip(values) {
                        row.push(value);
                    }
                }
                (None, None) => {}
                _ => {
                    return Err(
                        "The Interpreter phase samples do not match the amplitude grid.".into(),
                    );
                }
            }
        }
        let primary = diagram.page(RunTable { columns, rows });
        if let Some(rows) = phase {
            let id = primary.id.clone();
            let phase = Diagram {
                title: "Interpreter phase",
                domain: "frequency",
                x_label: "Frequency [Hz]".to_owned(),
                y_label: "Phase [deg]".to_owned(),
                logarithmic: drawing.logarithmic,
            }
            .page(RunTable {
                columns: primary.table.columns.clone(),
                rows,
            });
            self.result_pages.publish_batch(vec![primary, phase])?;
            self.result_pages
                .change(crate::ResultPageAction::Activate { id })?;
        } else {
            self.result_pages.publish(primary)?;
        }
        Ok(self.analysis_status())
    }
}
