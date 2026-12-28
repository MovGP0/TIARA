//! Interpreter snapshot of the current notebook. Number each quantity in page
//! and trace order, independent of the active page, captions and row grouping.
use std::collections::BTreeMap;

use tiara_core::interpreter::Bindings;
use tiara_simulation::ac_response::{Plot, Quantity};

use super::{AnalysisRun, ResultPage, ResultPages};

const MAX_CURVES: usize = 1_024;
const MAX_SAMPLES: usize = 1_000_000;

impl ResultPages {
    pub(in crate::editor) fn bind_curves(&self, bindings: &mut Bindings) {
        let mut snapshot = Snapshot {
            bindings,
            counts: BTreeMap::new(),
            curves_left: MAX_CURVES,
            samples_left: MAX_SAMPLES,
        };
        for page in &self.entries {
            if snapshot.curves_left == 0 {
                break;
            }
            snapshot.page(page);
        }
    }
}

struct Snapshot<'a> {
    bindings: &'a mut Bindings,
    counts: BTreeMap<&'static str, usize>,
    curves_left: usize,
    samples_left: usize,
}

impl Snapshot<'_> {
    fn next_name(&mut self, prefix: &'static str) -> String {
        self.curves_left -= 1;
        let ordinal = self.counts.entry(prefix).or_default();
        *ordinal += 1;
        format!("{prefix}{ordinal}")
    }

    fn page(&mut self, page: &ResultPage) {
        let run = &page.run;
        if let Some(archive) = &run.archive {
            for (title, axis, curve) in archive.analog_curves().take(self.curves_left) {
                self.curve(
                    ("AR_result", "x"),
                    &format!("{} · {title} · {axis}", page.name),
                    &curve.name,
                    curve.points.iter().copied(),
                );
            }
        } else if let Some(plots) = &run.plots {
            // AC tables contain raw magnitude/phase pairs. Bind the actual
            // projections, including phase unwrapping, units and missing points.
            for plot in plots {
                if self.curves_left == 0 {
                    break;
                }
                let Some(kind) = projection(run, plot) else {
                    continue;
                };
                let origin = format!("{} · {}", page.name, plot.title);
                for curve in plot.curves.iter().take(self.curves_left) {
                    self.curve(kind, &origin, &curve.name, curve.points.iter().copied());
                }
            }
        } else if run.domain == "point" {
            // Every column is a reading. There is no independent variable.
            if let [row] = run.table.rows.as_slice() {
                for (column, &value) in run.table.columns.iter().zip(row).take(self.curves_left) {
                    let name = self.next_name("DC_point");
                    self.bindings
                        .variable(&name, value, &format!("{} · {column}", page.name));
                }
            }
        } else {
            let kind = match run.domain {
                "time" => ("TR_result", "t"),
                "sweep" if run.engine != "Built-in logic solver" => ("DC_result", "x"),
                _ => return,
            };
            for (index, column) in run
                .table
                .columns
                .iter()
                .enumerate()
                .skip(1)
                .take(self.curves_left)
            {
                let points = run
                    .table
                    .rows
                    .iter()
                    .map(|row| Some([*row.first()?, *row.get(index)?]));
                self.curve(kind, &page.name, column, points);
            }
        }
    }

    fn curve(
        &mut self,
        (prefix, parameter): (&'static str, &str),
        page: &str,
        label: &str,
        points: impl ExactSizeIterator<Item = Option<[f64; 2]>>,
    ) {
        let name = self.next_name(prefix);
        // Check before copying, and never truncate a trace or interpolate
        // through a region dropped to fit the budget.
        if points.len() > self.samples_left {
            self.bindings.unavailable(&name, "Open results exceed the Interpreter limit of 1,000,000 samples. Close unused result pages and try again.");
            return;
        }
        self.samples_left -= points.len();
        self.bindings.curve(
            &name,
            parameter,
            &format!("{page} · {label}"),
            points.collect(),
        );
    }
}

fn projection(run: &AnalysisRun, plot: &Plot) -> Option<(&'static str, &'static str)> {
    if run.engine == "Interpreter" {
        let parameter = match run.domain {
            "time" => "t",
            "frequency" => "f",
            _ => "x",
        };
        return Some(("IP_result", parameter));
    }
    if run.fourier_series.is_some() || run.title == "Fourier Spectrum" {
        return Some(("FT_result", "f"));
    }
    if run.noise.is_some() {
        return Some(("Noise_result", "f"));
    }
    let prefix = match plot.ac_quantity()? {
        Quantity::Amplitude => "AC_Ampli",
        Quantity::Phase => "AC_Phase",
        Quantity::Decibels => "AC_Bode",
        Quantity::Delay => "AC_Group_delay",
        // A parametric locus is not a single-valued function of frequency.
        Quantity::Nyquist => return None,
    };
    Some((prefix, "f"))
}

#[cfg(test)]
mod tests;
