use super::plot::{self, db, hz};
use crate::instruments::units::reading;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
pub(super) struct Input {
    pub id: String,
    pub settings: Settings,
    pub channels: Vec<Channel>,
    pub panel: Option<Receiver>,
    pub retry: bool,
    pub error: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct Channel {
    number: u8,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Settings {
    pub start_hz: f64,
    pub stop_hz: f64,
    pub reference_dbm: f64,
    pub attenuation_db: f64,
    pub rbw_hz: f64,
    pub vbw_hz: f64,
    pub impedance_ohms: f64,
    pub detector: String,
    pub trace: Mode,
    pub secondary: Option<[Mode; 2]>,
    pub averages: Option<[u16; 3]>,
    #[serde(default)]
    pub math: Math,
    pub markers_hz: [f64; 2],
    pub tracking: bool,
    pub tracking_dbm: f64,
    #[serde(default)]
    pub power_sweep: bool,
    #[serde(default)]
    pub power_range_db: f64,
    #[serde(default)]
    pub tracking_offset_db: f64,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Mode {
    Live,
    MaxHold,
    MinHold,
    VideoAverage,
    PowerAverage,
    Freeze,
    Blank,
}

impl Mode {
    fn label(self, receiver: &Receiver, index: usize) -> String {
        match self {
            Self::Live => "Live".into(),
            Self::MaxHold => "Max hold".into(),
            Self::MinHold => "Min hold".into(),
            Self::Freeze => "Freeze".into(),
            Self::Blank => "Blank".into(),
            Self::VideoAverage | Self::PowerAverage => {
                let name = if self == Self::VideoAverage {
                    "Video average"
                } else {
                    "Power average"
                };
                let count = receiver
                    .average_counts
                    .get(index)
                    .copied()
                    .unwrap_or_default();
                let target = receiver.settings.averages.unwrap_or([100; 3])[index];
                format!("{name} {count}/{target}")
            }
        }
    }
}

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(super) enum Math {
    #[default]
    Off,
    Difference {
        a: u8,
        b: u8,
    },
    Offset {
        a: u8,
        db: f64,
    },
}

#[derive(Clone, Copy, Default, PartialEq, Deserialize, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(super) enum Measure {
    #[default]
    Off,
    Channel {
        width_hz: f64,
    },
    Adjacent {
        width_hz: f64,
        adjacent_hz: f64,
        spacing_hz: f64,
    },
    Occupied {
        percent: f64,
    },
}

#[derive(Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
enum Measurement {
    Unresolved {
        reason: String,
    },
    Channel {
        power_dbm: Option<f64>,
        density_dbm_hz: Option<f64>,
    },
    Adjacent {
        power_dbm: Option<f64>,
        lower_dbm: Option<f64>,
        upper_dbm: Option<f64>,
        lower_dbc: Option<f64>,
        upper_dbc: Option<f64>,
    },
    Occupied {
        lower_hz: f64,
        upper_hz: f64,
        width_hz: f64,
        error_hz: f64,
    },
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Limits {
    pub excursion_db: f64,
    pub threshold: f64,
    pub n_db: f64,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            excursion_db: 10.,
            threshold: -90.,
            n_db: -3.,
        }
    }
}

#[derive(Clone, PartialEq, Deserialize, Serialize)]
pub(super) struct Boundary {
    pub enabled: bool,
    pub points: Vec<[f64; 2]>,
}

#[derive(Clone, PartialEq, Deserialize, Serialize)]
pub(super) struct Mask {
    pub upper: Boundary,
    pub lower: Boundary,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Receiver {
    pub mode: String,
    pub settings: Settings,
    pub trace: Option<plot::Sweep>,
    secondary: Option<[Option<plot::Sweep>; 2]>,
    math_trace: Option<plot::Sweep>,
    #[serde(default)]
    average_counts: Vec<u32>,
    pub envelope: Option<Envelope>,
    pub mask: Option<Mask>,
    statistics: Option<plot::Statistics>,
    #[serde(default)]
    pub normalized: bool,
    #[serde(default)]
    pub has_reference: bool,
    pub reference_error: Option<String>,
    pub pair: Option<u8>,
    #[serde(default)]
    pub limits: Limits,
    bandwidth: Option<plot::Bandwidth>,
    #[serde(default)]
    pub measure: Measure,
    measurement: Option<Measurement>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Setup {
    pub center_hz: f64,
    pub sweep_seconds: f64,
    pub detector: String,
    pub video_dbm: Option<f64>,
    pub markers_seconds: [f64; 2],
}

#[derive(Deserialize)]
pub(super) struct Envelope {
    pub settings: Setup,
    waiting: bool,
    sweep: Option<Sweep>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sweep {
    start_ps: f64,
    duration_seconds: f64,
    points: Vec<Point>,
    markers: [Point; 2],
}
#[derive(Deserialize)]
struct Point {
    seconds: f64,
    dbm: Option<f64>,
}

fn level(value: Option<f64>, unit: &str) -> String {
    value.map_or_else(|| "—".into(), |v| format!("{} {unit}", db(Some(v))))
}

impl Settings {
    pub fn modes(&self) -> [Mode; 3] {
        let [b, c] = self.secondary.unwrap_or([Mode::Blank; 2]);
        [self.trace, b, c]
    }
    pub const fn center(&self) -> f64 {
        self.start_hz.midpoint(self.stop_hz)
    }
    pub fn zero_span(&self) -> Setup {
        let center_hz = self.center().max(1.);
        let sweep_seconds = (64. / center_hz).max(20e-6);
        Setup {
            center_hz,
            sweep_seconds,
            detector: self.detector.clone(),
            video_dbm: None,
            markers_seconds: [0., sweep_seconds / 2.],
        }
    }
}

impl Input {
    pub fn unit(&self) -> &'static str {
        if self.panel.as_ref().is_some_and(|p| p.normalized) {
            "dB"
        } else {
            "dBm"
        }
    }

    pub fn panel(&self, tab: String) -> super::Snapshot {
        let settings = &self.settings;
        let panel = self.panel.as_ref();
        let trace = panel.and_then(|p| p.trace.as_ref());
        let envelope = panel.and_then(|p| p.envelope.as_ref());
        let detail = match (envelope, trace) {
            (Some(e), _) => format!("Zero span · {}", hz(e.settings.center_hz)),
            (_, Some(t)) => format!(
                "{} · {} {}",
                hz(t.peak.frequency_hz),
                db(t.peak.dbm),
                self.unit()
            ),
            _ => hz(settings.stop_hz - settings.start_hz),
        };
        let level = settings.tracking_dbm + settings.tracking_offset_db;
        let mut readout = db(Some(level));
        if settings.power_sweep {
            readout.push_str(" → ");
            readout.push_str(&db(Some(level + settings.power_range_db)));
        }
        super::Snapshot {
            connected: panel.is_some(),
            ready: self.channels.iter().any(|c| c.number == 1)
                && (!settings.tracking || self.channels.len() == 2),
            running: panel.is_some_and(|p| p.mode != "stop"),
            envelope: envelope.is_some(),
            tracking: settings.tracking,
            trace: trace.is_some(),
            peak: trace.is_some_and(|t| t.peak.dbm.is_some()),
            detail,
            error: self.error.clone(),
            retry: self.retry,
            tab,
            pair: panel.and_then(|p| p.pair).unwrap_or(1),
            detector: settings.detector.clone(),
            minimum: hz(settings.stop_hz / 512.),
            reference_error: panel
                .and_then(|p| p.reference_error.clone())
                .filter(|s| !s.is_empty()),
            normalized: panel.is_some_and(|p| p.normalized),
            stored: panel.is_some_and(|p| p.has_reference),
            power_sweep: settings.power_sweep,
            level: readout,
        }
    }

    pub fn frequency(&self) -> plot::Snapshot {
        let panel = self.panel.as_ref();
        let secondary = panel.and_then(|p| p.secondary.as_ref());
        let traces = [
            panel.and_then(|p| p.trace.as_ref()),
            secondary.and_then(|s| s[0].as_ref()),
            secondary.and_then(|s| s[1].as_ref()),
            panel.and_then(|p| p.math_trace.as_ref()),
        ];
        let layers: Vec<_> = traces
            .into_iter()
            .zip([
                ("T1", "#ffda64"),
                ("T2", "#72ddff"),
                ("T3", "#ebbaff"),
                ("Math", "#96f2cc"),
            ])
            .map(|(trace, (name, color))| plot::Layer {
                name: name.into(),
                color: color.into(),
                trace: trace.cloned(),
            })
            .collect();
        let grid = traces.into_iter().flatten().next();
        let start = grid
            .and_then(|g| g.bins.first())
            .map_or(self.settings.start_hz, |b| b.frequency_hz);
        let stop = grid
            .and_then(|g| g.bins.last())
            .map_or(self.settings.stop_hz, |b| b.frequency_hz);
        let unit = self.unit();
        plot::Frequency {
            start,
            stop,
            unit: unit.into(),
            reference: self.settings.reference_dbm,
            targets: self.settings.markers_hz,
            testing: panel
                .and_then(|p| p.mask.as_ref())
                .is_some_and(|m| m.upper.enabled || m.lower.enabled),
            statistics: panel.and_then(|p| p.statistics.clone()),
            bandwidth: panel.and_then(|p| p.bandwidth.clone()),
            pair: panel.and_then(|p| p.pair).unwrap_or(1),
            n_db: panel.map_or(-3., |p| p.limits.n_db),
            bands: panel
                .filter(|_| grid.is_some())
                .map_or_else(Vec::new, |p| p.bands(start, stop)),
            legend: panel.and_then(|p| p.legend(unit, &layers)),
            reading: panel.and_then(Receiver::reading),
            layers,
        }
        .display()
    }
}

impl Receiver {
    fn legend(&self, unit: &str, layers: &[plot::Layer]) -> Option<Vec<Option<plot::Legend>>> {
        let modes = self.settings.modes();
        if modes == [Mode::Live, Mode::Blank, Mode::Blank]
            && matches!(self.settings.math, Math::Off)
        {
            return None;
        }
        Some(
            layers
                .iter()
                .enumerate()
                .map(|(i, layer)| {
                    let (label, suffix) = match modes.get(i) {
                        Some(Mode::Blank) => return None,
                        Some(mode) => (mode.label(self, i), unit),
                        None => match self.settings.math {
                            Math::Off => return None,
                            Math::Difference { a, b } => (format!("T{a} − T{b}"), "dB"),
                            Math::Offset { a, db } => (
                                format!("T{a} {} {} dB", if db < 0. { "−" } else { "+" }, db.abs()),
                                unit,
                            ),
                        },
                    };
                    let level = match &layer.trace {
                        Some(t) if t.peak.dbm.is_some() => {
                            format!("{} · {} {suffix}", hz(t.peak.frequency_hz), db(t.peak.dbm))
                        }
                        Some(_) => "—".into(),
                        None if i == 3 => "Awaiting sources".into(),
                        None if modes[i] == Mode::Freeze => "Empty · select Live first".into(),
                        None => "Awaiting sweep".into(),
                    };
                    Some(plot::Legend {
                        color: layer.color.clone(),
                        label: format!("{} · {label}", layer.name),
                        level,
                    })
                })
                .collect(),
        )
    }

    fn bands(&self, start: f64, stop: f64) -> Vec<plot::Band> {
        if self.settings.tracking || stop <= start {
            return vec![];
        }
        let center = self.settings.center();
        let band = |at: f64, width: f64, color: &str| plot::Band {
            x: 1000. * (at - width / 2. - start) / (stop - start),
            width: 1000. * width / (stop - start),
            color: color.into(),
        };
        match self.measure {
            Measure::Channel { width_hz } => vec![band(center, width_hz, "#72ddff")],
            Measure::Adjacent {
                width_hz,
                adjacent_hz,
                spacing_hz,
            } => vec![
                band(center, width_hz, "#72ddff"),
                band(center - spacing_hz, adjacent_hz, "#ebbaff"),
                band(center + spacing_hz, adjacent_hz, "#ebbaff"),
            ],
            _ => match &self.measurement {
                Some(Measurement::Occupied {
                    lower_hz,
                    upper_hz,
                    width_hz,
                    ..
                }) => vec![band(lower_hz.midpoint(*upper_hz), *width_hz, "#72ddff")],
                _ => vec![],
            },
        }
    }

    fn reading(&self) -> Option<plot::Reading> {
        if self.settings.tracking {
            return None;
        }
        let title = match self.measure {
            Measure::Off => return None,
            Measure::Occupied { percent } => format!("Occupied bandwidth · {percent}%"),
            Measure::Channel { width_hz } => format!("Channel power · {}", hz(width_hz)),
            Measure::Adjacent { width_hz, .. } => format!("Adjacent channels · {}", hz(width_hz)),
        };
        let result = self.measurement.as_ref().map(|m| match m {
            Measurement::Unresolved { reason } => plot::Measurement::Unresolved {
                reason: reason.clone(),
            },
            Measurement::Channel {
                power_dbm,
                density_dbm_hz,
            } => plot::Measurement::Channel {
                power: level(*power_dbm, "dBm"),
                density: level(*density_dbm_hz, "dBm/Hz"),
            },
            Measurement::Adjacent {
                power_dbm,
                lower_dbm,
                upper_dbm,
                lower_dbc,
                upper_dbc,
            } => plot::Measurement::Adjacent {
                power: level(*power_dbm, "dBm"),
                spacing: match self.measure {
                    Measure::Adjacent {
                        adjacent_hz,
                        spacing_hz,
                        ..
                    } => Some(format!("{} wide · ±{}", hz(adjacent_hz), hz(spacing_hz))),
                    _ => None,
                },
                lower: [level(*lower_dbm, "dBm"), level(*lower_dbc, "dBc")],
                upper: [level(*upper_dbm, "dBm"), level(*upper_dbc, "dBc")],
            },
            Measurement::Occupied {
                lower_hz,
                upper_hz,
                width_hz,
                error_hz,
            } => plot::Measurement::Occupied {
                width: hz(*width_hz),
                error: hz(*error_hz),
                lower: hz(*lower_hz),
                upper: hz(*upper_hz),
            },
        });
        Some(plot::Reading { title, result })
    }
}

impl Envelope {
    pub fn display(&self, reference: f64, running: bool) -> plot::Snapshot {
        let sweep = self.sweep.as_ref();
        let duration = sweep.map_or(self.settings.sweep_seconds, |s| s.duration_seconds);
        let time = |v| reading(v, "s");
        let x = |p: &Point| p.seconds / duration * 1000.;
        let y = |v: Option<f64>| v.map_or(400., |n| (4. * (reference - n)).clamp(0., 400.));
        let status = match (running, self.waiting, sweep.is_some()) {
            (true, true, _) => "Waiting for video trigger",
            (true, false, _) => "Capturing",
            (false, _, true) => "Sweep complete",
            _ => "Awaiting sweep",
        };
        let video = self.settings.video_dbm;
        let traces = sweep
            .into_iter()
            .map(|s| plot::Trace {
                name: None,
                color: None,
                points: s
                    .points
                    .iter()
                    .map(|p| format!("{},{}", x(p), y(p.dbm)))
                    .collect::<Vec<_>>()
                    .join(" "),
            })
            .collect();
        let markers = sweep
            .into_iter()
            .flat_map(|s| s.markers.iter())
            .map(|p| plot::Marker {
                x: x(p),
                y: y(p.dbm),
                label: format!("{} · {}", time(p.seconds), level(p.dbm, "dBm")),
            })
            .collect();
        plot::Snapshot {
            reading: None,
            legend: None,
            limits: None,
            peak: None,
            resolution: None,
            reference: format!("Center {}", hz(self.settings.center_hz)),
            label: "Carrier envelope over time".into(),
            video: video.map(|v| y(Some(v))),
            traces,
            markers,
            bands: vec![],
            axis: [
                "0 s".into(),
                format!("Time · {}/div", time(duration / 10.)),
                time(duration),
            ],
            trigger: Some([
                format!("Ref {reference} dBm · 10 dB/div"),
                video.map_or_else(
                    || "Free run".into(),
                    |v| format!("Video > {}", level(Some(v), "dBm")),
                ),
                status.into(),
            ]),
            delta: sweep.map(|s| {
                let [a, b] = &s.markers;
                let delta = b.dbm.zip(a.dbm).map(|(end, start)| end - start);
                format!(
                    "Δt {} · Δ {}",
                    time(b.seconds - a.seconds),
                    level(delta, "dB")
                )
            }),
            details: sweep.map(|s| {
                format!(
                    "Sweep start {} · {} points",
                    time(s.start_ps / 1e12),
                    s.points.len()
                )
            }),
        }
    }
}
