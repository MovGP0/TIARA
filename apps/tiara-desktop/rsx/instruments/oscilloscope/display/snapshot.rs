//! Project a single capture into the main display and every linked pane.
//! The wire snapshot contains samples, not SVG or formatted measurements.
#![allow(
    clippy::cast_precision_loss,
    reason = "Capture and display indices fit exactly in an f64"
)]
use super::super::{
    bus::Decoded,
    projection::{History, Horizontal, Record, Scale, Vertical, path, peak_path, pixels, xy_path},
};
use super::{
    Curve, Display, Grid, Math, Overlay, Panes, Row, Samples, Slope, Trace, Trail, Trigger, Word,
    Xy,
};
use crate::instruments::units::reading;
use serde::Deserialize;
use std::{cell::RefCell, collections::BTreeMap, fmt::Write as _};
use wasm_bindgen::prelude::wasm_bindgen;

// Scope sessions survive closing the panel. The sheet's weak owner releases
// these bounded buffers when the document itself is collected.
thread_local! {
    static HISTORIES:RefCell<BTreeMap<u32,History>>=const {RefCell::new(BTreeMap::new())};
}

#[wasm_bindgen(js_name=releaseScopeHistory)]
pub fn release_history(id: u32) {
    HISTORIES.with_borrow_mut(|histories| {
        histories.remove(&id);
    });
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Measurements {
    peak_to_peak_volts: Option<f64>,
    rms_volts: Option<f64>,
    mean_volts: Option<f64>,
    min_volts: Option<f64>,
    max_volts: Option<f64>,
    frequency_hz: Option<f64>,
}

#[derive(Deserialize)]
struct Input {
    volts: Vec<f64>,
    peaks: Option<Vec<Option<[f64; 2]>>>,
    measurements: Option<Measurements>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Capture {
    start_seconds: f64,
    step_seconds: f64,
    trigger_seconds: Option<f64>,
    times_seconds: Option<Vec<f64>>,
    channels: Vec<Option<Input>>,
    decoded: Option<Vec<Decoded>>,
}

impl Capture {
    fn origin(&self, count: usize) -> f64 {
        self.trigger_seconds.map_or_else(
            || count.saturating_sub(1) as f64 * self.step_seconds / 2.0,
            |t| t - self.start_seconds,
        )
    }

    fn record(&self) -> Record<'_> {
        let count = self
            .channels
            .iter()
            .flatten()
            .next()
            .map_or(1, |t| t.volts.len());
        Record {
            origin: self.origin(count),
            step: self.step_seconds,
            start: self.start_seconds,
            times: self.times_seconds.as_deref(),
        }
    }

    fn input(&self, index: usize) -> Option<&Input> {
        self.channels.get(index)?.as_ref()
    }

    fn words(&self, axis: Horizontal) -> Vec<Word> {
        let mut right = f64::NEG_INFINITY;
        let record = self.record();
        let pos =
            |seconds| record.uniform_x(axis, (seconds - self.start_seconds) / self.step_seconds);
        self.decoded
            .iter()
            .flatten()
            .map(|event| {
                let left = pos(event.start_seconds);
                let width = (pos(event.end_seconds) - left).max(2.0);
                let text = event.describe("hex");
                let label = left > right;
                if label {
                    right = (text.encode_utf16().count() as f64).mul_add(11.0, left) + 12.0;
                }
                Word {
                    left,
                    width,
                    text,
                    label,
                    error: event.error.as_ref().is_some_and(|s| !s.is_empty()),
                }
            })
            .collect()
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Edge {
    source: usize,
    slope: Slope,
    level_volts: f64,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Cursors {
    enabled: bool,
    source: usize,
    time_div: [f64; 2],
    voltage_div: [f64; 2],
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Settings {
    channels: Vec<Vertical>,
    position_div: f64,
    seconds_per_div: f64,
    trigger: Edge,
    cursors: Cursors,
}
#[derive(Deserialize)]
struct Axes {
    enabled: bool,
    x: usize,
    y: usize,
    z: i8,
}
#[derive(Deserialize)]
struct Reference {
    label: String,
    unit: String,
    values: Vec<f64>,
    scale: f64,
    offset: f64,
    step: f64,
    zero: f64,
    shift: f64,
}
#[derive(Deserialize)]
struct Computed {
    label: String,
    scale: f64,
    offset: f64,
    unit: String,
    error: Option<String>,
    values: Option<Vec<Option<f64>>>,
}

#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent pane visibility and appearance flags"
)]
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Screen {
    pub main: bool,
    grid: Grid,
    scales: bool,
    table: bool,
    math_pane: bool,
    #[serde(rename = "sideXY")]
    side_xy: bool,
    height: f64,
    dots: bool,
    intensity: f64,
    persistence: f64,
    grade: bool,
}

#[derive(Deserialize)]
pub(super) struct Snapshot {
    settings: Settings,
    selected: usize,
    pub screen: Screen,
    xy: Axes,
    roll: bool,
    replay: bool,
    capture: Option<Capture>,
    stored: Option<Capture>,
    overlay: Option<Overlay>,
    zoom: Option<[f64; 2]>,
    palette: Vec<String>,
    references: Vec<Option<Reference>>,
    math: Vec<Option<Computed>>,
    session: u32,
    generation: u32,
}

fn unit(channel: &Vertical) -> &str {
    channel.unit.as_deref().unwrap_or("V")
}

impl Snapshot {
    const fn axis(&self) -> Horizontal {
        Horizontal {
            position_div: self.settings.position_div,
            seconds_per_div: self.settings.seconds_per_div,
        }
    }

    fn xy_plot(&self) -> Option<String> {
        let capture = self.capture.as_ref()?;
        let Axes { x, y, z, .. } = self.xy;
        xy_path(
            |i| Some(capture.input(i)?.volts.as_slice()),
            &self.settings.channels,
            x,
            y,
            z,
        )
    }

    fn scale(&self) -> String {
        if !self.xy.enabled {
            return format!("{}/div", reading(self.settings.seconds_per_div, "s"));
        }
        let scale = |index: usize| {
            let ch = &self.settings.channels[index];
            format!(
                "CH{} {}/div",
                index + 1,
                reading(ch.volts_per_div, unit(ch))
            )
        };
        format!("X {} · Y {}", scale(self.xy.x), scale(self.xy.y))
    }

    fn trigger(&self) -> Trigger {
        let edge = &self.settings.trigger;
        let source = &self.settings.channels[edge.source];
        Trigger {
            channel: edge.source + 1,
            slope: edge.slope,
            value: reading(edge.level_volts, unit(source)),
            position: self.axis().column(0.0),
            level: source.row(edge.level_volts),
        }
    }

    fn readings(&self, index: usize) -> [String; 6] {
        let m = self
            .capture
            .as_ref()
            .and_then(|c| c.input(index))
            .and_then(|trace| trace.measurements.as_ref());
        let value = |number: Option<f64>, suffix: &str| {
            number.map_or_else(|| "—".to_owned(), |v| reading(v, suffix))
        };
        let level = |n| value(n, unit(&self.settings.channels[index]));
        [
            level(m.and_then(|m| m.peak_to_peak_volts)),
            level(m.and_then(|m| m.rms_volts)),
            level(m.and_then(|m| m.mean_volts)),
            level(m.and_then(|m| m.min_volts)),
            level(m.and_then(|m| m.max_volts)),
            value(m.and_then(|m| m.frequency_hz), "Hz"),
        ]
    }

    fn cursor_info(&self) -> Vec<String> {
        let c = &self.settings.cursors;
        let channels = &self.settings.channels;
        if !c.enabled {
            return Vec::new();
        }
        let dx = c.time_div[1] - c.time_div[0];
        let dy = c.voltage_div[1] - c.voltage_div[0];
        if !self.xy.enabled {
            let dt = dx * self.settings.seconds_per_div;
            let source = &channels[c.source];
            return vec![
                format!("Δt {}", reading(dt, "s")),
                format!("1/Δt {}", reading(dt.abs().recip(), "Hz")),
                format!("ΔV {}", reading(dy * source.volts_per_div, unit(source))),
            ];
        }
        let x = &channels[self.xy.x];
        let y = &channels[self.xy.y];
        let point = |i: usize, letter: &str| {
            format!(
                "{letter} ({}, {})",
                reading(
                    c.time_div[i].mul_add(x.volts_per_div, -x.offset_volts),
                    unit(x)
                ),
                reading(
                    c.voltage_div[i].mul_add(y.volts_per_div, -y.offset_volts),
                    unit(y)
                )
            )
        };
        vec![
            point(0, "A"),
            point(1, "B"),
            format!("ΔX {}", reading(dx * x.volts_per_div, unit(x))),
            format!("ΔY {}", reading(dy * y.volts_per_div, unit(y))),
        ]
    }

    fn references(&self) -> Vec<Curve> {
        let axis = self.axis();
        self.references
            .iter()
            .enumerate()
            .filter_map(|(i, r)| {
                let r = r.as_ref()?;
                let label = format!(
                    "Ref{} {} · {}/div",
                    i + 1,
                    r.label,
                    reading(r.scale, &r.unit)
                );
                let d = path(r.values.iter().enumerate().map(|(j, value)| {
                    Some((
                        axis.column((j as f64).mul_add(r.step, -r.zero) + r.shift),
                        400.0 - 100.0 * (value + r.offset) / r.scale,
                    ))
                }));
                Some(Curve {
                    label: Some(label),
                    color: self.palette[i % self.palette.len()].clone(),
                    d: Some(d),
                })
            })
            .collect()
    }

    fn math(&self, draw: bool) -> Vec<Curve> {
        let axis = self.axis();
        self.math
            .iter()
            .enumerate()
            .filter_map(|(i, m)| {
                let m = m.as_ref()?;
                let name = if m.label.is_empty() {
                    format!("Math{}", i + 1)
                } else {
                    m.label.clone()
                };
                let scale = m
                    .error
                    .clone()
                    .unwrap_or_else(|| format!("{}/div", reading(m.scale, &m.unit)));
                let d = self
                    .capture
                    .as_ref()
                    .zip(m.values.as_ref())
                    .filter(|_| draw)
                    .map(|(capture, values)| {
                        let origin = capture.origin(values.len());
                        path(values.iter().enumerate().map(|(j, value)| {
                            value.map(|v| {
                                (
                                    axis.column((j as f64).mul_add(capture.step_seconds, -origin)),
                                    400.0 - 100.0 * (v + m.offset) / m.scale,
                                )
                            })
                        }))
                    });
                Some(Curve {
                    color: self.palette[i].clone(),
                    label: Some(format!("{name} · {scale}")),
                    d,
                })
            })
            .collect()
    }

    fn trails(&self, capture: &Capture) -> Vec<Trail> {
        if self.replay || self.xy.enabled {
            return Vec::new();
        }
        let duration = self.screen.persistence;
        if duration == 0.0 || capture.times_seconds.is_some() {
            release_history(self.session);
            return Vec::new();
        }
        let axis = self.axis();
        let scale = Scale {
            axis,
            duration,
            channels: self.settings.channels.clone(),
            generation: self.generation,
        };
        let record = capture.record();
        let points = capture
            .channels
            .iter()
            .zip(&self.settings.channels)
            .enumerate()
            .filter(|(_, (_, ch))| ch.enabled)
            .flat_map(|(index, (trace, ch))| {
                trace.iter().flat_map(move |t| {
                    t.volts
                        .iter()
                        .enumerate()
                        .map(move |(i, v)| (index, record.x(axis, i), ch.row(*v)))
                })
            });
        HISTORIES.with_borrow_mut(|histories| {
            let history = histories
                .entry(self.session)
                .or_insert_with(|| History::new(scale.clone()));
            let layers = history.trails(&scale, capture.start_seconds);
            history.remember(scale, capture.start_seconds, points);
            layers
                .into_iter()
                .map(|((channel, grade, age), d)| {
                    let color =
                        ["#4679ed", "#21c9f3", "#5aef8e", "#ffda50", "#ff735e"][usize::from(grade)];
                    Trail {
                        channel: format!("ch{}", channel + 1),
                        d,
                        stroke: if self.screen.grade {
                            color.into()
                        } else {
                            "var(--vi-color)".into()
                        },
                        opacity: f64::from(age * (grade + 2)) / 24.0,
                    }
                })
                .collect()
        })
    }

    fn samples(
        &self,
        capture: &Capture,
        axis: Horizontal,
        stored: bool,
        show_trails: bool,
    ) -> Samples {
        let record = capture.record();
        let traces = capture
            .channels
            .iter()
            .zip(&self.settings.channels)
            .enumerate()
            .filter_map(|(i, (trace, ch))| {
                let input = trace.as_ref()?;
                if !ch.enabled {
                    return None;
                }
                let x = |i| record.x(axis, i);
                let indices = pixels(&input.volts, x);
                if indices.is_empty() {
                    return None;
                }
                let channel = format!("ch{}", i + 1);
                if let Some(peaks) = &input.peaks {
                    let line =
                        peak_path(peaks, input.volts.len(), |i| record.uniform_x(axis, i), ch);
                    return Some(Trace {
                        channel,
                        line,
                        path: true,
                    });
                }
                let mut line = String::new();
                for index in indices {
                    if !line.is_empty() {
                        line.push(' ');
                    }
                    let _ = write!(line, "{:.2},{:.2}", x(index), ch.row(input.volts[index]));
                }
                Some(Trace {
                    channel,
                    line,
                    path: false,
                })
            })
            .collect();
        Samples {
            stored,
            dots: self.screen.dots,
            intensity: self.screen.intensity,
            traces,
            trails: if show_trails {
                self.trails(capture)
            } else {
                Vec::new()
            },
        }
    }

    pub(super) fn display(&self) -> Display<'_> {
        let axis = self.axis();
        let xy = self.xy.enabled;
        let capture = self.capture.as_ref();
        let time = capture.filter(|_| !xy);
        let c = &self.settings.cursors;
        let cursors = if c.enabled {
            (0..2)
                .map(|i| {
                    [
                        c.time_div[i].mul_add(100.0, 500.0),
                        c.voltage_div[i].mul_add(-100.0, 400.0),
                    ]
                })
                .collect()
        } else {
            Vec::new()
        };
        let measurements = ["Vpp", "RMS", "Mean", "Min", "Max", "Freq"]
            .into_iter()
            .zip(self.readings(self.selected))
            .map(|(label, value)| [label.to_owned(), value])
            .collect();
        Display {
            scale: self.screen.scales.then(|| self.scale()),
            rate: capture.map_or_else(
                || "— Sa/s".to_owned(),
                |c| reading(c.step_seconds.recip(), "Sa/s"),
            ),
            trigger: (!self.roll).then(|| self.trigger()),
            grid: self.screen.grid,
            xy,
            plot: if xy { self.xy_plot() } else { None },
            zoom: time
                .zip(self.zoom)
                .map(|(c, range)| range.map(|i| c.record().uniform_x(axis, i))),
            stored: self
                .stored
                .as_ref()
                .map(|c| self.samples(c, axis, true, false)),
            samples: time.map(|c| self.samples(c, axis, false, true)),
            refs: if xy { Vec::new() } else { self.references() },
            math: if xy {
                Vec::new()
            } else {
                self.math(!self.screen.math_pane)
            },
            overlay: self.overlay.as_ref(),
            words: time.map_or_else(Vec::new, |c| c.words(axis)),
            cursors,
            cursor_info: self.cursor_info(),
            channel: self.selected + 1,
            measurements,
        }
    }

    pub(super) fn panes(&self) -> Panes {
        let capture = self.capture.as_ref();
        let enlarged = capture
            .zip(self.zoom)
            .map(|(c, range)| (c, c.record().zoom(range)));
        let table = self.screen.table.then(|| {
            capture
                .into_iter()
                .flat_map(|c| c.channels.iter().enumerate())
                .filter(|(_, t)| t.is_some())
                .map(|(i, _)| {
                    let [_, rms, mean, min, max, freq] = self.readings(i);
                    let label = self.settings.channels[i]
                        .label
                        .clone()
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| format!("CH{}", i + 1));
                    Row {
                        label,
                        cells: vec![min, max, mean, rms, freq],
                    }
                })
                .collect()
        });
        let math = self.screen.math_pane.then(|| {
            let traces: Vec<_> = self
                .math(true)
                .into_iter()
                .filter(|m| m.d.is_some())
                .collect();
            let scale = (!traces.is_empty()).then(|| reading(self.settings.seconds_per_div, "s"));
            Math { scale, traces }
        });
        Panes {
            height: self.screen.height,
            table,
            math,
            samples: enlarged.map(|(c, axis)| self.samples(c, axis, false, false)),
            scale: enlarged.map(|(_, axis)| reading(axis.seconds_per_div, "s")),
            xy: self.screen.side_xy.then(|| Xy {
                x: self.xy.x + 1,
                y: self.xy.y + 1,
                d: self.xy_plot().unwrap_or_default(),
            }),
        }
    }
}
