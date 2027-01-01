//! Generator CSV rows describe programmed drives, not measured output voltages.
//! Live routing and timing use the simulation clock, settings use the sample index.
use super::{Position, RecordingBuffer};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Generator {
    settings: Settings,
    enabled: Vec<bool>,
    counter: Option<Counter>,
    timing: Option<Vec<Option<Timing>>>,
    sync_available: Option<Vec<bool>>,
    sync_connected: Option<Vec<bool>>,
    sync_delay_allowed: Option<Vec<bool>>,
    rms_volts: Option<Vec<Option<f64>>>,
    dbm: Option<Vec<Option<f64>>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Counter {
    at_ps: Option<f64>,
    reading: Option<Observation>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Observation {
    frequency_hz: f64,
    period_seconds: f64,
    duty_percent: f64,
    positive_seconds: f64,
    negative_seconds: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Settings {
    channels: Vec<Waveform>,
    track: Option<Track>,
    coupling: Option<Coupling>,
    sync_outputs: Option<Vec<SyncOutput>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SyncOutput {
    enabled: bool,
    inverted: bool,
    delay_seconds: f64,
}

#[derive(Deserialize)]
struct Coupling {
    frequency: Relation,
    amplitude: Relation,
    phase: Relation,
}

#[derive(Deserialize)]
struct Relation {
    enabled: bool,
    kind: RelationKind,
    value: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum RelationKind {
    Ratio,
    Deviation,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Track {
    Off,
    Normal,
    Invert,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Shape {
    Dc,
    Pulse,
    Noise,
    Arbitrary,
    #[serde(other)]
    Periodic,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Mode {
    Continuous,
    Sweep,
    Burst,
    Modulation,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Waveform {
    shape: Shape,
    mode: Mode,
    offset_volts: f64,
    phase_degrees: f64,
    sample_rate_hz: Option<f64>,
    samples: Vec<serde::de::IgnoredAny>,
    noise_seed: Option<f64>,
    frequency_hz: f64,
    amplitude_vpp: f64,
    duty_percent: f64,
    rise_seconds: Option<f64>,
    fall_seconds: Option<f64>,
    stop_hz: f64,
    sweep_seconds: f64,
    burst_cycles: f64,
    burst_period_seconds: f64,
    modulation: Option<Modulation>,
    sum: Option<Sum>,
    sweep: Option<Sweep>,
    burst: Option<Burst>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sum {
    enabled: bool,
    frequency_hz: f64,
    source: String,
    ratio_percent: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Modulation {
    source: Source,
    rate_hz: f64,
    external_rate_hz: f64,
    #[serde(flatten)]
    kind: ModulationKind,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Source {
    Internal,
    External,
}

#[derive(Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "lowercase",
    rename_all_fields = "camelCase"
)]
enum ModulationKind {
    Am {
        depth_percent: f64,
        suppressed: bool,
    },
    Fm {
        deviation_hz: f64,
    },
    Pm {
        deviation_degrees: f64,
    },
    Pwm {
        width_deviation_seconds: f64,
    },
    Ask {
        alternate_vpp: f64,
        inverted: bool,
    },
    Fsk {
        hop_hz: f64,
        inverted: bool,
    },
    Psk {
        alternate_degrees: f64,
        inverted: bool,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Timing {
    state: String,
    external_high: bool,
    frequency_hz: Option<f64>,
    marker_seconds: Option<f64>,
    marker_high: bool,
}

// These wire tags are also written verbatim in the CSV.
macro_rules! setting {
    ($name:ident { $($variant:ident => $tag:literal),+ }) => {
        #[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
        enum $name {
            $(#[serde(rename = $tag)] $variant),+
        }
        impl $name {
            const fn label(self) -> &'static str {
                match self { $(Self::$variant => $tag),+ }
            }
        }
    };
}

setting!(Trigger { Internal => "internal", External => "external", Manual => "manual" });
setting!(SweepKind { Linear => "linear", Log => "log", Step => "step" });
setting!(BurstKind { Finite => "finite", Infinite => "infinite", Gated => "gated" });
setting!(Idle { Center => "center", First => "first", Top => "top", Bottom => "bottom", Point => "point" });

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sweep {
    kind: SweepKind,
    trigger: Trigger,
    falling: bool,
    points: f64,
    start_hold_seconds: f64,
    stop_hold_seconds: f64,
    return_seconds: f64,
    marker_hz: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Burst {
    kind: BurstKind,
    trigger: Trigger,
    falling: bool,
    idle: Idle,
    idle_point: f64,
    delay_seconds: f64,
}

struct Output<'a> {
    log: &'a mut RecordingBuffer,
    at: Position<'a>,
    channel: usize,
}

fn flag(flags: Option<&[bool]>, index: usize) -> bool {
    flags
        .and_then(|values| values.get(index))
        .copied()
        .unwrap_or_default()
}

impl RecordingBuffer {
    pub(super) fn generator(&mut self, generator: &Generator, at: Position<'_>) {
        if let Some(Counter {
            reading: Some(reading),
            at_ps: Some(time),
        }) = &generator.counter
            && self.cursors.counter.replace(*time) != Some(*time)
        {
            for (value, unit) in [
                (reading.frequency_hz, "Hz"),
                (reading.period_seconds, "period_s"),
                (reading.duty_percent, "duty_%"),
                (reading.positive_seconds, "positive_s"),
                (reading.negative_seconds, "negative_s"),
            ] {
                self.add(Position::Picoseconds(*time), 3, value, unit);
            }
        }
        for (index, wave) in generator.settings.channels.iter().enumerate() {
            if flag(Some(&generator.enabled), index) {
                Output {
                    log: self,
                    at,
                    channel: index + 1,
                }
                .record(generator, wave, index);
            }
        }
    }
}

impl Output<'_> {
    fn sample(&mut self, value: f64, unit: &str) {
        self.log.sample(self.channel, value, unit);
    }

    fn clock(&mut self, value: f64, unit: &str) {
        self.log.add(self.at, self.channel, value, unit);
    }

    fn text(&mut self, value: &str, unit: &str) {
        self.log.write(self.at, self.channel, value, unit);
    }

    fn record(&mut self, generator: &Generator, wave: &Waveform, index: usize) {
        let settings = &generator.settings;
        self.sync(generator, index);
        let track = match settings.track {
            Some(Track::Normal) => Some("normal"),
            Some(Track::Invert) => Some("invert"),
            _ => None,
        };
        let polarity = if index == 1 && matches!(settings.track, Some(Track::Invert)) {
            -1.0
        } else {
            1.0
        };
        if let Some(track) = track {
            self.text(track, "track");
            self.clock(polarity, "track_sign");
        }
        if matches!(wave.shape, Shape::Dc) {
            self.sample(polarity * wave.offset_volts, "set_V");
            return;
        }
        if let Some(coupling) = &settings.coupling {
            for (relation, ratio, deviation) in [
                (
                    &coupling.frequency,
                    "frequency_ratio",
                    "frequency_deviation_Hz",
                ),
                (
                    &coupling.amplitude,
                    "amplitude_ratio",
                    "amplitude_deviation_Vpp",
                ),
                (&coupling.phase, "phase_ratio", "phase_deviation_deg"),
            ] {
                if relation.enabled {
                    self.clock(
                        relation.value,
                        match relation.kind {
                            RelationKind::Ratio => ratio,
                            RelationKind::Deviation => deviation,
                        },
                    );
                }
            }
        }
        if track.is_some() || settings.coupling.as_ref().is_some_and(|c| c.phase.enabled) {
            self.clock(wave.phase_degrees, "set_deg");
        }
        if track.is_some() {
            self.clock(polarity * wave.offset_volts, "offset_V");
        }
        self.carrier(wave);
        match wave.mode {
            Mode::Sweep | Mode::Burst => {
                let live = generator
                    .timing
                    .as_ref()
                    .and_then(|t| t.get(index))
                    .and_then(Option::as_ref);
                self.timing(wave, live);
            }
            Mode::Modulation => {
                if let Some(modulation) = &wave.modulation {
                    self.modulation(modulation);
                }
            }
            Mode::Continuous => {}
        }
        if let Some(sum) = &wave.sum
            && sum.enabled
        {
            self.sample(sum.frequency_hz, &format!("sum_{}_Hz", sum.source));
            self.sample(sum.ratio_percent, "sum_%");
        }
        for (levels, unit) in [
            (&generator.rms_volts, "set_Vrms"),
            (&generator.dbm, "set_dBm"),
        ] {
            if let Some(Some(value)) = levels.as_ref().and_then(|levels| levels.get(index)) {
                self.sample(*value, unit);
            }
        }
    }

    fn sync(&mut self, generator: &Generator, index: usize) {
        let settings = &generator.settings;
        if let Some(sync) = settings
            .sync_outputs
            .as_ref()
            .and_then(|outputs| outputs.get(index))
            && flag(generator.sync_connected.as_deref(), index)
            && flag(generator.sync_available.as_deref(), index)
        {
            self.clock(f64::from(sync.enabled), "sync_enabled");
            if sync.enabled {
                self.clock(f64::from(sync.inverted), "sync_inverted");
                if flag(generator.sync_delay_allowed.as_deref(), index) {
                    self.clock(sync.delay_seconds, "sync_delay_s");
                }
            }
        }
    }

    fn carrier(&mut self, wave: &Waveform) {
        match (&wave.shape, wave.sample_rate_hz) {
            (Shape::Arbitrary, Some(rate)) if rate != 0.0 => {
                self.sample(rate, "set_Sa/s");
                let samples = u32::try_from(wave.samples.len()).unwrap_or(u32::MAX);
                self.sample(rate / f64::from(samples), "set_Hz");
            }
            (Shape::Noise, _) => self.sample(wave.noise_seed.unwrap_or(1.0), "seed"),
            _ => self.sample(wave.frequency_hz, "set_Hz"),
        }
        self.sample(wave.amplitude_vpp, "set_Vpp");
        if matches!(wave.shape, Shape::Pulse) {
            self.sample(wave.duty_percent / (100.0 * wave.frequency_hz), "width_s");
            self.sample(wave.rise_seconds.unwrap_or(1e-8), "rise_s");
            self.sample(wave.fall_seconds.unwrap_or(1e-8), "fall_s");
        }
    }

    fn modulation(&mut self, modulation: &Modulation) {
        use self::ModulationKind::{Am, Ask, Fm, Fsk, Pm, Psk, Pwm};
        let (name, value, unit, inverted) = match modulation.kind {
            Am {
                depth_percent,
                suppressed,
            } => (
                "am",
                depth_percent,
                if suppressed { "dsb_sc_%" } else { "depth_%" },
                None,
            ),
            Fm { deviation_hz } => ("fm", deviation_hz, "deviation_Hz", None),
            Pm { deviation_degrees } => ("pm", deviation_degrees, "deviation_deg", None),
            Pwm {
                width_deviation_seconds,
            } => ("pwm", width_deviation_seconds, "deviation_s", None),
            Ask {
                alternate_vpp,
                inverted,
            } => ("ask", alternate_vpp, "alternate_Vpp", Some(inverted)),
            Fsk { hop_hz, inverted } => ("fsk", hop_hz, "hop_Hz", Some(inverted)),
            Psk {
                alternate_degrees,
                inverted,
            } => ("psk", alternate_degrees, "alternate_deg", Some(inverted)),
        };
        match modulation.source {
            Source::External => self.sample(
                modulation.external_rate_hz,
                &format!("{name}_external_Sa/s"),
            ),
            Source::Internal => self.sample(modulation.rate_hz, &format!("{name}_Hz")),
        }
        self.sample(value, unit);
        if let Some(inverted) = inverted {
            self.sample(f64::from(inverted), "inverted");
        }
    }

    fn timing(&mut self, wave: &Waveform, live: Option<&Timing>) {
        let sweep = wave.sweep.as_ref();
        let burst = wave.burst.as_ref();
        let sweeping = matches!(wave.mode, Mode::Sweep);
        let (trigger, falling) = if sweeping {
            sweep.map(|s| (s.trigger, s.falling))
        } else {
            burst.map(|b| (b.trigger, b.falling))
        }
        .unwrap_or((Trigger::Internal, false));
        self.text(trigger.label(), "trigger");
        if trigger == Trigger::External {
            let gated = !sweeping && burst.is_some_and(|b| b.kind == BurstKind::Gated);
            self.clock(
                f64::from(falling),
                if gated { "active_low" } else { "falling_edge" },
            );
            if let Some(timing) = live {
                self.clock(f64::from(timing.external_high), "external_high");
            }
        }
        if let Some(timing) = live {
            self.text(&timing.state, "state");
            if let Some(hz) = timing.frequency_hz {
                self.clock(hz, "instant_Hz");
            }
        }
        if sweeping {
            self.text(sweep.map_or(SweepKind::Linear, |s| s.kind).label(), "sweep");
            self.clock(wave.stop_hz, "stop_Hz");
            self.clock(wave.sweep_seconds, "sweep_s");
            if let Some(step) = sweep.filter(|s| s.kind == SweepKind::Step) {
                self.clock(step.points, "points");
            }
            self.clock(sweep.map_or(0.0, |s| s.start_hold_seconds), "start_hold_s");
            self.clock(sweep.map_or(0.0, |s| s.stop_hold_seconds), "stop_hold_s");
            self.clock(sweep.map_or(0.0, |s| s.return_seconds), "return_s");
            let marker = sweep
                .and_then(|s| s.marker_hz)
                .unwrap_or_else(|| wave.frequency_hz.midpoint(wave.stop_hz));
            self.clock(marker, "marker_Hz");
            if let Some(timing) = live
                && let Some(seconds) = timing.marker_seconds
            {
                self.clock(seconds, "marker_s");
                self.clock(f64::from(timing.marker_high), "marker_high");
            }
            return;
        }
        let kind = burst.map_or(BurstKind::Finite, |b| b.kind);
        self.text(kind.label(), "burst");
        if kind == BurstKind::Finite {
            self.clock(wave.burst_cycles, "cycles");
            if trigger == Trigger::Internal {
                self.clock(wave.burst_period_seconds, "burst_period_s");
            }
        }
        if kind != BurstKind::Gated {
            self.clock(burst.map_or(0.0, |b| b.delay_seconds), "delay_s");
        }
        self.text(burst.map_or(Idle::Center, |b| b.idle).label(), "idle");
        if let Some(point) = burst.filter(|b| b.idle == Idle::Point) {
            self.clock(point.idle_point, "idle_point");
        }
    }
}
