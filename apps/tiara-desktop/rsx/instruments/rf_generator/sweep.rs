use super::{choice, key, slot};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Snapshot {
    sweep: bool,
    blocked: bool,
    mode: Mode,
    error: String,
    program: Option<Program>,
    count: usize,
    offset: usize,
    point: Option<usize>,
    rows: Vec<(String, f64, String)>,
}

#[derive(Deserialize, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Mode {
    Chirp,
    Step,
    List,
}

impl Mode {
    const fn value(self) -> &'static str {
        match self {
            Self::Chirp => "chirp",
            Self::Step => "step",
            Self::List => "list",
        }
    }
}

#[derive(Deserialize)]
struct Program {
    manner: String,
    down: bool,
    triangle: bool,
    logarithmic: bool,
}

#[derive(Serialize, Clone)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
enum Command {
    Sweep,
    Mode(String),
    Manner(String),
    Direction(String),
    Shape(String),
    Spacing(String),
    Previous,
    Next,
}

crate::instrument_view!(RfSweep, Snapshot, Command, render);

fn render(v: &Snapshot, send: Callback<Command>) -> Element {
    let step = v.mode == Mode::Step;
    let types = &[
        ("chirp", "Continuous ramp"),
        ("step", "Step"),
        ("list", "List"),
    ];
    rsx! {
        section { class: "rf-group", aria_label: "RF sweep",
            div { class: "bench-keys",
                {key("Sweep", v.blocked, Some(v.sweep), send, Command::Sweep)}
                {choice("Sweep type", v.mode.value(), types, v.blocked, send, Command::Mode)}
                if v.mode == Mode::List { {slot("file")} }
            }
            if !v.error.is_empty() { span { role: "alert", "{v.error}" } }
            if v.mode == Mode::List && v.count == 0 {
                small { "Load a text or CSV file with units, e.g. 1 MHz, −10 dBm, 200 ms. The current sweep stays unchanged until loaded." }
            }
            if let Some(program) = &v.program { {axes(program, v.blocked, step, send)} }
            if step || (v.sweep && v.mode == Mode::Chirp) {
                div { class: "bench-fields", {slot("frequency")}
                    if step {
                        {slot("level")} {slot("points")} {slot("dwell")}
                    } else { {slot("time")} }
                }
            }
            if v.count > 0 { {list(v, send)} }
            if v.sweep { {slot("scan")} }
        }
    }
}

fn axes(p: &Program, blocked: bool, step: bool, send: Callback<Command>) -> Element {
    let manner = &[
        ("frequency", "Frequency"),
        ("level", "Level"),
        ("both", "Freq & level"),
    ];
    let direction = if p.down { "down" } else { "forward" };
    let shape = if p.triangle { "triangle" } else { "ramp" };
    let spacing = if p.logarithmic { "log" } else { "linear" };
    rsx! {
        div { class: "bench-keys",
            {choice("Sweep manner", &p.manner, manner, blocked, send, Command::Manner)}
            {choice("Direction", direction, &[("forward","Forward"),("down","Down")], blocked, send, Command::Direction)}
            {choice("Shape", shape, &[("ramp","Ramp"),("triangle","Triangle")], blocked, send, Command::Shape)}
        }
        if step {
            div { class: "bench-keys",
                {choice("Spacing", spacing, &[("linear","Linear"),("log","Log frequency")], blocked || p.manner == "level", send, Command::Spacing)}
                small { "Level spacing is linear in dBm." }
            }
        }
    }
}

fn list(v: &Snapshot, send: Callback<Command>) -> Element {
    rsx! {
        table { aria_label: "Sweep list",
            thead { tr { th { "Point" } th { "Frequency" } th { "Level" } th { "Dwell" } } }
            tbody {
                for (i,(frequency, level, dwell)) in v.rows.iter().enumerate() {
                    tr { aria_current: (Some(v.offset+i+1) == v.point).to_string(),
                        td { "{v.offset + i + 1}" } td { "{frequency}" } td { "{level} dBm" } td { "{dwell}" }
                    }
                }
            }
        }
        if v.count > 8 {
            div { class: "bench-keys",
                {key("Previous", v.offset == 0, None, send, Command::Previous)}
                small { "{v.count} points" }
                {key("Next", v.offset + v.rows.len() >= v.count, None, send, Command::Next)}
            }
        }
    }
}
