//! Interpreter draws share one grid and a page in the active result notebook.
use super::{AnalysisRun, AnalysisStatus, Editor, NodalSamples, RunTable, next_result_id};
use tiara_core::interpreter::{Bindings, Trace};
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
        traces: Vec<Trace>,
    ) -> Result<AnalysisStatus, String> {
        if self.interactive_owner() != owner {
            return Err("The active circuit changed while the Interpreter was drawing.".into());
        }
        let first = traces.first().ok_or("Draw produced no curves.")?;
        let x_label = label(&cfg.parameter_name, &cfg.parameter_unit);
        let y_label = label(&cfg.result_name, &cfg.result_unit);
        let mut columns = vec![x_label.clone()];
        let mut rows: Vec<_> = first.points.iter().map(|point| vec![point[0]]).collect();
        let mut curves = Vec::with_capacity(traces.len());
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
            columns.push(trace.label.clone());
            curves.push(Curve {
                name: trace.label,
                points: trace.points.into_iter().map(Some).collect(),
            });
        }
        let time = cfg.parameter_name.eq_ignore_ascii_case("t") && cfg.parameter_unit == "s";
        let result = AnalysisRun {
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
            title: "Interpreter".into(),
            engine: "Interpreter",
            summary: format!("{} curves · {} samples", curves.len(), rows.len()),
            domain: if time { "time" } else { "sweep" },
            table: RunTable { columns, rows },
            plots: Some(vec![Plot {
                title: "Interpreter",
                x_label,
                y_label,
                logarithmic: cfg.drawing_type == 1,
                logarithmic_y: false,
                curves,
            }]),
        };
        self.result_pages.publish(result)?;
        Ok(self.analysis_status())
    }
}
