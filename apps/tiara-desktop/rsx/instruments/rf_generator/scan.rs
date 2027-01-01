use super::{choice, key};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Snapshot {
    mode: String,
    sweep: String,
    point: String,
    falling: bool,
    discrete: bool,
    disabled: bool,
    phase: Phase,
    cycle: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Phase {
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
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
enum Command {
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

crate::instrument_view!(RfScan, Snapshot, Command, render);

fn render(v: &Snapshot, send: Callback<Command>) -> Element {
    let waiting = match v.phase {
        Phase::Sweep => v.sweep.as_str(),
        Phase::Point => v.point.as_str(),
        _ => "",
    };
    let inactive = v.disabled || v.phase == Phase::Idle;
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
            {choice("Sweep mode", &v.mode, modes, v.disabled, send, Command::Mode)}
            {choice("Sweep trigger", &v.sweep, sources, v.disabled, send, Command::Sweep)}
            {choice("Point trigger", &v.point, sources, v.disabled || !v.discrete, send, Command::Point)}
            if active("external") {
                {choice("Trigger edge", edge, &[("rising","Rising"),("falling","Falling")], v.disabled, send, Command::Edge)}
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
        strong { role: "status", {v.phase.label()} if v.cycle > 0 { " · Pass {v.cycle}" } }
        small {
            if !v.discrete { "Select Step or List to trigger individual points." }
            else if v.point != "auto" { "Each point trigger selects one row and holds it until the next event." }
            else { "Automatic points use the programmed dwell times." }
        }
    }
}
