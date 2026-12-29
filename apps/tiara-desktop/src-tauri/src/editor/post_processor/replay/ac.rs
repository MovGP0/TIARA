//! An AC source retains the solver's magnitude/phase table unchanged. Only a
//! batch doing arithmetic materializes rectangular samples. Dependent functions
//! read those samples directly, never a displayed projection or rounded label.
use super::{
    AnalysisRun, Arc, Batch, MAX_TABLE_CELLS, Page, RunTable, SavedCurve, Serialize, definition,
    next_result_id,
};
#[cfg(any(feature = "desktop", test))]
use super::{Change, Definition};
use tiara_simulation::{
    ac_response::{self, Curve, Plot},
    curve_formula::ac::{self, Complex64, Output, Signal},
};

#[derive(Debug, Clone, Serialize)]
pub(super) struct Label {
    name: String,
    unit: String,
    complex: bool,
}

#[derive(Debug)]
pub(super) struct Source {
    key: String,
    pairs: Vec<(usize, usize)>,
    logarithmic: bool,
}

impl Source {
    pub(super) const fn width(&self) -> usize {
        self.pairs.len()
    }
}

impl Page {
    pub(in crate::editor) fn ac_source(
        &mut self,
        table: &RunTable,
        key: String,
        transfer_unit: &str,
        logarithmic: bool,
    ) {
        let Ok(pairs) = ac_response::response_column_pairs(&table.columns, &table.rows) else {
            return;
        };
        self.ac_signals = pairs
            .iter()
            .map(|&(column, _)| {
                let name = &table.columns[column];
                let unit = if name.starts_with("V(") {
                    "V"
                } else {
                    transfer_unit
                };
                Label {
                    name: name.clone(),
                    unit: unit.into(),
                    complex: true,
                }
            })
            .collect();
        self.ac = Some(Arc::new(Source {
            key,
            pairs,
            logarithmic,
        }));
    }

    pub(in crate::editor) const fn is_ac(&self) -> bool {
        self.ac.is_some()
    }

    pub(in crate::editor) fn key<'a>(&'a self, domain: &'a str) -> &'a str {
        self.ac
            .as_ref()
            .map_or(domain, |source| source.key.as_str())
    }
}

pub(super) struct Grid {
    hz: Vec<f64>,
    signals: Vec<Signal>,
}

impl Grid {
    fn new(run: &AnalysisRun, source: &Source) -> Self {
        let rows = &run.table.rows;
        let signals = source
            .pairs
            .iter()
            .zip(&run.processing.ac_signals)
            .map(|(&(mag, phase), label)| Signal {
                name: label.name.clone(),
                unit: label.unit.clone(),
                complex: true,
                values: rows
                    .iter()
                    .map(|row| Complex64::from_polar(row[mag], row[phase].to_radians()))
                    .collect(),
            })
            .collect();
        Self {
            hz: rows.iter().map(|row| row[0]).collect(),
            signals,
        }
    }

    fn evaluate(
        &self,
        value: &super::Definition,
        page: &Page,
        generated: usize,
    ) -> Result<Output, String> {
        let output = ac::evaluate(value, &self.hz, &self.signals)?;
        if generated.saturating_add(cells(&output.signal)) > MAX_TABLE_CELLS {
            return Err("The calculated AC curves exceed the sample limit.".into());
        }
        for &index in &output.inputs {
            let name = &self.signals[index].name;
            if page.failed.contains(&name.to_ascii_lowercase()) {
                return Err(format!("{name} conflicts with a failed saved function."));
            }
        }
        Ok(output)
    }

    fn bind(
        &self,
        curve: &mut SavedCurve,
        inputs: &[usize],
        width: usize,
        bind: bool,
    ) -> Result<(), String> {
        let mut keys = vec!["axis:frequency".to_owned()];
        for &index in inputs {
            let signal = &self.signals[index];
            let name = signal.name.to_ascii_lowercase();
            keys.push(if index < width {
                format!("signal:{name}:{}", signal.unit)
            } else {
                format!("function:{name}")
            });
        }
        if bind {
            curve.inputs = keys;
        } else if !curve.inputs.is_empty() && curve.inputs != keys {
            return Err(
                "The AC input signals or units changed. Check the expression before rebinding it."
                    .into(),
            );
        }
        Ok(())
    }
}

const fn cells(signal: &Signal) -> usize {
    signal
        .values
        .len()
        .saturating_mul(if signal.complex { 3 } else { 2 })
}

impl Batch {
    pub(super) fn record_ac(&mut self, mut curve: SavedCurve, bind: bool) -> Result<(), String> {
        let source = self
            .source
            .processing
            .ac
            .as_deref()
            .ok_or("Missing AC source.")?;
        let grid = self
            .grid
            .get_or_insert_with(|| Grid::new(&self.source, source));
        let Output { signal, inputs } =
            grid.evaluate(&definition(&curve), &self.source.processing, self.generated)?;
        grid.bind(&mut curve, &inputs, source.width(), bind)?;
        let plot = diagram(&self.source, &grid.hz, &signal, source.logarithmic);
        self.generated += cells(&signal);
        let page = &mut self.source.processing;
        page.ac_signals.push(Label {
            name: signal.name.clone(),
            unit: signal.unit.clone(),
            complex: signal.complex,
        });
        page.children.insert(curve.name.clone(), plot.id.clone());
        page.definitions.push(curve);
        self.plots.push(plot);
        grid.signals.push(signal);
        Ok(())
    }

    #[cfg(any(feature = "desktop", test))]
    pub(super) fn preview_ac(&mut self, value: &Definition) -> Result<Change, String> {
        let page = &self.source.processing;
        let source = page.ac.as_deref().ok_or("Missing AC source.")?;
        let grid = self
            .grid
            .get_or_insert_with(|| Grid::new(&self.source, source));
        let signal = grid.evaluate(value, page, self.generated)?.signal;
        let points = grid
            .hz
            .iter()
            .zip(&signal.values)
            .map(|(&hz, v)| [hz, v.re])
            .collect();
        let imaginary = signal
            .complex
            .then(|| signal.values.iter().map(|v| v.im).collect());
        Ok(Change::Preview(super::super::Response::Preview {
            points,
            unit: Some(signal.unit),
            imaginary,
            logarithmic: Some(source.logarithmic),
        }))
    }
}

fn diagram(run: &AnalysisRun, hz: &[f64], signal: &Signal, logarithmic: bool) -> AnalysisRun {
    let name = &signal.name;
    let label = |text: &str| {
        if signal.unit.is_empty() {
            text.to_owned()
        } else {
            format!("{text} [{}]", signal.unit)
        }
    };
    let mut columns = vec!["frequency".to_owned()];
    let mut curves = Vec::new();
    let mut project = |name: String, sample: fn(&Complex64) -> f64| {
        columns.push(label(&name));
        curves.push(Curve {
            name,
            points: hz
                .iter()
                .zip(&signal.values)
                .map(|(&x, v)| Some([x, sample(v)]))
                .collect(),
        });
    };
    if signal.complex {
        project(format!("Real({name})"), |v| v.re);
        project(format!("Imag({name})"), |v| v.im);
    } else {
        project(name.clone(), |v| v.re);
    }
    let rows = hz
        .iter()
        .zip(&signal.values)
        .map(|(&x, v)| {
            if signal.complex {
                vec![x, v.re, v.im]
            } else {
                vec![x, v.re]
            }
        })
        .collect();
    AnalysisRun {
        id: next_result_id(),
        title: format!("AC - {name}"),
        summary: format!("{} samples from {}", hz.len(), run.title),
        domain: "frequency",
        engine: run.engine,
        curve_width: run.curve_width,
        processing: Page {
            trajectory: true,
            ..Page::default()
        },
        table: RunTable { columns, rows },
        plots: Some(vec![Plot {
            title: "AC function",
            x_label: "Frequency [Hz]".into(),
            y_label: label(name),
            logarithmic,
            logarithmic_y: false,
            curves,
        }]),
        sample_revision: None,
        speaker_audio: None,
        archive: None,
        phasor_diagram: None,
        fourier_series: None,
        noise: None,
        curve_groups: Vec::new(),
        output_groups: Vec::new(),
        nodal: crate::editor::analysis::NodalSamples::default(),
    }
}
