use dioxus::html::FormValue;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

crate::instrument_view!(HarmonicAnalysis, Snapshot, Command, render);

#[derive(Deserialize)]
struct Snapshot {
    data: Report,
    id: String,
    busy: bool,
    error: String,
    reading: Option<String>,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
enum Kind {
    #[serde(rename = "acVectorDiagram")]
    VectorDiagram,
    #[serde(rename = "acTimeFunction")]
    TimeFunction,
    #[serde(rename = "acMultisine")]
    Multisine,
}

impl Kind {
    const fn title(self) -> &'static str {
        match self {
            Self::VectorDiagram => "Phasor Diagram",
            Self::TimeFunction => "AC Time Function",
            Self::Multisine => "AC Multisine Analysis",
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    kind: Kind,
    sources: Vec<String>,
    nodes: Vec<String>,
    source: Option<String>,
    output: Option<String>,
    frequency: Option<String>,
    cycles: Option<u32>,
    start_frequency: Option<String>,
    end_frequency: Option<String>,
    points: Option<String>,
    sweep_type: Option<String>,
    amplitude: Option<String>,
    settling: Option<String>,
    starting_point: Option<String>,
    impulse_width: Option<String>,
    result: Option<Output>,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum Output {
    Phasors {
        frequency: f64,
        vectors: Value,
    },
    Waveforms {
        frequency: f64,
        columns: Vec<String>,
        rows: Vec<Vec<f64>>,
    },
    Response {
        rows: Vec<[f64; 3]>,
    },
}

#[derive(Clone, Copy, PartialEq, Serialize)]
enum Mode {
    Curves,
    Table,
}

#[derive(Serialize)]
#[serde(tag = "type")]
#[allow(
    clippy::enum_variant_names,
    reason = "The adapter uses explicit command tags"
)]
enum Command {
    RunCommand { settings: Value },
    ResultsCommand { run: Value },
    ModeCommand { mode: Mode },
    SettingsCommand,
    CloseCommand,
}

fn request(kind: Kind, form: &FormData) -> Value {
    let values = form.values();
    let field = |key: &str| {
        values
            .iter()
            .find_map(|(name, value)| {
                if name == key
                    && let FormValue::Text(text) = value
                {
                    Some(text.trim())
                } else {
                    None
                }
            })
            .unwrap_or_default()
    };
    let cycles = field("cycles").parse::<f64>().unwrap_or_default();
    match kind {
        Kind::VectorDiagram => json!({"kind": kind, "frequency": field("frequency")}),
        Kind::TimeFunction => {
            json!({"kind": kind, "frequency": field("frequency"), "cycles": cycles})
        }
        Kind::Multisine => {
            let width = field("impulseWidth");
            json!({
                "kind": kind,
                "source": field("source"),
                "output": field("output"),
                "startFrequency": field("startFrequency"),
                "endFrequency": field("endFrequency"),
                "points": field("points"),
                "amplitude": field("amplitude"),
                "cycles": cycles,
                "sweepType": field("sweepType"),
                "settling": field("settling"),
                "startingPoint": field("startingPoint"),
                "impulseWidth": (!width.is_empty()).then_some(width),
            })
        }
    }
}

fn choice(label: &str, name: &str, current: Option<&String>, choices: &[String]) -> Element {
    rsx! {
        label {
            "{label}"
            select {
                name,
                required: true,
                for item in choices {
                    option {
                        selected: current == Some(item),
                        "{item}"
                    }
                }
            }
        }
    }
}

fn text_input(label: &str, name: &str, value: Option<&str>) -> Element {
    rsx! {
        label {
            "{label}"
            input {
                name,
                value: value.unwrap_or_default(),
                required: true,
            }
        }
    }
}

fn cycles(label: &str, count: Option<u32>, maximum: &str) -> Element {
    let value = count.map_or_else(String::new, |n| n.to_string());
    rsx! {
        label {
            "{label}"
            input {
                name: "cycles",
                r#type: "number",
                min: "1",
                max: maximum,
                value,
                required: true,
            }
        }
    }
}

fn tones(data: &Report) -> Element {
    let log = data.sweep_type.as_deref() == Some("logarithmic");
    let start = data
        .starting_point
        .as_deref()
        .unwrap_or("calculateOperatingPoint");
    rsx! {
        {choice("Voltage source", "source", data.source.as_ref().or_else(|| data.sources.first()), &data.sources)}
        {choice("Output node", "output", data.output.as_ref().or_else(|| data.nodes.last()), &data.nodes)}
        {text_input("Start frequency [Hz]", "startFrequency", data.start_frequency.as_deref())}
        {text_input("End frequency [Hz]", "endFrequency", data.end_frequency.as_deref())}
        label {
            "Tones"
            input {
                r#type: "number",
                min: "2",
                max: "64",
                name: "points",
                value: data.points.as_deref().unwrap_or_default(),
                required: true,
            }
        }
        label {
            "Spacing"
            select {
                name: "sweepType",
                option {
                    value: "linear",
                    selected: !log,
                    "Linear"
                }
                option {
                    value: "logarithmic",
                    selected: log,
                    "Logarithmic"
                }
            }
        }
        {text_input("Peak amplitude [V]", "amplitude", data.amplitude.as_deref())}
        {cycles("Cycles at start frequency", data.cycles, "128")}
        {text_input("Settling time [s]", "settling", data.settling.as_deref())}
        label {
            "Starting point"
            select {
                name: "startingPoint",
                for (value, label) in [
                    ("calculateOperatingPoint", "Operating point"),
                    ("zeroInitialValues", "Zero initial values"),
                    ("useInitialConditions", "Initial conditions"),
                ] {
                    option {
                        value,
                        selected: start == value,
                        "{label}"
                    }
                }
            }
        }
        label {
            "Impulse width [s]"
            input {
                name: "impulseWidth",
                placeholder: "Optional",
                value: data.impulse_width.as_deref().unwrap_or_default(),
            }
        }
        p { "Leave the width blank for a sum of tones. Each tone must complete a whole number of cycles in the measurement window." }
    }
}

fn setup(snapshot: &Snapshot, send: Callback<Command>) -> Element {
    let data = &snapshot.data;
    let kind = data.kind;
    let busy = snapshot.busy;
    rsx! {
        form {
            onmounted: move |_| send.call(Command::SettingsCommand),
            onsubmit: move |event| {
                event.prevent_default();
                if !busy {
                    send.call(Command::RunCommand { settings: request(kind, &event) });
                }
            },
            fieldset {
                class: "netlist-harmonic-fields",
                disabled: busy,
                if matches!(kind, Kind::Multisine) {
                    {tones(data)}
                } else {
                    {text_input("Frequency [Hz]", "frequency", data.frequency.as_deref().or(Some("1k")))}
                    if matches!(kind, Kind::TimeFunction) {
                        {cycles("Cycles", data.cycles.or(Some(2)), "100")}
                    }
                    p { "Node voltages use the peak AC values in the netlist, a cosine reference and node 0 as ground." }
                }
                if !snapshot.error.is_empty() {
                    p {
                        class: "dialog-error",
                        role: "alert",
                        "{snapshot.error}"
                    }
                }
            }
            footer {
                span { class: "toolbar-spacer" }
                button {
                    r#type: "button",
                    disabled: busy,
                    onclick: move |_| send.call(Command::CloseCommand),
                    "Cancel"
                }
                button {
                    r#type: "submit",
                    class: "primary",
                    disabled: busy,
                    if busy { "Running…" } else { "Run" }
                }
            }
        }
    }
}

impl Report {
    fn label(&self) -> String {
        format!(
            "V({}) / {}",
            self.output.as_deref().unwrap_or_default(),
            self.source.as_deref().unwrap_or_default()
        )
    }
}

impl Output {
    fn summary(&self, snapshot: &Snapshot) -> String {
        let reading = snapshot.reading.as_deref().unwrap_or_default();
        match self {
            Self::Phasors { .. } => format!("{reading} · Peak voltage · Cosine reference"),
            Self::Waveforms { rows, .. } => {
                format!("{reading} · {} steady-state samples", rows.len())
            }
            Self::Response { rows } => format!("{} · {} tones", snapshot.data.label(), rows.len()),
        }
    }

    fn analysis(&self, snapshot: &Snapshot) -> Value {
        let data = &snapshot.data;
        let mut run = match self {
            Self::Phasors { frequency, vectors } => json!({
                "domain": "point",
                "table": { "columns": [], "rows": [] },
                "phasorDiagram": { "frequency": frequency, "basis": "cosine", "vectors": vectors },
            }),
            Self::Waveforms {
                frequency,
                columns,
                rows,
            } => json!({
                "domain": "time",
                "table": { "type": "waveforms", "frequency": frequency, "columns": columns, "rows": rows },
            }),
            Self::Response { rows } => {
                let label = data.label();
                let columns = ["Frequency [Hz]", "Gain [V/V]", "Phase [°]"];
                let plots = [1, 2].map(|index| {
                    let points: Vec<_> = rows.iter().map(|row| [row[0], row[index]]).collect();
                    json!({
                        "title": columns[index],
                        "xLabel": columns[0],
                        "yLabel": columns[index],
                        "frequencyTicks": true,
                        "logarithmic": data.sweep_type.as_deref() == Some("logarithmic"),
                        "curves": [{ "name": label, "points": points }],
                    })
                });
                json!({
                    "domain": "frequency",
                    "table": { "columns": columns, "rows": rows },
                    "plots": plots,
                })
            }
        };
        run["engine"] = json!("TIARA");
        run["title"] = json!(data.kind.title());
        run["summary"] = json!(self.summary(snapshot));
        run
    }
}

fn results(
    snapshot: &Snapshot,
    output: &Output,
    send: Callback<Command>,
    mut editing: Signal<bool>,
    mut mode: Signal<Mode>,
    model: Signal<Snapshot>,
) -> Element {
    let summary = output.summary(snapshot);
    let curves = if matches!(output, Output::Phasors { .. }) {
        "Diagram"
    } else {
        "Curves"
    };
    rsx! {
        div {
            class: "transfer-controls",
            onmounted: move |_| {
                let current = model.read();
                if let Some(result) = &current.data.result {
                    send.call(Command::ResultsCommand { run: result.analysis(&current) });
                }
            },
            span { "{summary}" }
            span { class: "toolbar-spacer" }
            for (item, label) in [(Mode::Curves, curves), (Mode::Table, "Table")] {
                button {
                    r#type: "button",
                    aria_pressed: (mode() == item).to_string(),
                    onclick: move |_| {
                        mode.set(item);
                        send.call(Command::ModeCommand { mode: item });
                    },
                    "{label}"
                }
            }
        }
        div { "data-rsx-slot": "results" }
        footer {
            span { "Voltages relative to node 0" }
            span { class: "toolbar-spacer" }
            button {
                r#type: "button",
                onclick: move |_| editing.set(true),
                "Settings"
            }
            button {
                r#type: "button",
                class: "primary",
                onclick: move |_| send.call(Command::CloseCommand),
                "Close"
            }
        }
    }
}

fn render(snapshot: &Snapshot, send: Callback<Command>) -> Element {
    let model = use_context::<Signal<Snapshot>>();
    let editing = use_signal(|| false);
    let mode = use_signal(|| Mode::Curves);
    let output = snapshot.data.result.as_ref().filter(|_| !editing());
    let title = snapshot.data.kind.title();
    let close_label = if output.is_some() {
        "Close analysis"
    } else {
        "Close settings"
    };
    rsx! {
        header {
            h2 {
                id: "{snapshot.id}",
                "{title}"
            }
            button {
                r#type: "button",
                aria_label: close_label,
                disabled: output.is_none() && snapshot.busy,
                onclick: move |_| send.call(Command::CloseCommand),
                "×"
            }
        }
        if let Some(result) = output {
            {results(snapshot, result, send, editing, mode, model)}
        } else {
            {setup(snapshot, send)}
        }
    }
}
