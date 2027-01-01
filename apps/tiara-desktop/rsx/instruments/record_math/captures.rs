use super::{Position, RecordingBuffer};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Scope {
    times_seconds: Option<Vec<f64>>,
    start_seconds: f64,
    step_seconds: f64,
    channels: Vec<Option<Channel>>,
}

#[derive(Deserialize)]
struct Channel {
    volts: Vec<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Signal {
    start_ps: f64,
    step_ps: f64,
    volts: Vec<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Logic {
    start_ps: f64,
    channels: Vec<Vec<Transition>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Transition {
    at_ps: f64,
    level: String,
}

#[derive(Deserialize)]
pub(super) struct Xy {
    settings: Settings,
    points: Vec<Pair>,
}

#[derive(Deserialize)]
struct Settings {
    axis: Axis,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Axis {
    Signal,
    Time,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pair {
    at_ps: f64,
    x: f64,
    y: f64,
}

#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(super) struct Point {
    frequency_hz: f64,
    real: f64,
    imaginary: f64,
    // Preserve the full point for sweep identity, including calibrated fields.
    #[serde(flatten)]
    metadata: serde_json::Map<String, serde_json::Value>,
}

#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(super) struct Bin {
    frequency_hz: f64,
    dbm: Option<f64>,
}

#[derive(PartialEq)]
pub(super) enum Trace {
    Network(Vec<Point>),
    Spectrum(Vec<Bin>, Option<bool>),
}

impl RecordingBuffer {
    pub(super) fn scope(&mut self, capture: &Scope, units: &[Option<String>]) {
        let times = capture.times_seconds.as_deref();
        let end = match times {
            Some(times) => {
                let latest = times.last().copied();
                if latest < self.cursors.time {
                    self.cursors.time = None;
                }
                latest
            }
            None if self.cursors.time == Some(capture.start_seconds) => return,
            None => Some(capture.start_seconds),
        };
        // All channels share a cursor. Advance it only after the last channel.
        for (index, trace) in capture.channels.iter().enumerate() {
            let Some(trace) = trace else { continue };
            let unit = units.get(index).and_then(Option::as_deref).unwrap_or("V");
            for (sample, &value) in (0_u32..).zip(&trace.volts) {
                let time = if let Some(times) = times {
                    let Some(&time) = times.get(sample as usize) else {
                        continue;
                    };
                    if self.cursors.time.is_some_and(|last| time <= last) {
                        continue;
                    }
                    time
                } else {
                    uniform(capture.start_seconds, capture.step_seconds, sample)
                };
                self.add(Position::Seconds(time), index + 1, value, unit);
            }
        }
        self.cursors.time = end;
    }

    pub(super) fn signal(&mut self, capture: &Signal) {
        if self.cursors.time.replace(capture.start_ps) == Some(capture.start_ps) {
            return;
        }
        for (index, &volts) in (0_u32..).zip(&capture.volts) {
            let at = uniform(capture.start_ps, capture.step_ps, index);
            self.add(Position::Picoseconds(at), 1, volts, "V");
        }
    }

    pub(super) fn logic(&mut self, capture: &Logic) {
        if self.cursors.time.replace(capture.start_ps) == Some(capture.start_ps) {
            return;
        }
        for (channel, transitions) in capture.channels.iter().enumerate() {
            for event in transitions {
                self.write(
                    Position::Picoseconds(event.at_ps),
                    channel,
                    &event.level,
                    "logic",
                );
            }
        }
    }

    pub(super) fn xy(&mut self, xy: &Xy) {
        if xy.points.last().map(|point| point.at_ps) < self.cursors.time {
            self.cursors.time = None;
        }
        for point in &xy.points {
            if self.cursors.time.is_some_and(|last| point.at_ps <= last) {
                continue;
            }
            self.cursors.time = Some(point.at_ps);
            let at = Position::Picoseconds(point.at_ps);
            if matches!(xy.settings.axis, Axis::Signal) {
                self.add(at, 1, point.x, "V");
            }
            self.add(at, 2, point.y, "V");
        }
    }

    pub(super) fn trace(
        &mut self,
        points: Option<Vec<Point>>,
        bins: Option<Vec<Bin>>,
        normalized: Option<bool>,
    ) {
        let Some(trace) = points
            .map(Trace::Network)
            .or_else(|| bins.map(|bins| Trace::Spectrum(bins, normalized)))
        else {
            return;
        };
        if self.cursors.trace.as_ref() == Some(&trace) {
            return;
        }
        match &trace {
            Trace::Network(points) => {
                for point in points {
                    let at = Position::Frequency(point.frequency_hz);
                    self.add(at, 1, point.real, "real");
                    self.add(at, 1, point.imaginary, "imag");
                }
            }
            Trace::Spectrum(bins, normalized) => {
                let unit = if normalized.unwrap_or_default() {
                    "dB"
                } else {
                    "dBm"
                };
                for bin in bins {
                    if let Some(value) = bin.dbm {
                        self.add(Position::Frequency(bin.frequency_hz), 1, value, unit);
                    }
                }
            }
        }
        self.cursors.trace = Some(trace);
    }
}

#[allow(
    clippy::suboptimal_flops,
    reason = "The exported time axis retains JS two-step rounding"
)]
fn uniform(start: f64, step: f64, index: u32) -> f64 {
    start + f64::from(index) * step
}
