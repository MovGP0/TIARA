use super::{FileCommand, Modulation, choice, key, scan};
use crate::instruments::{
    controls::inputs::{Dial, DialCommand, RotaryDial, Scale},
    rf_math::{Point, points},
    units::editable,
};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Deserialize)]
struct Snapshot {
    id: String,
    settings: Settings,
    disabled: bool,
    point: Option<usize>,
    scan: Option<scan::Status>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Settings {
    sweep: bool,
    stop_hz: f64,
    sweep_seconds: f64,
    modulation: Modulation,
    modulation_enabled: bool,
    program: Option<Program>,
    scan: Option<scan::Settings>,
}

impl Settings {
    const fn dwell(&self) -> f64 {
        if !self.modulation_enabled {
            return 0.02;
        }
        match self.modulation {
            Modulation::Am => 0.03,
            Modulation::Pulse => 0.05,
            Modulation::Fm | Modulation::Pm => 0.2,
        }
    }
}

#[derive(Clone, Deserialize, Serialize)]
struct Program {
    manner: String,
    down: bool,
    triangle: bool,
    sequence: Sequence,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Sequence {
    Step(Step),
    List { rows: Vec<Point> },
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Step {
    points: f64,
    dwell_seconds: f64,
    stop_dbm: f64,
    logarithmic: bool,
}

impl Default for Step {
    fn default() -> Self {
        Self {
            points: 91.,
            dwell_seconds: 0.2,
            stop_dbm: 0.,
            logarithmic: false,
        }
    }
}

#[derive(Clone)]
enum Command {
    File(FileCommand),
    Sweep,
    Mode(String),
    Manner(String),
    Direction(String),
    Shape(String),
    Spacing(String),
    Previous,
    Next,
    Frequency(f64),
    Time(f64),
    Level(f64),
    Points(f64),
    Dwell(f64),
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub(super) enum SweepCommand {
    Change { value: Value },
    Scan { value: scan::Command },
}

crate::instrument_view!(RfSweep, Snapshot, SweepCommand, render);

fn edit(settings: &Settings, action: Command) -> Value {
    match action {
        Command::Sweep => return json!({"sweep":!settings.sweep}),
        Command::Frequency(value) => return json!({"stopHz":value}),
        Command::Time(value) => return json!({"sweepSeconds":value}),
        Command::Mode(ref mode) if mode == "chirp" => {
            let mut patch = json!({"program":null});
            if let Some(mut scan) = settings.scan.clone() {
                "auto".clone_into(&mut scan.point);
                patch["scan"] = json!(scan);
            }
            return patch;
        }
        _ => {}
    }
    let mut program = settings.program.clone().unwrap_or_else(|| Program {
        manner: "frequency".into(),
        down: false,
        triangle: false,
        sequence: Sequence::Step(Step::default()),
    });
    match action {
        Command::Mode(_) => program.sequence = Sequence::Step(Step::default()),
        Command::Manner(manner) => {
            if manner == "level"
                && let Sequence::Step(step) = &mut program.sequence
            {
                step.logarithmic = false;
            }
            program.manner = manner;
        }
        Command::Direction(value) => program.down = value == "down",
        Command::Shape(value) => program.triangle = value == "triangle",
        _ => {
            if let Sequence::Step(step) = &mut program.sequence {
                match action {
                    Command::Spacing(value) => step.logarithmic = value == "log",
                    Command::Level(value) => step.stop_dbm = value,
                    Command::Points(value) => step.points = value,
                    Command::Dwell(value) => step.dwell_seconds = value,
                    _ => {}
                }
            }
        }
    }
    json!({"program":program})
}

fn import(settings: &Settings, text: &str) -> Result<Value, String> {
    let rows = points(text)?;
    let dwell = settings.dwell();
    if rows.iter().any(|row| row.dwell_seconds < dwell) {
        return Err(format!(
            "Each point requires at least {} dwell with this modulation.",
            editable(dwell, "s")
        ));
    }
    let program = settings.program.as_ref();
    Ok(json!({
        "program":{
            "manner":program.map_or("both",|p|p.manner.as_str()),
            "down":program.is_some_and(|p|p.down),
            "triangle":program.is_some_and(|p|p.triangle),
            "sequence":Sequence::List{rows},
        }
    }))
}

fn render(v: &Snapshot, reply: Callback<SweepCommand>) -> Element {
    let snapshot = use_context::<Signal<Snapshot>>();
    let mut cursor = use_signal(|| 0usize);
    let mut pending = use_signal(|| false);
    let mut loading = use_signal(|| false);
    let mut error = use_signal(String::new);
    let page = cursor();
    let scan_send = scan::use_scan(v.settings.scan.as_ref(), reply);
    let send = use_callback(move |action: Command| {
        let snapshot = snapshot.read();
        let settings = &snapshot.settings;
        match action {
            Command::Previous => cursor.set(page.saturating_sub(1)),
            Command::Next => cursor.set(page + 1),
            Command::File(file) => {
                let reading = matches!(file, FileCommand::Reading);
                loading.set(reading);
                match file {
                    FileCommand::Failed(reason) => error.set(reason),
                    FileCommand::Loaded(text) if !snapshot.disabled => {
                        match import(settings, &text) {
                            Ok(value) => {
                                cursor.set(0);
                                pending.set(false);
                                error.set(String::new());
                                reply.call(SweepCommand::Change { value });
                            }
                            Err(reason) => error.set(reason),
                        }
                    }
                    _ => {}
                }
            }
            other => {
                if let Command::Mode(mode) = &other {
                    error.set(String::new());
                    pending.set(mode == "list");
                    if mode == "list" {
                        return;
                    }
                }
                reply.call(SweepCommand::Change {
                    value: edit(settings, other),
                });
            }
        }
    });
    let blocked = v.disabled || loading();
    let problem = error();
    let settings = &v.settings;
    let program = settings.program.as_ref();
    let (mode, step, rows) = match program.map(|p| &p.sequence) {
        Some(Sequence::List { rows }) => ("list", None, rows.as_slice()),
        _ if pending() => ("list", None, &[][..]),
        Some(Sequence::Step(step)) => ("step", Some(step), &[][..]),
        None => ("chirp", None, &[][..]),
    };
    let types = &[
        ("chirp", "Continuous ramp"),
        ("step", "Step"),
        ("list", "List"),
    ];
    rsx! {
        section { class: "rf-group", aria_label: "RF sweep",
            div { class: "bench-keys",
                {key("Sweep", blocked, Some(settings.sweep), send, Command::Sweep)}
                {choice("Sweep type", mode, types, blocked, send, Command::Mode)}
                if mode == "list" { {super::file_picker("list", blocked, send, Command::File)} }
            }
            if !problem.is_empty() { span { role: "alert", "{problem}" } }
            if mode == "list" && rows.is_empty() {
                small { "Load a text or CSV file with units, e.g. 1 MHz, −10 dBm, 200 ms. The current sweep stays unchanged until loaded." }
            }
            if let Some(p) = program.filter(|_| step.is_some() || !rows.is_empty()) {
                {axes(p, blocked, step, send)}
            }
            if step.is_some() || (settings.sweep && mode == "chirp") { {fields(v, step, blocked, send)} }
            if !rows.is_empty() { {list(rows, v.point, page.min((rows.len() - 1) / 8) * 8, send)} }
            if settings.sweep { {scan::render(settings.scan.as_ref(),v.scan.as_ref(),blocked,program.is_some(),scan_send)} }
        }
    }
}

fn fields(v: &Snapshot, step: Option<&Step>, blocked: bool, send: Callback<Command>) -> Element {
    let settings = &v.settings;
    let manner = settings.program.as_ref().map(|p| p.manner.as_str());
    let dial = |label: &str,
                unit: &str,
                value,
                min,
                max,
                steps: Option<(f64, f64)>,
                action: fn(f64) -> Command| {
        let (coarse, fine) = steps.unwrap_or((2., 1.01));
        let view = Dial {
            id: format!("{}-{}", v.id, label.replace(' ', "-")),
            label: label.into(),
            unit: unit.into(),
            linked: false,
            disabled: blocked,
            scale: Scale {
                value,
                min,
                max,
                coarse,
                fine,
                logarithmic: steps.is_none(),
            },
        };
        rsx! {
            RotaryDial {
                view,
                send: move |cmd: DialCommand| {
                    if Some(value) != Some(cmd.value) { send.call(action(cmd.value)); }
                },
            }
        }
    };
    rsx! {
        div { class: "bench-fields",
            if manner != Some("level") {
                {dial("Stop frequency", "Hz", settings.stop_hz, 9e3, 1.5e9, None, Command::Frequency)}
            }
            if let Some(s) = step {
                if manner != Some("frequency") {
                    {dial("Stop level (dBm)", "", s.stop_dbm, -110., 20., Some((1., 0.1)), Command::Level)}
                }
                {dial("Points", "", s.points, 2., 65535., Some((10., 1.)), Command::Points)}
                {dial("Dwell time", "s", s.dwell_seconds, settings.dwell(), 100., None, Command::Dwell)}
            } else {
                {dial("Sweep time", "s", settings.sweep_seconds, 1e-6, 500., None, Command::Time)}
            }
        }
    }
}

fn axes(p: &Program, blocked: bool, step: Option<&Step>, send: Callback<Command>) -> Element {
    let manner = &[
        ("frequency", "Frequency"),
        ("level", "Level"),
        ("both", "Freq & level"),
    ];
    let direction = if p.down { "down" } else { "forward" };
    let shape = if p.triangle { "triangle" } else { "ramp" };
    let spacing = if step.is_some_and(|s| s.logarithmic) {
        "log"
    } else {
        "linear"
    };
    rsx! {
        div { class: "bench-keys",
            {choice("Sweep manner", &p.manner, manner, blocked, send, Command::Manner)}
            {choice("Direction", direction, &[("forward","Forward"),("down","Down")], blocked, send, Command::Direction)}
            {choice("Shape", shape, &[("ramp","Ramp"),("triangle","Triangle")], blocked, send, Command::Shape)}
        }
        if step.is_some() {
            div { class: "bench-keys",
                {choice("Spacing", spacing, &[("linear","Linear"),("log","Log frequency")], blocked || p.manner == "level", send, Command::Spacing)}
                small { "Level spacing is linear in dBm." }
            }
        }
    }
}

fn list(rows: &[Point], point: Option<usize>, offset: usize, send: Callback<Command>) -> Element {
    let count = rows.len();
    rsx! {
        table { aria_label: "Sweep list",
            thead { tr { th { "Point" } th { "Frequency" } th { "Level" } th { "Dwell" } } }
            tbody {
                for (i,row) in rows.iter().enumerate().skip(offset).take(8) {
                    tr { aria_current: (Some(i+1) == point).to_string(),
                        td { "{i + 1}" } td { {editable(row.frequency_hz,"Hz")} } td { "{row.level_dbm} dBm" } td { {editable(row.dwell_seconds,"s")} }
                    }
                }
            }
        }
        if count > 8 {
            div { class: "bench-keys",
                {key("Previous", offset == 0, None, send, Command::Previous)}
                small { "{count} points" }
                {key("Next", offset + 8 >= count, None, send, Command::Next)}
            }
        }
    }
}
