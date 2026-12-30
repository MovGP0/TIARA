//! Computed and reopened timing diagrams share one representation, including
//! independent, nonuniform transition times and editable display ranges.
use std::collections::BTreeMap;

use tiara_circuit::pulse_level::PulseLevel;
use tiara_circuit::schematic_document::Document;
use tiara_core::diagram_axis::AxisRange;
use tiara_core::diagram_persistence::tdr::{
    self, AxisMode, ChartAxisFormatting, ChartFont, ChartPen, CoordinateMode, CurveView,
    DigitalState, DigitalTransition, NewChartAxis, NewChartCoordinates, NewChartCurve,
    NewChartPage, NewDigitalChannel, NewDigitalSamples,
};
use tiara_core::digital_timing_dialog::{Message, TimingForm};
use tiara_simulation::digital_solver::timing::{self, TimingResult};

use super::{AnalysisRun, Editor, PreparedResultArchive, project_pages};
use crate::ComponentLibrary;

mod bus;
mod route;

#[cfg(test)]
mod tests;

pub struct PreparedTiming {
    owner: PreparedResultArchive,
    document: Document,
    classes: BTreeMap<String, String>,
    end: f64,
    ideal: bool,
}

impl Editor {
    pub(crate) fn digital_timing_form(&self) -> TimingForm {
        TimingForm::new(self.digital_settings)
    }

    pub(crate) fn prepare_digital_timing(
        &mut self,
        library: &ComponentLibrary,
        end_time: &str,
        ideal: bool,
    ) -> Result<PreparedTiming, String> {
        let mut form = self.digital_timing_form();
        form.update(Message::EndTimeChanged(end_time.trim().to_owned()));
        form.update(Message::IdealComponentsToggled(ideal));
        form.update(Message::Accept);
        let error = form.first_error().map(ToString::to_string);
        if !form.query_close() {
            return Err(error.unwrap_or_else(|| "Enter a valid end time.".into()));
        }
        self.digital_settings = form.committed();
        let document = self.sheet.document();
        Ok(PreparedTiming {
            owner: self.prepare_result_archive(),
            classes: library.logic_classes(document)?,
            document: document.clone(),
            end: self.digital_settings.end_time_seconds,
            ideal: self.digital_settings.ideal_components,
        })
    }
}

type TimingPages = (PreparedResultArchive, Vec<AnalysisRun>);

impl PreparedResultArchive {
    pub(crate) fn system_verilog(
        self,
        source: &str,
        top: &str,
        end: &str,
    ) -> Result<(TimingPages, String), String> {
        let seconds = tiara_formats::numeric_format::parse_engineering_number(end.trim())
            .map_err(|_| "Enter the SystemVerilog end time in seconds, for example 80n.")?;
        let run =
            tiara_simulation::system_verilog::simulate(source, top, timing::picoseconds(seconds)?)?;
        let bytes = encode_named(&run.timing, b"SystemVerilog Test Bench")
            .map_err(|why| why.to_string())?;
        let mut pages = project_pages(None, bytes)?;
        for page in &mut pages {
            page.engine = "Built-in SystemVerilog simulator";
            page.summary = run.report.lines().take(2).collect::<Vec<_>>().join(" · ");
        }
        Ok(((self, pages), run.report))
    }
}

impl PreparedTiming {
    pub(crate) fn execute(self) -> Result<TimingPages, String> {
        let result = timing::analyze(
            &self.document,
            &|kind| self.classes.get(kind).cloned(),
            self.end,
            self.ideal,
        )?;
        self.pages(&result)
    }

    pub(crate) fn execute_debug(self) -> Result<(TimingPages, Option<timing::DebugTrace>), String> {
        let (result, trace) = timing::analyze_debug(
            &self.document,
            &|kind| self.classes.get(kind).cloned(),
            self.end,
            self.ideal,
        )?;
        Ok((self.pages(&result)?, trace))
    }

    fn pages(self, result: &TimingResult) -> Result<TimingPages, String> {
        let bytes = encode(result).map_err(|error| error.to_string())?;
        let mut pages = project_pages(None, bytes)?;
        for page in &mut pages {
            page.engine = "Built-in digital timing solver";
            let mode = if self.ideal {
                "ideal components"
            } else {
                "model propagation delays"
            };
            page.summary = format!(
                "{} signals, {mode}",
                result.lanes.len() + result.buses.len()
            );
        }
        Ok((self.owner, pages))
    }
}

#[allow(clippy::cast_precision_loss)] // Input is bounded to 53 bits by the timing adapter.
fn seconds(ps: u64) -> f64 {
    ps as f64 / 1e12
}

const fn axis(caption: &str, orientation: u8, upper: f64) -> NewChartAxis<'_> {
    let font = ChartFont {
        family: b"Arial",
        color: 0,
        size_points: 10,
        style_flags: 0,
    };
    NewChartAxis {
        caption,
        unit_suffix: if orientation == 0 { b"s)" } else { b"" },
        orientation,
        mode: AxisMode::Linear,
        current_range: AxisRange::new(0.0, upper),
        saved_range: AxisRange::new(0.0, upper),
        formatting: ChartAxisFormatting {
            divisions: 10,
            number_format: 1,
            divide_by_factor: 1.0,
            precision: 3,
            caption_font: font,
            number_font: font,
        },
    }
}

const fn state(level: PulseLevel) -> DigitalState {
    match level {
        PulseLevel::Low => DigitalState::Low,
        PulseLevel::High => DigitalState::High,
        PulseLevel::DontCare => DigitalState::Indeterminate,
        PulseLevel::HighImpedance => DigitalState::HighImpedance,
    }
}

fn lane_transitions(
    result: &TimingResult,
    lane: &timing::Lane,
) -> std::io::Result<Vec<DigitalTransition>> {
    let edges = result
        .nets
        .get(&lane.net)
        .filter(|edges| !edges.is_empty())
        .ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!(
                    "Digital timing lane '{}' has no transitions for net {}.",
                    lane.name, lane.net
                ),
            )
        })?;
    // Keep the solver's event order, even for multiple states at the same tick.
    Ok(edges
        .iter()
        .map(|edge| DigitalTransition {
            time: seconds(edge.at_ps),
            state: state(edge.level),
        })
        .collect())
}

fn encode(result: &TimingResult) -> std::io::Result<Vec<u8>> {
    encode_named(result, b"Digital Timing Analysis")
}

fn encode_named(result: &TimingResult, title: &[u8]) -> std::io::Result<Vec<u8>> {
    let traces = result
        .lanes
        .iter()
        .map(|lane| lane_transitions(result, lane))
        .collect::<std::io::Result<Vec<_>>>()?;
    let mut axes = vec![axis("Time (", 0, seconds(result.end_ps))];
    let mut channels = Vec::new();
    let mut curves = Vec::new();
    let mut grids = Vec::new();
    let buses = result
        .buses
        .iter()
        .map(|group| bus::Trace::new(result, group))
        .collect::<std::io::Result<Vec<_>>>()?;
    let scalar = result
        .lanes
        .iter()
        .zip(&traces)
        .map(|(lane, trace)| (lane.name.as_str(), NewDigitalSamples::Scalar(trace)));
    let grouped = result
        .buses
        .iter()
        .zip(&buses)
        .map(|(group, trace)| (group.name.as_str(), trace.samples()));
    for (name, samples) in scalar.chain(grouped) {
        let signal_id = u16::try_from(axes.len())
            .map_err(|_| std::io::Error::other("Too many digital lanes"))?;
        let pair = [0, axes.len()];
        axes.push(axis(name, 3, 1.0));
        grids.push(pair);
        channels.push(NewDigitalChannel {
            name,
            signal_id,
            samples,
        });
        curves.push(NewChartCurve {
            provider_id: 1,
            signal_id,
            axes: pair,
            view: CurveView::Digital,
            pen: ChartPen {
                color: 0x00a0_4800,
                style: 0,
                width: 1,
            },
            member_selector: None,
        });
    }
    let provider = tdr::new_digital_provider(1, &channels)?;
    let page = NewChartPage {
        title,
        coordinates: vec![NewChartCoordinates {
            mode: CoordinateMode::DigitalLanes,
            axes,
            curves,
            grids,
        }],
        adjust_x: false,
        adjust_y: false,
    };
    tdr::encode_charts(&[provider.as_object()], &[page])
}
