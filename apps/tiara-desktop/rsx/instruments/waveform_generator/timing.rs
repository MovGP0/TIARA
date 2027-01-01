use super::{
    choice,
    entry::{Field, Numeric, ValueCommand},
    key,
};
use crate::instruments::units::reading;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
pub(super) struct Snapshot {
    id: String,
    channel: u8,
    enabled: bool,
    pending: bool,
    timing: Option<Timing>,
    wave: Wave,
    sweep: Sweep,
    burst: Burst,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Wave {
    mode: Mode,
    shape: Shape,
    frequency_hz: f64,
    stop_hz: f64,
    sweep_seconds: f64,
    burst_cycles: f64,
    burst_period_seconds: f64,
}

use super::controls::{Mode, Shape};
#[derive(Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum State {
    Off,
    Waiting,
    Delay,
    Running,
    Finishing,
}
impl State {
    const fn labels(self) -> (&'static str, &'static str) {
        match self {
            Self::Off => ("off", "Off"),
            Self::Waiting => ("waiting", "Waiting"),
            Self::Delay => ("delay", "Delay"),
            Self::Running => ("running", "Running"),
            Self::Finishing => ("finishing", "Finishing"),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Timing {
    state: State,
    frequency_hz: Option<f64>,
    external_high: bool,
    marker_seconds: Option<f64>,
    marker_high: bool,
}

#[derive(Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Trigger {
    Internal,
    Manual,
    External,
}
impl Trigger {
    const fn name(self) -> &'static str {
        match self {
            Self::Internal => "internal",
            Self::Manual => "manual",
            Self::External => "external",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum SweepKind {
    Linear,
    Log,
    Step,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Sweep {
    kind: SweepKind,
    points: f64,
    start_hold_seconds: f64,
    stop_hold_seconds: f64,
    return_seconds: f64,
    marker_hz: Option<f64>,
    trigger: Trigger,
    falling: bool,
}
impl Sweep {
    pub(super) const fn hint(&self) -> &'static str {
        match (self.trigger, self.marker_hz, self.kind) {
            (Trigger::External, _, _) => "External triggering uses the sync connector as an input.",
            (_, None, _) => {
                "Sync switches halfway through the full sweep, including holds and return."
            }
            (_, _, SweepKind::Step) => "Sync switches at the step closest to the marker.",
            _ => "Sync switches at the sweep marker.",
        }
    }
}
#[derive(Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum BurstKind {
    Finite,
    Infinite,
    Gated,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Burst {
    kind: BurstKind,
    trigger: Trigger,
    falling: bool,
    delay_seconds: f64,
    idle: String,
    idle_point: f64,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum TimingCommand {
    Change(Patch),
    Reapply(Patch),
    Fire(GeneratorEvent),
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum GeneratorEvent {
    Trigger { channel: u8 },
    External { channel: u8, high: bool },
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Patch {
    Sweep(SweepPatch),
    Burst(BurstPatch),
    MarkerEnabled(bool),
    BurstCycles(f64),
    BurstPeriodSeconds(f64),
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum SweepPatch {
    Trigger(Trigger),
    Falling(bool),
    Kind(String),
    Points(f64),
    StartHoldSeconds(f64),
    StopHoldSeconds(f64),
    ReturnSeconds(f64),
    MarkerHz(f64),
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum BurstPatch {
    Trigger(Trigger),
    Falling(bool),
    Kind(String),
    Idle(String),
    IdlePoint(f64),
    DelaySeconds(f64),
}

impl Snapshot {
    const fn sweeping(&self) -> bool {
        matches!(self.wave.mode, Mode::Sweep)
    }
    const fn source(&self) -> Trigger {
        if self.sweeping() {
            self.sweep.trigger
        } else {
            self.burst.trigger
        }
    }
    fn minimum_period(&self) -> f64 {
        self.wave.burst_cycles / self.wave.frequency_hz + 1e-6
    }
    fn available(&self) -> bool {
        self.wave.burst_cycles <= 500_000.0 && self.minimum_period() <= 500.0
    }
}

fn trigger(v: &Snapshot, send: Callback<TimingCommand>) -> Element {
    let sweep = v.sweeping();
    let source = v.source();
    let gated = !sweep && v.burst.kind == BurstKind::Gated;
    let internal = sweep
        || (v.burst.kind == BurstKind::Finite && (source == Trigger::Internal || v.available()));
    let falling = if sweep {
        v.sweep.falling
    } else {
        v.burst.falling
    };
    let (label, value, options) = if gated {
        (
            "Gate polarity",
            if falling { "low" } else { "high" },
            &[("high", "Active high"), ("low", "Active low")],
        )
    } else {
        (
            "Trigger edge",
            if falling { "falling" } else { "rising" },
            &[("rising", "Rising"), ("falling", "Falling")],
        )
    };
    rsx! {
        label {
            "Trigger source"
            select {
                value: source.name(),
                disabled: gated,
                onchange: move |event| {
                    let trigger = match event.value().as_str() {
                        "internal" => Trigger::Internal,
                        "manual" => Trigger::Manual,
                        "external" => Trigger::External,
                        _ => return,
                    };
                    send.call(
                        TimingCommand::Change(
                            if sweep {
                                Patch::Sweep(SweepPatch::Trigger(trigger))
                            } else {
                                Patch::Burst(BurstPatch::Trigger(trigger))
                            },
                        ),
                    );
                },
                for option in [Trigger::Internal, Trigger::Manual, Trigger::External] {
                    option {
                        value: option.name(),
                        selected: source == option,
                        disabled: match option {
                            Trigger::Internal => !internal,
                            Trigger::Manual => gated,
                            Trigger::External => false,
                        },
                        {
                            match option {
                                Trigger::Internal => "Internal",
                                Trigger::Manual => "Manual",
                                Trigger::External => "External",
                            }
                        }
                    }
                }
            }
        }
        if source == Trigger::External {
            label {
                "{label}"
                select {
                    value,
                    onchange: move |event| {
                        let falling = matches!(event.value().as_str(), "low" | "falling");
                        send.call(
                            TimingCommand::Change(
                                if sweep {
                                    Patch::Sweep(SweepPatch::Falling(falling))
                                } else {
                                    Patch::Burst(BurstPatch::Falling(falling))
                                },
                            ),
                        );
                    },
                    for &(id, text) in options {
                        option {
                            value: id,
                            selected: value == id,
                            "{text}"
                        }
                    }
                }
            }
        }
    }
}

struct Editor<'a> {
    snapshot: &'a Snapshot,
    send: Callback<TimingCommand>,
}
impl Editor<'_> {
    fn field(
        &self,
        label: &str,
        unit: &str,
        value: f64,
        range: (f64, f64),
        disabled: bool,
        patch: fn(f64) -> Patch,
    ) -> Element {
        let id = format!(
            "{}-{}-{disabled}",
            self.snapshot.id,
            label.replace(' ', "-")
        );
        let field = Field {
            id,
            label: label.into(),
            unit: unit.into(),
            value: Some(value),
            min: range.0,
            max: range.1,
            disabled,
            compact: false,
            pulse_period: None,
        };
        let send = self.send;
        rsx! {
            Numeric {
                field,
                send: move |cmd: ValueCommand| {
                    let edit = patch(cmd.value);
                    if !cmd.unchanged {
                        send.call(TimingCommand::Change(edit));
                    } else if matches!(
                        edit,
                        Patch::Sweep(SweepPatch::MarkerHz(_)) | Patch::BurstPeriodSeconds(_)
                    ) {
                        send.call(TimingCommand::Reapply(edit));
                    }
                },
            }
        }
    }
}

fn sweep_fields(v: &Snapshot, send: Callback<TimingCommand>) -> Element {
    use SweepPatch::{MarkerHz, Points, ReturnSeconds, StartHoldSeconds, StopHoldSeconds};
    let s = &v.sweep;
    let wave = &v.wave;
    let editor = Editor { snapshot: v, send };
    let low = wave.frequency_hz.min(wave.stop_hz);
    let high = wave.frequency_hz.max(wave.stop_hz);
    let marked = s.marker_hz.is_some();
    let points = editor.field(
        "Step points",
        "",
        s.points,
        (2.0, 1024.0),
        s.kind != SweepKind::Step,
        |n| Patch::Sweep(Points(n)),
    );
    let kind = match s.kind {
        SweepKind::Linear => "linear",
        SweepKind::Log => "log",
        SweepKind::Step => "step",
    };

    rsx! {
        div {
            class: "gen-compact gen-three",
            {
                choice(
                    "Sweep type",
                    kind,
                    &[("linear", "Linear"), ("log", "Log"), ("step", "Step")],
                    false,
                    send,
                    |s| TimingCommand::Change(Patch::Sweep(SweepPatch::Kind(s))),
                )
            }
            {trigger(v, send)}
            if s.trigger != Trigger::External {
                {points.clone()}
            }
            {
                editor
                    .field(
                        "Start hold",
                        "s",
                        s.start_hold_seconds,
                        (0.0, 500.0),
                        false,
                        |n| Patch::Sweep(StartHoldSeconds(n)),
                    )
            }
            {
                editor
                    .field(
                        "Stop hold",
                        "s",
                        s.stop_hold_seconds,
                        (0.0, 500.0),
                        false,
                        |n| Patch::Sweep(StopHoldSeconds(n)),
                    )
            }
            {
                editor
                    .field(
                        "Return time",
                        "s",
                        s.return_seconds,
                        (0.0, 500.0),
                        false,
                        |n| Patch::Sweep(ReturnSeconds(n)),
                    )
            }
            if s.trigger == Trigger::External {
                {points}
            }
            {
                editor
                    .field(
                        "Marker frequency",
                        "Hz",
                        s.marker_hz.unwrap_or_else(|| f64::midpoint(low, high)),
                        (low, high),
                        !marked,
                        |n| Patch::Sweep(MarkerHz(n)),
                    )
            }
            label {
                class: "gen-suppress",
                input {
                    r#type: "checkbox",
                    checked: marked,
                    onchange: move |event| send.call(TimingCommand::Change(Patch::MarkerEnabled(event.checked()))),
                }
                "Marker"
            }
        }
        {sweep_readout(v)}
    }
}

fn burst_fields(v: &Snapshot, send: Callback<TimingCommand>) -> Element {
    let b = &v.burst;
    let wave = &v.wave;
    let editor = Editor { snapshot: v, send };
    let gated = b.kind == BurstKind::Gated;
    let noise = wave.shape == Shape::Noise;
    let kind = match b.kind {
        BurstKind::Finite => "finite",
        BurstKind::Infinite => "infinite",
        BurstKind::Gated => "gated",
    };
    let max = if b.trigger == Trigger::Internal {
        500_000.0_f64.min(((500.0 - 1e-6) * wave.frequency_hz).floor())
    } else {
        1e6
    };
    rsx! {
        div {
            class: "gen-compact gen-three",
            label {
                "Burst type"
                select {
                    value: kind,
                    disabled: noise,
                    onchange: move |event| {
                        send.call(TimingCommand::Change(Patch::Burst(BurstPatch::Kind(event.value()))));
                    },
                    for (id, label) in [("finite", "N cycles"), ("infinite", "Infinite"), ("gated", "Gated")] {
                        option {
                            value: id,
                            selected: kind == id,
                            disabled: noise && id != "gated",
                            "{label}"
                        }
                    }
                }
            }
            {trigger(v, send)}
            if b.kind == BurstKind::Finite {
                {
                    editor
                        .field(
                            "Burst cycles",
                            "",
                            wave.burst_cycles,
                            (1.0, max),
                            false,
                            Patch::BurstCycles,
                        )
                }
                if b.trigger == Trigger::Internal {
                    {
                        editor
                            .field(
                                "Burst period",
                                "s",
                                wave.burst_period_seconds,
                                (v.minimum_period(), 500.0),
                                false,
                                Patch::BurstPeriodSeconds,
                            )
                    }
                }
            }
            if !gated {
                {
                    editor
                        .field(
                            "Burst delay",
                            "s",
                            b.delay_seconds,
                            (0.0, 100.0),
                            false,
                            |n| Patch::Burst(BurstPatch::DelaySeconds(n)),
                        )
                }
            }
            {idle_fields(v,send)}
        }
        if gated {
            small {
                if noise {
                    "Noise stops as soon as the gate closes."
                } else {
                    "When the gate closes, the current cycle finishes before idle."
                }
            }
        } else if b.kind == BurstKind::Finite && !v.available() {
            small {
                "Internal triggering needs at most 500,000 cycles within 500 s."
            }
        }
    }
}

pub(super) fn render(v: &Snapshot, send: Callback<TimingCommand>) -> Element {
    let live = v.timing.as_ref();
    let state = live.map_or(State::Off, |t| t.state);
    let (name, title) = state.labels();
    let label = if live.is_none() && v.enabled {
        "Timing unavailable"
    } else {
        title
    };
    let blocked = v.pending || !v.enabled || live.is_none();
    let high = live.is_some_and(|t| t.external_high);
    let channel = v.channel;
    rsx! {
        section {
            class: "gen-section gen-source gen-timing",
            aria_label: "Generator timing",
            div {
                class: "gen-clock",
                strong {
                    "data-state": name,
                    "{label}"
                }
                if let Some(hz) = live.and_then(|t| t.frequency_hz) {
                    div {
                        small {
                            "Frequency now"
                        }
                        output {
                            aria_label: "Frequency now",
                            aria_live: "off",
                            {reading(hz, "Hz")}
                        }
                    }
                }
                if v.source() == Trigger::External {
                    button {
                        class: "vi-key",
                        r#type: "button",
                        aria_pressed: high.to_string(),
                        disabled: blocked,
                        onclick: move |_| {
                            send
                                .call(
                                    TimingCommand::Fire(GeneratorEvent::External {
                                        channel,
                                        high: !high,
                                    }),
                                );
                        },
                        span {
                            class: "vi-lamp",
                            aria_hidden: "true",
                        }
                        "External TTL"
                        span {
                            aria_hidden: "true",
                            if high {
                                " · High"
                            } else {
                                " · Low"
                            }
                        }
                    }
                } else if v.source() == Trigger::Manual {
                    {
                        key(
                            "Trigger",
                            None,
                            blocked || state != State::Waiting,
                            send,
                            TimingCommand::Fire(GeneratorEvent::Trigger { channel }),
                        )
                    }
                }
            }
            if v.sweeping() {
                {sweep_fields(v, send)}
            } else {
                {burst_fields(v, send)}
            }
        }
    }
}

fn sweep_readout(v: &Snapshot) -> Element {
    let s = &v.sweep;
    let wave = &v.wave;
    let start = reading(wave.frequency_hz, "Hz");
    let stop = reading(wave.stop_hz, "Hz");
    let cycle = s.start_hold_seconds + wave.sweep_seconds + s.stop_hold_seconds + s.return_seconds;
    let mut times = vec![("Cycle time", reading(cycle, "s"))];
    if s.kind == SweepKind::Step {
        times.push(("Step time", reading(wave.sweep_seconds / s.points, "s")));
    }
    let live = v.timing.as_ref();
    times.push((
        "Marker time",
        live.and_then(|t| t.marker_seconds)
            .map_or_else(|| "—".into(), |n| reading(n, "s")),
    ));
    times.push((
        "Marker output",
        live.map_or("—", |t| if t.marker_high { "High" } else { "Low" })
            .into(),
    ));
    rsx! {
        small {
            "Sweep from {start} to {stop}. "
            {s.hint()}
        }
        div {
            class: "gen-times",
            for (name, value) in times {
                div {
                    small {
                        "{name}"
                    }
                    output {
                        aria_label: name,
                        aria_live: "off",
                        "{value}"
                    }
                }
            }
        }
    }
}

fn idle_fields(v: &Snapshot, send: Callback<TimingCommand>) -> Element {
    let b = &v.burst;
    let editor = Editor { snapshot: v, send };
    rsx! {
        {
            choice(
                "Idle level",
                &b.idle,
                &[
                    ("center", "Center"),
                    ("first", "First point"),
                    ("top", "Top"),
                    ("bottom", "Bottom"),
                    ("point", "Point"),
                ],
                false,
                send,
                |s| TimingCommand::Change(Patch::Burst(BurstPatch::Idle(s))),
            )
        }
        if b.idle == "point" {
            {
                editor
                    .field(
                        "Idle point",
                        "",
                        b.idle_point,
                        (0.0, 16383.0),
                        false,
                        |n| Patch::Burst(BurstPatch::IdlePoint(n)),
                    )
            }
        }
    }
}
