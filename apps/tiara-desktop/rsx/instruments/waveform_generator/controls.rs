use super::{key, modulation, timing};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Shape {
    Sine,
    Square,
    Pulse,
    Ramp,
    Arbitrary,
    Noise,
    Harmonic,
    Dc,
}
impl Shape {
    pub(super) const ALL: [(Self, &'static str); 8] = [
        (Self::Sine, "Sine"),
        (Self::Square, "Square"),
        (Self::Pulse, "Pulse"),
        (Self::Ramp, "Ramp"),
        (Self::Arbitrary, "Arbitrary"),
        (Self::Noise, "Noise"),
        (Self::Harmonic, "Harmonic"),
        (Self::Dc, "DC"),
    ];
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Mode {
    Continuous,
    Sweep,
    Burst,
    Modulation,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    shape: Shape,
    mode: Mode,
    disabled: bool,
    coupled: bool,
    sum: Option<modulation::Sum>,
    modulation: Option<modulation::Snapshot>,
    timing: Option<timing::Snapshot>,
    can_sum: bool,
    blocked: Vec<Shape>,
    point: bool,
    rate: f64,
    id: String,
    minimum: f64,
    maximum: f64,
    harmonics: Option<Harmonics>,
    phase_degrees: f64,
    stop_hz: f64,
    sweep_seconds: f64,

    #[serde(default)]
    frequency_linked: bool,
    #[serde(default)]
    amplitude_linked: bool,
    #[serde(default)]
    phase_linked: bool,
    frequency_hz: f64,
    offset_volts: f64,
    amplitude_vpp: f64,
    duty_percent: f64,
    rise_seconds: Option<f64>,
    fall_seconds: Option<f64>,
    noise_seed: u32,
    rms: Option<f64>,
    dbm: Option<f64>,
    load: Option<f64>,
    samples: Vec<f64>,
    count: u32,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
enum Command {
    Adjust(Adjustment),
    Timing(timing::TimingCommand),
    Modulation(modulation::Command),
    DutyDeviationPercent(f64),
    SumEdit(modulation::Command),
    Repeat(Adjustment),
    Harmonics(Harmonics),
    Shape(Shape),
    Mode(Mode),
    Sum { enabled: bool },
    LoadOhms(Option<f64>),
    DutyPercent(f64),
    NoiseSeed(f64),
    RiseSeconds(f64),
    FallSeconds(f64),
    Enter(LevelEntry),
    Reapply(LevelEntry),
    SampleRateHz(Option<f64>),
    Samples(Vec<f64>),
}

crate::instrument_view!(WaveformControls, Snapshot, Command, render);

fn render(v: &Snapshot, send: Callback<Command>) -> Element {
    let on_timing = use_callback(move |event| send.call(Command::Timing(event)));
    let on_modulation = use_callback(move |event| {
        send.call(match event {
            modulation::Command::DutyDeviationPercent(n) => Command::DutyDeviationPercent(n),
            patch => Command::Modulation(patch),
        });
    });
    let on_sum = use_callback(move |event| send.call(Command::SumEdit(event)));
    let periodic = !matches!(v.shape, Shape::Dc | Shape::Noise);

    let fields = Fields { v, send };

    rsx! {
        fieldset {
            disabled: v.disabled,
            {mode_controls(v,send,periodic)}
            if let Some(clock)=&v.timing {
                {timing::render(clock,on_timing)}
            }
            if let Some(source)=&v.modulation {
                {modulation::render(source,on_modulation)}
            }
            if let Some(source)=&v.sum {
                {modulation::sum(source,on_sum)}
            }
            {arbitrary_timing(v,send)}
            div {
                class: "gen-fields",
                if periodic {
                    {fields.dial(Knob::Frequency)}
                }
                if v.shape != Shape::Dc {
                    {fields.dial(Knob::Amplitude)}
                }
                {fields.dial(Knob::Offset)}
                if periodic {
                    {fields.dial(Knob::Phase)}
                }
                if matches!(v.shape, Shape::Ramp | Shape::Square) {
                    {fields.dial(Knob::Duty)}
                }
                if v.shape == Shape::Ramp {
                    {key("Triangle · 50%", None, false, send, Command::DutyPercent(50.0))}
                }
                if v.mode == Mode::Sweep {
                    {fields.dial(Knob::Stop)}
                    {fields.dial(Knob::SweepTime)}
                }
            }
            {output_fields(v,send,periodic)}
            if v.shape == Shape::Noise {
                small {
                    "Repeatable noise at 50 MSa/s · The Vpp range is centered on the offset."
                }
            }
            if v.shape == Shape::Pulse {
                div {
                    class: "gen-section",
                    div {
                        class: "gen-compact gen-four",
                        {fields.pulse()}
                    }
                    small {
                        "Width at 50% · Rise 10–90% · Fall 90–10% · Each edge ≤ 62.5% of width"
                    }
                }
            }
            if v.shape == Shape::Harmonic {
                Orders {
                    id: v.id.clone(),
                    frequency: v.frequency_hz,
                    settings: v.harmonics.unwrap_or_default(),
                    send: move |h| send.call(Command::Harmonics(h)),
                }
            }
            if v.shape==Shape::Arbitrary || v.modulation.as_ref().is_some_and(modulation::Snapshot::arbitrary) || v.sum.as_ref().is_some_and(modulation::Sum::arbitrary) {
                Samples {
                    text: v.samples.iter().map(ToString::to_string).collect::<Vec<_>>().join(", "),
                    limit: if v.shape == Shape::Arbitrary && !v.point { 8192 } else { 16384 },
                    send,
                }
            }
        }
    }
}

#[component]
fn Samples(text: String, limit: usize, send: Callback<Command>) -> Element {
    let mut draft = use_signal(|| None::<String>);
    let current = draft.read();
    let value = current.as_deref().unwrap_or(&text);
    let tokens = value
        .split(',')
        .flat_map(|group| {
            let group = group.trim();
            group
                .is_empty()
                .then_some("")
                .into_iter()
                .chain(group.split_whitespace())
        })
        .collect::<Vec<_>>();
    let count = tokens.len();
    let samples = tokens
        .iter()
        .map(|text| text.parse::<f64>())
        .collect::<Result<Vec<_>, _>>()
        .ok()
        .filter(|data| (8..=limit).contains(&count) && data.iter().all(|v| v.abs() <= 1.0));
    let invalid = samples.is_none();
    rsx! {
        div {
            class: "gen-samples",
            label {
                "Arbitrary samples"
                textarea {
                    rows: "2",
                    value,
                    spellcheck: "false",
                    aria_invalid: invalid.to_string(),
                    oninput: move |event| draft.set(Some(event.value())),
                }
            }
            div {
                class: "gen-row",
                small {
                    role: invalid.then_some("alert"),
                    "{count} points · Enter 8–{limit} values from −1 to 1 separated by spaces or commas."
                }
                button {
                    class: "vi-key",
                    r#type: "button",
                    disabled: invalid || current.is_none(),
                    onclick: move |_| {
                        if let Some(values) = samples.clone() {
                            send.call(Command::Samples(values));
                            draft.set(None);
                        }
                    },
                    "Apply samples"
                }
            }
        }
    }
}

use super::entry::{Field, Numeric, ValueCommand};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
enum LevelEntry {
    HighVolts(f64),
    LowVolts(f64),
    RmsVolts(f64),
    Dbm(f64),
    PeriodSeconds(f64),
    WidthSeconds(f64),
}

#[derive(Clone, Copy)]
enum Input {
    Period,
    Dbm,
    Rate,
    High,
    Low,
    Rms,
    Load,
    Seed,
    Duty,
    Width,
    Rise,
    Fall,
}
impl Input {
    const fn label(self) -> &'static str {
        match self {
            Self::Period => "Period",
            Self::Dbm => "Level (dBm)",
            Self::Rate => "Sample rate",
            Self::High => "High level",
            Self::Low => "Low level",
            Self::Rms => "RMS voltage",
            Self::Load => "Load",
            Self::Seed => "Noise seed",
            Self::Duty => "Duty",
            Self::Width => "Pulse width",
            Self::Rise => "Rise time",
            Self::Fall => "Fall time",
        }
    }
}
struct Fields<'a> {
    v: &'a Snapshot,
    send: Callback<Command>,
}

impl Fields<'_> {
    fn input(
        &self,
        kind: Input,
        unit: &str,
        value: Option<f64>,
        bounds: (f64, f64),
        command: fn(f64) -> Command,
    ) -> Element {
        let label = kind.label();
        let v = self.v;
        let send = self.send;
        let field = Field {
            id: format!("{}-{}", v.id, label.replace(' ', "-")),
            label: label.into(),
            unit: unit.into(),
            value,
            min: bounds.0,
            max: bounds.1,
            disabled: match kind {
                Input::Period => v.point,
                Input::Dbm => v.load.is_none(),
                Input::Rate => !v.point,
                _ => false,
            },
            compact: false,
            pulse_period: matches!(kind, Input::Width).then_some(v.frequency_hz.recip()),
        };
        rsx! {
            Numeric {
                field,
                send: move |c: ValueCommand| {
                    let action = command(c.value);
                    if !c.unchanged {
                        send.call(action);
                    } else if let Command::Enter(entry) = action {
                        send.call(Command::Reapply(entry));
                    }
                },
            }
        }
    }

    fn pulse(&self) -> Element {
        let v = self.v;
        let period = v.frequency_hz.recip();
        let width = v.duty_percent / 100.0 / v.frequency_hz;
        let rise = v.rise_seconds.unwrap_or(10e-9);
        let fall = v.fall_seconds.unwrap_or(10e-9);
        let edge = |other: f64| (10e-9, (0.625 * width).min((period - width) / 0.625 - other));
        rsx! {
            {
                self.input(
                    Input::Duty,
                    "%",
                    Some(v.duty_percent),
                    (0.001, 99.999),
                    Command::DutyPercent,
                )
            }
            {
                self.input(
                    Input::Width,
                    "s",
                    Some(width),
                    (16e-9_f64.max(period * 0.00001), period * 0.99999),
                    |n| Command::Enter(LevelEntry::WidthSeconds(n)),
                )
            }
            {self.input(Input::Rise, "s", Some(rise), edge(fall), Command::RiseSeconds)}
            {self.input(Input::Fall, "s", Some(fall), edge(rise), Command::FallSeconds)}
        }
    }
}

use super::orders::{Harmonics, Orders};
use crate::instruments::controls::inputs::{Dial, DialCommand, RotaryDial, Scale};

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
enum Adjustment {
    FrequencyHz(f64),
    AmplitudeVpp(f64),
    OffsetVolts(f64),
    PhaseDegrees(f64),
    DutyPercent(f64),
    StopHz(f64),
    SweepSeconds(f64),
}

#[derive(Clone, Copy)]
enum Knob {
    Frequency,
    Amplitude,
    Offset,
    Phase,
    Duty,
    Stop,
    SweepTime,
}

impl Snapshot {
    fn maximum(&self) -> f64 {
        if self.shape == Shape::Harmonic {
            self.harmonics.unwrap_or_default().limit()
        } else {
            self.maximum
        }
    }
}

impl Knob {
    const fn adjustment(self, value: f64) -> Adjustment {
        match self {
            Self::Frequency => Adjustment::FrequencyHz(value),
            Self::Amplitude => Adjustment::AmplitudeVpp(value),
            Self::Offset => Adjustment::OffsetVolts(value),
            Self::Phase => Adjustment::PhaseDegrees(value),
            Self::Duty => Adjustment::DutyPercent(value),
            Self::Stop => Adjustment::StopHz(value),
            Self::SweepTime => Adjustment::SweepSeconds(value),
        }
    }

    fn bounds(self, v: &Snapshot) -> (f64, f64) {
        match self {
            Self::Frequency => (v.minimum, v.maximum()),
            Self::Amplitude => (0.0, 20.0),
            Self::Offset => (-10.0, 10.0),
            Self::Phase => (-360.0, 360.0),
            Self::Duty if v.shape == Shape::Square => (0.01, 99.99),
            Self::Duty => (0.0, 100.0),
            Self::Stop => (1e-6, v.maximum()),
            Self::SweepTime => (0.001, 500.0),
        }
    }
}

impl Fields<'_> {
    fn dial(&self, knob: Knob) -> Element {
        let v = self.v;
        let (min, max) = knob.bounds(v);
        let (label, unit, value, linked) = match knob {
            Knob::Frequency => ("Frequency", "Hz", v.frequency_hz, v.frequency_linked),
            Knob::Amplitude => ("Amplitude (Vpp)", "V", v.amplitude_vpp, v.amplitude_linked),
            Knob::Offset => ("Offset", "V", v.offset_volts, false),
            Knob::Phase => ("Phase", "°", v.phase_degrees, v.phase_linked),
            Knob::Duty => (
                if v.shape == Shape::Square {
                    "Duty"
                } else {
                    "Symmetry"
                },
                "%",
                v.duty_percent,
                false,
            ),
            Knob::Stop => ("Stop frequency", "Hz", v.stop_hz, false),
            Knob::SweepTime => ("Sweep time", "s", v.sweep_seconds, false),
        };
        let (coarse, fine) = match knob {
            Knob::Frequency | Knob::Stop | Knob::SweepTime => (2.0, 1.05),
            Knob::Amplitude | Knob::Offset => (0.1, 0.001),
            Knob::Phase => (15.0, 1.0),
            Knob::Duty => (5.0, 0.1),
        };
        let logarithmic = matches!(knob, Knob::Frequency | Knob::Stop | Knob::SweepTime);
        let disabled = v.disabled
            || match knob {
                Knob::Frequency => v.point,
                Knob::Phase => v
                    .modulation
                    .as_ref()
                    .is_some_and(modulation::Snapshot::phase_modulated),
                _ => false,
            };
        let view = Dial {
            id: format!("{}-{}", v.id, label.replace(' ', "-")),
            label: label.into(),
            unit: unit.into(),
            linked,
            disabled,
            scale: Scale {
                value,
                min,
                max,
                coarse,
                fine,
                logarithmic,
            },
        };
        let send = self.send;
        rsx! {
            RotaryDial {
                view,
                send: move |cmd: DialCommand| {
                    let adjustment = knob.adjustment(cmd.value);
                    if Some(cmd.value) != Some(value) {
                        send.call(Command::Adjust(adjustment));
                    } else if matches!(knob, Knob::Frequency | Knob::Amplitude | Knob::Phase) {
                        send.call(Command::Repeat(adjustment));
                    }
                },
            }
        }
    }
}

fn mode_controls(v: &Snapshot, send: Callback<Command>, periodic: bool) -> Element {
    let only = v.coupled || !periodic || v.shape == Shape::Harmonic || v.point;
    rsx! {
        div {
            class: "gen-row gen-shapes",
            for (shape, label) in Shape::ALL {
                {
                    key(
                        label,
                        Some(v.shape == shape),
                        v.blocked.contains(&shape),
                        send,
                        Command::Shape(shape),
                    )
                }
            }
        }
        div {
            class: "gen-row gen-modes",
            {
                key(
                    "Continuous",
                    Some(v.mode == Mode::Continuous),
                    false,
                    send,
                    Command::Mode(Mode::Continuous),
                )
            }
            {
                key(
                    "Sweep",
                    Some(v.mode == Mode::Sweep),
                    only || v.shape == Shape::Pulse,
                    send,
                    Command::Mode(Mode::Sweep),
                )
            }
            {
                key(
                    "Burst",
                    Some(v.mode == Mode::Burst),
                    only && v.shape != Shape::Noise,
                    send,
                    Command::Mode(Mode::Burst),
                )
            }
            {
                key(
                    "Modulation",
                    Some(v.mode == Mode::Modulation),
                    only,
                    send,
                    Command::Mode(Mode::Modulation),
                )
            }
            {
                key("Sum", Some(v.sum.is_some()), !v.can_sum, send, Command::Sum { enabled: v.sum.is_none() })
            }
        }
    }
}

fn arbitrary_timing(v: &Snapshot, send: Callback<Command>) -> Element {
    let duration = crate::instruments::units::reading(f64::from(v.count) / v.rate, "s");
    let rate = v.rate.min(60e6);
    let fields = Fields { v, send };
    rsx! {
        if v.shape == Shape::Arbitrary {
            div {
                class: "gen-section",
                div {
                    class: "gen-compact gen-two",
                    label {
                        "Arbitrary timing"
                        select {
                            disabled: v.coupled,
                            value: if v.point { "sampleRate" } else { "frequency" },
                            onchange: move |event| {
                                send.call(Command::SampleRateHz((event.value() == "sampleRate").then_some(rate)));
                            },
                            option {
                                value: "frequency",
                                selected: !v.point,
                                disabled: v.count > 8192,
                                "Frequency"
                            }
                            option {
                                value: "sampleRate",
                                selected: v.point,
                                disabled: v.coupled,
                                "Sample rate"
                            }
                        }
                    }
                    {
                        fields
                            .input(
                                Input::Rate,
                                "Sa/s",
                                v.point.then_some(v.rate),
                                (1e-6, 60e6),
                                |n| Command::SampleRateHz(Some(n)),
                            )
                    }
                }
                small {
                    if v.point {
                        "Hold each sample · {duration} per cycle"
                    } else {
                        "Interpolate between samples over one period."
                    }
                    if v.count > 8192 {
                        " Apply 8192 or fewer points to return to frequency timing."
                    }
                }
            }
        }
    }
}

fn level_fields(v: &Snapshot, send: Callback<Command>, periodic: bool) -> Element {
    let fields = Fields { v, send };
    rsx! {
        if v.shape != Shape::Dc {
            {
                fields
                    .input(
                        Input::High,
                        "V",
                        Some(v.offset_volts + v.amplitude_vpp / 2.0),
                        (-20.0, 20.0),
                        |n| Command::Enter(LevelEntry::HighVolts(n)),
                    )
            }
            {
                fields
                    .input(
                        Input::Low,
                        "V",
                        Some(v.offset_volts - v.amplitude_vpp / 2.0),
                        (-20.0, 20.0),
                        |n| Command::Enter(LevelEntry::LowVolts(n)),
                    )
            }
        }
        if periodic {
            {
                fields
                    .input(
                        Input::Rms,
                        "V",
                        v.rms,
                        (0.0, 20.0),
                        |n| Command::Enter(LevelEntry::RmsVolts(n)),
                    )
            }
            {
                fields
                    .input(
                        Input::Dbm,
                        "dBm",
                        v.load.and(v.dbm),
                        (-300.0, 60.0),
                        |n| Command::Enter(LevelEntry::Dbm(n)),
                    )
            }
            {
                fields
                    .input(
                        Input::Period,
                        "s",
                        Some(v.frequency_hz.recip()),
                        (v.maximum().recip(), v.minimum.recip()),
                        |n| Command::Enter(LevelEntry::PeriodSeconds(n)),
                    )
            }
        }
    }
}

fn output_fields(v: &Snapshot, send: Callback<Command>, periodic: bool) -> Element {
    let high_z = v.load.is_none();
    let fields = Fields { v, send };
    rsx! {
        div {
            class: "gen-compact gen-four",
            {level_fields(v,send,periodic)}
            label {
                "Output load"
                select {
                    value: if high_z { "high" } else { "finite" },
                    onchange: move |event| {
                        send.call(Command::LoadOhms((event.value() == "finite").then_some(50.0)));
                    },
                    option {
                        value: "high",
                        selected: high_z,
                        "High Z"
                    }
                    option {
                        value: "finite",
                        selected: !high_z,
                        "Resistive"
                    }
                }
            }
            if !high_z {
                {
                    fields
                        .input(
                            Input::Load,
                            "Ω",
                            v.load,
                            (1.0, 10_000.0),
                            |n| Command::LoadOhms(Some(n)),
                        )
                }
            }
            if v.shape == Shape::Noise {
                {
                    fields
                        .input(
                            Input::Seed,
                            "",
                            Some(f64::from(v.noise_seed)),
                            (0.0, f64::from(u32::MAX)),
                            Command::NoiseSeed,
                        )
                }
            }
            if periodic {
                small {
                    class: "gen-note",
                    if v.mode == Mode::Modulation || v.sum.is_some() {
                        "Carrier RMS and dBm only."
                    } else if high_z {
                        "dBm needs a resistive load."
                    } else {
                        "AC RMS at set load."
                    }
                }
            }
        }
    }
}
