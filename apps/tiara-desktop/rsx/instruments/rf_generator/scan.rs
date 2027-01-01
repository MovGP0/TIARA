use super::{choice, key};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

use super::sweep::SweepCommand;
use serde_json::json;

#[derive(Clone, Deserialize, Serialize)]
pub(super) struct Settings {
    mode: String,
    sweep: String,
    pub point: String,
    falling: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            mode: "once".into(),
            sweep: "auto".into(),
            point: "auto".into(),
            falling: false,
        }
    }
}

#[derive(Default, Deserialize)]
pub(super) struct Status {
    phase: Phase,
    cycle: u64,
}

#[derive(Default, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Phase {
    #[default]
    Idle,
    Single,
    Sweep,
    Point,
    Running,
    Complete,
}

impl Phase {
    const fn label(self) -> &'static str {
        match self {
            Self::Idle => "Enable RF output to run the sweep.",
            Self::Single => "Press Single to arm the sweep.",
            Self::Sweep => "Waiting for sweep trigger",
            Self::Point => "Waiting for point trigger",
            Self::Running => "Sweeping",
            Self::Complete => "Sweep complete · holding final carrier",
        }
    }
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub(super) enum Command {
    Mode(String),
    Sweep(String),
    Point(String),
    Edge(String),
    Single,
    Reset,
    Key,
    Bus,
    Falling,
    Rising,
}

pub(super) fn use_scan(
    settings: Option<&Settings>,
    reply: Callback<SweepCommand>,
) -> Callback<Command> {
    let settings = settings.cloned().unwrap_or_default();
    use_callback(move |command: Command| {
        let mut next = settings.clone();
        match command {
            Command::Mode(value) => next.mode = value,
            Command::Sweep(value) => next.sweep = value,
            Command::Point(value) => next.point = value,
            Command::Edge(value) => next.falling = value == "falling",
            event => {
                reply.call(SweepCommand::Scan { value: event });
                return;
            }
        }
        reply.call(SweepCommand::Change {
            value: json!({"scan":next}),
        });
    })
}

pub(super) fn render(
    settings: Option<&Settings>,
    status: Option<&Status>,
    disabled: bool,
    discrete: bool,
    send: Callback<Command>,
) -> Element {
    let fallback = Settings::default();
    let v = settings.unwrap_or(&fallback);
    let initial = Status::default();
    let status = status.unwrap_or(&initial);
    let waiting = match status.phase {
        Phase::Sweep => v.sweep.as_str(),
        Phase::Point => v.point.as_str(),
        _ => "",
    };
    let inactive = disabled || status.phase == Phase::Idle;
    let active = |kind: &str| v.sweep == kind || v.point == kind;
    let sources = &[
        ("auto", "Auto"),
        ("key", "Key"),
        ("bus", "Bus"),
        ("external", "External"),
    ];
    let modes = &[
        ("once", "Once on enable"),
        ("continuous", "Continuous"),
        ("single", "Single"),
    ];
    let edge = if v.falling { "falling" } else { "rising" };
    rsx! {
        div { class: "bench-keys",
            {choice("Sweep mode", &v.mode, modes, disabled, send, Command::Mode)}
            {choice("Sweep trigger", &v.sweep, sources, disabled, send, Command::Sweep)}
            {choice("Point trigger", &v.point, sources, disabled || !discrete, send, Command::Point)}
            if active("external") {
                {choice("Trigger edge", edge, &[("rising","Rising"),("falling","Falling")], disabled, send, Command::Edge)}
            }
        }
        div { class: "bench-keys",
            {key("Single", inactive, None, send, Command::Single)}
            {key("Reset sweep", inactive, None, send, Command::Reset)}
            if active("key") { {key("Key Trig", inactive || waiting != "key", None, send, Command::Key)} }
            if active("bus") { {key("Bus *TRG", inactive || waiting != "bus", None, send, Command::Bus)} }
            if active("external") {
                {key(if v.falling { "Simulate falling edge" } else { "Simulate rising edge" },
                    inactive || waiting != "external", None, send, if v.falling { Command::Falling } else { Command::Rising })}
            }
        }
        strong { role: "status", {status.phase.label()} if status.cycle > 0 { " · Pass {status.cycle}" } }
        small {
            if !discrete { "Select Step or List to trigger individual points." }
            else if v.point != "auto" { "Each point trigger selects one row and holds it until the next event." }
            else { "Automatic points use the programmed dwell times." }
        }
    }
}
