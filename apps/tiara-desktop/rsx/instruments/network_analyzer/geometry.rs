//! Project the measured and stored complex sweeps on a common scale. Segment
//! boundaries and missing measurements deliberately interrupt the SVG path.
use super::{Delta, Failure, LimitResult, Marker, Overlay, Plane, Response, Snapshot};
use crate::instruments::units::reading;
use serde::{Deserialize, de::IgnoredAny};
use std::fmt::Write as _;

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Format {
    Magnitude,
    Phase,
    Unwrapped,
    Delay,
    Swr,
    Polar,
    Smith,
    Bode,
}
impl Format {
    const fn label(self) -> (&'static str, &'static str) {
        match self {
            Self::Magnitude => ("Magnitude", "dB"),
            Self::Phase => ("Phase", "°"),
            Self::Unwrapped => ("Unwrapped phase", "°"),
            Self::Delay => ("Group delay", "s"),
            Self::Swr => ("SWR", ""),
            _ => ("", ""),
        }
    }
    const fn value(self, p: &Point) -> Option<f64> {
        match self {
            Self::Magnitude => p.db,
            Self::Phase => p.phase_degrees,
            Self::Unwrapped => p.unwrapped_degrees,
            Self::Delay => p.delay_seconds,
            Self::Swr => p.swr(),
            _ => None,
        }
    }
}

#[derive(Deserialize)]
struct Matching {
    swr: Option<f64>,
    impedance: Option<[f64; 2]>,
    admittance: Option<[f64; 2]>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Point {
    frequency_hz: f64,
    real: f64,
    imaginary: f64,
    magnitude: f64,
    db: Option<f64>,
    phase_degrees: Option<f64>,
    unwrapped_degrees: Option<f64>,
    delay_seconds: Option<f64>,
    aperture_hz: Option<f64>,
    band: Option<usize>,
    matching: Option<Matching>,
}
#[derive(Deserialize)]
struct Sweep {
    points: Vec<Point>,
    markers: [Option<Point>; 2],
    calibrated: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Segment {
    axis: Format,
    kind: String,
    start_hz: f64,
    stop_hz: f64,
    start: f64,
    stop: f64,
}
#[derive(Deserialize)]
struct Violation {
    axis: Format,
    index: usize,
}
#[derive(Deserialize)]
struct Config {
    visible: bool,
    segments: Vec<Segment>,
}
#[derive(Deserialize)]
struct Limits {
    config: Config,
    status: String,
    checked: usize,
    violations: Vec<Violation>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Settings {
    parameter: String,
    format: Format,
    reference_ohms: f64,
    reference_marker: Option<u8>,
    fixture: Option<bool>,
    logarithmic: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum MarkerMode {
    Normal,
    Fixed(IgnoredAny),
    Tracking(IgnoredAny),
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum MemoryView {
    Data,
    Memory,
    Both,
}

#[derive(Deserialize)]
struct Extension {
    enabled: bool,
}

#[derive(Deserialize)]
struct Processing {
    memory: Option<Vec<Point>>,
    math: String,
    extensions: Vec<Extension>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Input {
    settings: Settings,
    start: f64,
    stop: f64,
    segmented: bool,
    trace: Option<Sweep>,
    limits: Option<Limits>,
    calibration: Option<String>,
    processing: Option<Processing>,
    memory_view: MemoryView,
    markers: Option<[MarkerMode; 2]>,
}

impl Input {
    fn memory(&self) -> Option<&[Point]> {
        if matches!(self.memory_view, MemoryView::Data) {
            return None;
        }
        self.processing.as_ref()?.memory.as_deref()
    }

    fn data(&self) -> bool {
        !matches!(self.memory_view, MemoryView::Memory) || self.memory().is_none()
    }

    fn processing_label(&self) -> Option<String> {
        let processing = self.processing.as_ref()?;
        let mut info = String::new();
        if processing.math != "off" {
            let _ = write!(info, " · {}", processing.math);
        }
        if processing.extensions.iter().any(|port| port.enabled) {
            info.push_str(" · Port extension");
        }
        (self.data() && (self.memory().is_some() || !info.is_empty())).then_some(info)
    }
}

fn fixed(v: Option<f64>) -> String {
    v.map_or_else(
        || "—".into(),
        |n| {
            let formatted = format!("{n:.3}");
            let s = formatted.trim_end_matches('0').trim_end_matches('.');
            if s == "-0" { "0".into() } else { s.into() }
        },
    )
}
fn hz(v: f64) -> String {
    reading(v, "Hz")
}
fn seconds(v: Option<f64>) -> String {
    v.map_or_else(|| "—".into(), |t| reading(t, "s"))
}
fn complex([r, x]: [f64; 2], unit: &str) -> String {
    format!(
        "{} {} j{}",
        reading(r, unit),
        if x < 0. { "−" } else { "+" },
        reading(x.abs(), unit)
    )
}

impl Point {
    const fn swr(&self) -> Option<f64> {
        match &self.matching {
            Some(m) => m.swr,
            None => None,
        }
    }
    fn marker(&self, mode: String, format: Format) -> Marker {
        let mut text = format!(
            "{} · {} dB · {}°",
            hz(self.frequency_hz),
            fixed(self.db),
            fixed(self.phase_degrees)
        );
        match format {
            Format::Smith => {
                let _ = write!(
                    text,
                    " · {} {} j{}",
                    fixed(Some(self.real)),
                    if self.imaginary < 0. { "−" } else { "+" },
                    fixed(Some(self.imaginary.abs()))
                );
            }
            Format::Polar => {
                let _ = write!(text, " · |S| {}", reading(self.magnitude, ""));
            }
            Format::Unwrapped => {
                let _ = write!(text, " · φ {}°", fixed(self.unwrapped_degrees));
            }
            Format::Delay => {
                let _ = write!(text, " · τ {}", seconds(self.delay_seconds));
                if let Some(f) = self.aperture_hz {
                    let _ = write!(text, " at Δf {}", hz(f));
                }
            }
            _ => {}
        }
        let matching = self.matching.as_ref().map(|m| {
            let swr = if m.swr.is_none() && (self.magnitude - 1.).abs() < 1e-12 {
                "∞".into()
            } else {
                fixed(m.swr)
            };
            let z = m
                .impedance
                .map_or_else(|| "∞ (open)".into(), |p| complex(p, "Ω"));
            let y = m
                .admittance
                .map_or_else(|| "∞ (short)".into(), |p| complex(p, "S"));
            format!("SWR {swr} · Z {z} · Y {y}")
        });
        Marker {
            mode,
            reading: text,
            matching,
        }
    }
    fn difference(&self, b: &Self, format: Format) -> String {
        let diff = |a: Option<f64>, b: Option<f64>| a.zip(b).map(|(a, b)| b - a);
        let mut text = format!(
            "{} · {} dB · {}°",
            hz(b.frequency_hz - self.frequency_hz),
            fixed(diff(self.db, b.db)),
            fixed(diff(self.phase_degrees, b.phase_degrees))
        );
        match format {
            Format::Delay => {
                let _ = write!(
                    text,
                    " · {}",
                    seconds(diff(self.delay_seconds, b.delay_seconds))
                );
            }
            Format::Unwrapped => {
                let _ = write!(
                    text,
                    " · φ {}°",
                    fixed(diff(self.unwrapped_degrees, b.unwrapped_degrees))
                );
            }
            Format::Swr => {
                let _ = write!(text, " · SWR {}", fixed(diff(self.swr(), b.swr())));
            }
            _ => {}
        }
        text
    }
}

fn path(points: &[Point], project: impl Fn(&Point) -> Option<(f64, f64)>) -> String {
    let mut result = String::new();
    let mut previous = None;
    for p in points {
        if let Some((x, y)) = project(p) {
            let command = if previous == Some(p.band) { 'L' } else { 'M' };
            let _ = write!(result, "{command}{x} {y}");
            previous = Some(p.band);
        } else {
            previous = None;
        }
    }
    result
}

impl Input {
    fn plane(&self, t: &Sweep) -> Plane {
        let scale = 106.
            * t.points
                .iter()
                .chain(self.memory().into_iter().flatten())
                .map(|p| p.magnitude)
                .fold(1., f64::max);
        let draw = |points: &[Point]| path(points, |p| Some((p.real * 100., -p.imaginary * 100.)));
        Plane {
            scale,
            polar: self.settings.format == Format::Polar,
            memory: self.memory().map(draw),
            data: self.data().then(|| draw(&t.points)),
            markers: t
                .markers
                .iter()
                .filter(|_| self.data())
                .map(|m| m.as_ref().map(|p| [100. * p.real, -100. * p.imaginary]))
                .collect(),
        }
    }
    fn x(&self, hz: f64) -> f64 {
        let scale = |v: f64| if self.settings.logarithmic { v.ln() } else { v };
        let start = scale(self.start);
        1000. * (scale(hz) - start) / (scale(self.stop) - start)
    }
    fn visible(&self, axis: Format) -> impl Iterator<Item = &Segment> {
        self.limits
            .iter()
            .filter(|l| l.config.visible)
            .flat_map(|l| &l.config.segments)
            .filter(move |s| s.axis == axis && s.kind != "off")
    }
    fn overlay(&self, t: &Sweep, axis: Format, y: impl Fn(f64) -> f64) -> Option<Overlay> {
        let limits = self.limits.as_ref()?;
        let lines = self
            .visible(axis)
            .filter_map(|s| {
                let first = self.start.max(s.start_hz);
                let last = self.stop.min(s.stop_hz);
                if first > last {
                    return None;
                }
                // The limit is linear in frequency even on logarithmic axes.
                let steps = if self.settings.logarithmic && s.start.total_cmp(&s.stop).is_ne() {
                    128
                } else {
                    1
                };
                let mut line = String::new();
                for i in 0..=steps {
                    let frequency = if i == 0 {
                        first
                    } else if i == steps {
                        last
                    } else {
                        (last.ln() - first.ln())
                            .mul_add(f64::from(i) / f64::from(steps), first.ln())
                            .exp()
                    };
                    let value = if frequency.total_cmp(&s.stop_hz).is_eq() {
                        s.stop
                    } else {
                        (s.stop - s.start)
                            .mul_add((frequency - s.start_hz) / (s.stop_hz - s.start_hz), s.start)
                    };
                    if i > 0 {
                        line.push(' ');
                    }
                    let _ = write!(line, "{},{}", self.x(frequency), y(value));
                }
                Some((s.kind.clone(), line))
            })
            .collect();
        let failures = limits
            .violations
            .iter()
            .filter(|v| v.axis == axis)
            .filter_map(|v| {
                let point = t.points.get(v.index)?;
                let value = axis.value(point)?;
                let (name, unit) = axis.label();
                let name = if axis == Format::Unwrapped {
                    "Unwrapped"
                } else {
                    name
                };
                let label = format!(
                    "{name} failed at {} · {}",
                    hz(point.frequency_hz),
                    reading(value, unit)
                );
                Some(Failure {
                    index: v.index,
                    x: self.x(point.frequency_hz),
                    y: y(value),
                    label,
                })
            })
            .collect();
        Some(Overlay { lines, failures })
    }
    fn response(&self, t: &Sweep, axis: Format) -> Response {
        let values = t
            .points
            .iter()
            .filter(|_| self.data())
            .chain(self.memory().into_iter().flatten())
            .filter_map(|p| axis.value(p))
            .chain(self.visible(axis).flat_map(|s| [s.start, s.stop]));
        let (low, high) = values.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| {
            (a.min(v), b.max(v))
        });
        let (mut min, mut max) = (low.min(0.), high.max(0.));
        match axis {
            Format::Swr => min = 1.,
            Format::Phase => {
                min = -180.;
                max = 180.;
            }
            Format::Magnitude => {
                max = (max / 10.).ceil() * 10.;
                min = (min / 10.).floor().mul_add(10., 0.).min(max - 10.);
            }
            _ => {}
        }
        if max <= min {
            max = min + 1.;
        }
        let y = |v: f64| 400. * ((max - v) / (max - min));
        let draw = |points: &[Point]| {
            path(points, |p| {
                Some((self.x(p.frequency_hz), y(axis.value(p)?)))
            })
        };
        let (title, unit) = axis.label();
        let label = |n: f64| {
            if unit == "s" {
                seconds(Some(n))
            } else {
                format!("{}{unit}", fixed(Some(n)))
            }
        };
        Response {
            title: title.into(),
            range: if low.is_finite() {
                format!("{} to {}", label(min), label(max))
            } else {
                "No finite values".into()
            },
            memory: self.memory().map(draw),
            data: self.data().then(|| draw(&t.points)),
            limits: if self.data() {
                self.overlay(t, axis, y)
            } else {
                None
            },
            markers: t
                .markers
                .iter()
                .filter(|_| self.data())
                .map(|m| m.as_ref().map(|p| self.x(p.frequency_hz)))
                .collect(),
        }
    }
}

impl From<Input> for Snapshot {
    fn from(v: Input) -> Self {
        let settings = &v.settings;
        let mut plane = None;
        let mut responses = Vec::new();
        let mut markers = Vec::new();
        let mut delta = None;
        if let Some(t) = &v.trace {
            match settings.format {
                Format::Smith | Format::Polar => plane = Some(v.plane(t)),
                Format::Bode => {
                    responses.push(v.response(t, Format::Magnitude));
                    responses.push(v.response(t, Format::Phase));
                }
                mode => responses.push(v.response(t, mode)),
            }
            if v.data() {
                markers = t
                    .markers
                    .iter()
                    .enumerate()
                    .map(|(i, m)| {
                        let (mode, message) = match v.markers.as_ref().map(|m| &m[i]) {
                            Some(MarkerMode::Tracking(_)) => (" Track", "No match"),
                            Some(MarkerMode::Fixed(_)) => (" Fixed", "Sweep gap"),
                            _ => ("", "Sweep gap"),
                        };
                        m.as_ref().map_or_else(
                            || Marker {
                                mode: mode.into(),
                                reading: message.into(),
                                matching: None,
                            },
                            |p| p.marker(mode.into(), settings.format),
                        )
                    })
                    .collect();
                delta = settings
                    .reference_marker
                    .filter(|&r| r < 2)
                    .map(|reference| {
                        let i = usize::from(reference);
                        let text = t.markers[i]
                            .as_ref()
                            .zip(t.markers[1 - i].as_ref())
                            .map(|(a, b)| a.difference(b, settings.format));
                        Delta { reference, text }
                    });
            }
        }
        let mut axis = if v.segmented {
            "Segment · ".to_owned()
        } else {
            String::new()
        };
        axis.push_str(if settings.logarithmic {
            "Log"
        } else {
            "Linear"
        });
        Self {
            processing: v.processing_label(),
            memory: v.memory().is_some(),
            parameter: settings.parameter.to_uppercase(),
            reference: reading(settings.reference_ohms, "Ω"),
            calibration: v.calibration.map_or_else(
                || {
                    if settings.fixture == Some(true) {
                        "Raw fixture".into()
                    } else {
                        "Direct".into()
                    }
                },
                |s| s.to_uppercase(),
            ),
            normalized: v.trace.is_some_and(|t| t.calibrated),
            status: v.limits.map(|l| LimitResult {
                status: l.status,
                failed: l.violations.len(),
                checked: l.checked,
            }),
            plane,
            responses,
            start: hz(v.start),
            stop: hz(v.stop),
            axis,
            markers,
            delta,
        }
    }
}
