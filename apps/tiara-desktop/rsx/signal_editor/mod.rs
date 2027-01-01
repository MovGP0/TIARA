use crate::signal_tools::Program;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt::Write as _;

const PWL: &str = "piecewiseLinear";

const SHAPES: [(&str, &str); 11] = [
    ("pulse", "Pulse"),
    ("unitStep", "Unit step"),
    ("trapezoidal", "General trapezoidal"),
    ("sine", "Sine"),
    ("square", "Square"),
    ("triangle", "Triangle"),
    ("cosine", "Cosine"),
    ("program", "Interpreter program"),
    (PWL, "Piecewise linear"),
    ("wav", "WAV file"),
    ("noise", "Noise"),
];

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct Draft {
    pub kind: String,
    pub values: Vec<String>,
}

impl Draft {
    pub fn label(&self) -> &str {
        SHAPES
            .iter()
            .find(|(kind, _)| *kind == self.kind)
            .map_or(self.kind.as_str(), |(_, label)| *label)
    }
}

#[derive(Deserialize)]
struct Preview {
    unit: String,
    points: Vec<[f64; 2]>,
}

#[derive(Deserialize, Serialize, Clone)]
enum EditorEvent {
    Open,
    CloseProgram(Program),
    UseProgram(Program),
    Replace(Draft),
    Loaded(String, String),
    Saved(String, bool),
    Generated(Program, String),
    New,
    Cancel,
    Save(bool),
}

#[derive(Deserialize)]
struct Editor {
    initial: Draft,
    unit: String,
    preview: Option<Preview>,
    pending: bool,
    font: String,
    event: Option<(u32, EditorEvent)>,
}

#[derive(Serialize)]
enum EditorCommand {
    Draft(Draft),
    Confirm(bool),
    Program {
        existing: bool,
        seed: Program,
    },
    Open,
    Save {
        rename: bool,
        reset: bool,
        repeat: bool,
    },
    Font,
    Options,
    Focus,
}

type SendCommand = Callback<EditorCommand>;

struct Drafts {
    active: Draft,
    previous: BTreeMap<String, Vec<String>>,
    filename: String,
    saved: Vec<String>,
    confirm: bool,
    revision: u32,
    program: Program,
}

fn defaults(kind: &str) -> Vec<String> {
    let values: &[&str] = match kind {
        "program" => return Program::default().into_values(),
        "pulse" => &["1", "1m"],
        "unitStep" => &["1", "0"],
        "trapezoidal" => &["1", "-1", "1m", "2m", "1m", "1m", "2m", "1m", "0"],
        "triangle" => &["1", "50"],
        PWL => &["0 0\n1m 1\n2m 0\n", "0"],
        "wav" => &["", "1", "0", "0", "0", "0"],
        "noise" => &["0", "1", "1u", "10MEG"],
        _ => &["1", "50", "0"],
    };
    values.iter().map(ToString::to_string).collect()
}

impl Drafts {
    fn new(view: &Editor) -> Self {
        Self {
            active: view.initial.clone(),
            previous: BTreeMap::new(),
            program: Program::default(),
            filename: String::new(),
            saved: if view.initial.kind == PWL {
                view.initial.values.clone()
            } else {
                defaults(PWL)
            },
            confirm: false,
            revision: 0,
        }
    }

    fn set_confirm(&mut self, value: bool, send: SendCommand) {
        if self.confirm != value {
            self.confirm = value;
            send.call(EditorCommand::Confirm(value));
        }
    }

    fn replace(&mut self, draft: Draft, send: SendCommand) {
        let old = std::mem::replace(&mut self.active, draft);
        if old.kind != self.active.kind {
            self.previous.insert(old.kind, old.values);
        }
        self.set_confirm(false, send);
        send.call(EditorCommand::Draft(self.active.clone()));
    }

    fn pwl(&mut self, name: String, text: String, generated: bool, send: SendCommand) {
        self.filename = name;
        self.saved = vec![
            if generated {
                String::new()
            } else {
                text.clone()
            },
            "0".into(),
        ];
        self.replace(
            Draft {
                kind: PWL.into(),
                values: vec![text, "0".into()],
            },
            send,
        );
    }

    fn can_save(&self) -> bool {
        self.filename.is_empty() || self.active.values != self.saved
    }

    fn repeat(&self) -> bool {
        self.active.values[1].parse::<f64>().is_ok_and(|v| v > 0.)
    }

    fn apply(&mut self, event: EditorEvent, send: SendCommand) {
        match event {
            EditorEvent::Replace(draft) => self.replace(draft, send),
            EditorEvent::Open => send.call(EditorCommand::Open),
            EditorEvent::CloseProgram(program) => self.program = program,
            EditorEvent::UseProgram(program) => {
                self.program = program.clone();
                self.replace(
                    Draft {
                        kind: "program".into(),
                        values: program.into_values(),
                    },
                    send,
                );
            }
            EditorEvent::Generated(program, text) => {
                self.program = program;
                self.pwl(String::new(), text, true, send);
            }
            EditorEvent::Loaded(name, text) => self.pwl(name, text, false, send),
            EditorEvent::Saved(name, false) => {
                self.filename = name;
                self.saved.clone_from(&self.active.values);
            }
            EditorEvent::Cancel => self.set_confirm(false, send),
            EditorEvent::New if self.active.values != self.saved => self.set_confirm(true, send),
            EditorEvent::New | EditorEvent::Saved(_, true) => {
                self.pwl(String::new(), String::new(), false, send);
            }
            EditorEvent::Save(rename) if rename || self.can_save() => {
                send.call(EditorCommand::Save {
                    rename: rename || self.filename.is_empty(),
                    reset: self.confirm,
                    repeat: self.repeat(),
                });
            }
            EditorEvent::Save(_) => {}
        }
    }
}

#[wasm_bindgen::prelude::wasm_bindgen]
pub fn signal_shortcut(
    event: &web_sys::KeyboardEvent,
    kind: &str,
    blocked: bool,
) -> Result<Option<String>, wasm_bindgen::JsError> {
    if kind != PWL || blocked || !(event.ctrl_key() || event.meta_key()) {
        return Ok(None);
    }
    let action = match event.key().to_ascii_lowercase().as_str() {
        "n" => EditorEvent::New,
        "o" => EditorEvent::Open,
        "s" => EditorEvent::Save(event.shift_key()),
        _ => return Ok(None),
    };
    Ok(Some(serde_json::to_string(&action)?))
}

crate::instrument_view!(SignalEditor, Editor, EditorCommand, render);

fn render(view: &Editor, send: SendCommand) -> Element {
    let mut drafts = use_signal(|| Drafts::new(view));
    let applied = drafts.peek().revision;
    if let Some((revision, event)) = &view.event
        && applied != *revision
    {
        let mut state = drafts.write();
        state.revision = *revision;
        state.apply(event.clone(), send);
    }
    let edit = use_callback(move |(index, text): (usize, String)| {
        let mut state = drafts.write();
        if state.active.values.len() <= index {
            state.active.values.resize(index + 1, String::new());
        }
        state.active.values[index] = text;
        send.call(EditorCommand::Draft(state.active.clone()));
    });
    let state = drafts.read();
    let kind = state.active.kind.as_str();
    let existing = if kind == PWL {
        Some(&state.active.values)
    } else {
        state.previous.get(PWL)
    }
    .is_some_and(|v| !v[0].trim().is_empty());
    let values = &state.active.values;
    rsx! {
        div { class: "signal-shape",
            label { class: "dialog-field", "Waveform"
                select {
                    value: "{kind}",
                    onmounted: move |_| send.call(EditorCommand::Focus),
                    onchange: move |event| {
                        let kind = event.value();
                        let mut state = drafts.write();
                        let values = state.previous.remove(&kind).unwrap_or_else(|| defaults(&kind));
                        state.replace(Draft {kind, values}, send);
                    },
                    for (id, label) in SHAPES {
                        option { value: "{id}", selected: id == kind, "{label}" }
                    }
                }
            }
            button {
                r#type: "button",
                disabled: state.confirm,
                onclick: move |_| {
                    let state = drafts.peek();
                    let initial_program = if state.active.kind == "program" {
                        Program::from_values(&state.active.values)
                    } else {
                        state.program.clone()
                    };
                    send.call(EditorCommand::Program {existing, seed: initial_program});
                },
                "User defined…"
            }
        }
        div { class: "signal-preview", "aria-busy": view.pending,
            if let Some(preview) = &view.preview {
                {plot(preview)}
            } else {
                p { role: "status", if view.pending { "Updating preview…" } else { "Preview unavailable" } }
            }
        }
        match kind {
            "program" => program(values, edit),
            "noise" => noise(values, &view.unit, edit),
            "wav" => rsx! { div { "data-rsx-slot": "wav" } },
            PWL => pwl(drafts, &view.font, edit, send),
            _ => fields(&state.active, &view.unit, edit),
        }
    }
}

type Edit = Callback<(usize, String)>;

fn fields(draft: &Draft, unit: &str, edit: Edit) -> Element {
    let amplitude = ("Amplitude", unit);
    let frequency = ("Frequency", "Hz");
    let fields: &[(&str, &str)] = match draft.kind.as_str() {
        "pulse" => &[amplitude, ("Width", "s")],
        "unitStep" => &[amplitude, ("Time shift", "s")],
        "trapezoidal" => &[
            ("Amplitude 1", unit),
            ("Amplitude 2", unit),
            ("Interval 1", "s"),
            ("Interval 2", "s"),
            ("Interval 3", "s"),
            ("Interval 4", "s"),
            ("Interval 5", "s"),
            ("Interval 6", "s"),
            ("Time shift", "s"),
        ],
        "square" => &[amplitude, frequency, ("Rise/fall time", "s")],
        "triangle" => &[amplitude, frequency],
        _ => &[amplitude, frequency, ("Phase", "°")],
    };
    rsx! {
        div { class: "signal-fields",
            for (index, (name, suffix)) in fields.iter().enumerate() {
                label { key: "{name}", "{name} [{suffix}]"
                    input {
                        value: draft.values.get(index).cloned().unwrap_or_default(),
                        oninput: move |event| edit.call((index, event.value())),
                    }
                }
            }
        }
    }
}

fn program(values: &[String], edit: Edit) -> Element {
    rsx! {
        div { class: "pwl-fields",
            label { "Signal(t) source"
                textarea {
                    rows: 5,
                    wrap: "off",
                    spellcheck: false,
                    value: "{values[0]}",
                    oninput: move |event| edit.call((0, event.value())),
                }
            }
            div { class: "signal-fields",
                label { "Preview duration [s]"
                    input {
                        r#type: "number",
                        step: "any",
                        min: 0,
                        value: "{values[1]}",
                        oninput: move |event| edit.call((1, event.value())),
                    }
                }
                label { "Subdivisions"
                    input {
                        r#type: "number",
                        min: 1,
                        value: "{values[2]}",
                        oninput: move |event| edit.call((2, event.value())),
                    }
                }
            }
        }
    }
}

fn noise(values: &[String], unit: &str, edit: Edit) -> Element {
    let mode = &values[0];
    rsx! {
        div { class: "noise-fields",
            div { class: "signal-fields",
                label { "Mode"
                    select {
                        value: "{mode}",
                        onchange: move |event| edit.call((0, event.value())),
                        if mode != "0" {
                            option { value: "{mode}", disabled: true, selected: true, "Unknown mode ({mode})" }
                        }
                        option { value: "0", "White noise" }
                    }
                }
                label { "RMS [{unit}]"
                    input {
                        value: "{values[2]}",
                        oninput: move |event| edit.call((2, event.value())),
                    }
                }
                label { "Bandwidth [Hz]"
                    input {
                        value: "{values[3]}",
                        oninput: move |event| edit.call((3, event.value())),
                    }
                }
            }
            label { class: "pwl-repeat",
                input {
                    r#type: "checkbox",
                    checked: values[1] == "1",
                    onchange: move |event| edit.call((1, u8::from(event.checked()).to_string())),
                }
                "Smoothing filter"
            }
        }
    }
}

fn pwl(mut drafts: Signal<Drafts>, font: &str, edit: Edit, send: SendCommand) -> Element {
    let state = drafts.read();
    let confirm = state.confirm;
    let text = &state.active.values[0];
    rsx! {
        div { class: "pwl-fields",
            div { class: "pwl-file-actions", role: "group", "aria-label": "PWL file",
                button {
                    r#type: "button",
                    disabled: confirm,
                    onclick: move |_| drafts.write().apply(EditorEvent::New, send),
                    "New"
                }
                button {
                    r#type: "button",
                    disabled: confirm,
                    onclick: move |_| send.call(EditorCommand::Open),
                    "Open…"
                }
                button {
                    r#type: "button",
                    disabled: confirm || !state.can_save(),
                    onclick: move |_| drafts.write().apply(EditorEvent::Save(false), send),
                    "Save"
                }
                button {
                    r#type: "button",
                    disabled: confirm,
                    onclick: move |_| drafts.write().apply(EditorEvent::Save(true), send),
                    "Save As…"
                }
                button {
                    r#type: "button",
                    disabled: confirm,
                    onclick: move |_| send.call(EditorCommand::Font),
                    "Set Font…"
                }
                button {
                    r#type: "button",
                    disabled: confirm,
                    onclick: move |_| send.call(EditorCommand::Options),
                    "Options…"
                }
                span { "{state.filename}" }
            }
            if confirm {
                div { class: "pwl-file-actions", role: "group", "aria-label": "Unsaved PWL text",
                    span { "Save the current PWL text?" }
                    button {
                        r#type: "button",
                        onclick: move |_| drafts.write().apply(EditorEvent::Save(false), send),
                        "Save and start new"
                    }
                    button {
                        r#type: "button",
                        onclick: move |_| drafts.write().pwl(String::new(), String::new(), false, send),
                        "Discard text"
                    }
                    button {
                        r#type: "button",
                        onclick: move |_| drafts.write().set_confirm(false, send),
                        "Keep editing"
                    }
                }
            }
            label { "PWL text"
                textarea {
                    value: "{text}",
                    rows: 8,
                    wrap: "off",
                    spellcheck: false,
                    disabled: confirm,
                    style: "{font}",
                    oninput: move |event| edit.call((0, event.value())),
                }
            }
            label { class: "pwl-repeat",
                input {
                    r#type: "checkbox",
                    checked: state.repeat(),
                    disabled: confirm,
                    onchange: move |event| edit.call((1, u8::from(event.checked()).to_string())),
                }
                "Repeat entire table"
            }
        }
    }
}

crate::instrument_view!(SignalPreview, Preview, (), preview);

fn preview(view: &Preview, _: Callback<()>) -> Element {
    plot(view)
}

fn number(value: f64) -> String {
    format!("{value:.3e}")
        .parse::<f64>()
        .unwrap_or(value)
        .to_string()
}

fn plot(view: &Preview) -> Element {
    render_plot(&view.points, &view.unit, "Waveform", "Excitation")
}

pub fn source_plot(points: &[[f64; 2]], unit: &str) -> Element {
    render_plot(points, unit, "Signal", &format!("Source {unit}"))
}

fn render_plot(points: &[[f64; 2]], unit: &str, label: &str, title: &str) -> Element {
    let (Some(&[start, _]), Some(&[end, _])) = (points.first(), points.last()) else {
        return rsx! {};
    };
    let (min, max) = points.iter().fold(
        (f64::INFINITY, f64::NEG_INFINITY),
        |(lo, hi), &[_, level]| (lo.min(level), hi.max(level)),
    );
    let scale = min.abs().max(max.abs());
    let scale = if scale == 0. { 1. } else { scale };
    let delta = max / scale - min / scale;
    let y = |level: f64| {
        let fraction = if delta == 0. {
            0.5
        } else {
            (-0.9_f64).mul_add((level / scale - min / scale) / delta, 0.95)
        };
        fraction.mul_add(140., 18.)
    };
    let mut path = String::new();
    for &[time, level] in points {
        let x = if end > start {
            ((time - start) / (end - start)).mul_add(446., 78.)
        } else {
            78.
        };
        if !path.is_empty() {
            path.push(' ');
        }
        let _ = write!(path, "{x},{}", y(level));
    }
    rsx! {
        svg {
            role: "img",
            "aria-label": "{label} preview in {unit}",
            view_box: "0 0 546 196",
            title { "{title} from {number(start)} to {number(end)} seconds" }
            rect {
                x: 78,
                y: 18,
                width: 446,
                height: 140,
                class: "signal-grid",
            }
            if min < 0. && max > 0. {
                path { d: "M78 {y(0.)}h446", class: "signal-grid" }
            }
            polyline { class: "signal-curve", points: "{path}" }
            text {
                x: 70,
                y: y(max),
                text_anchor: "end",
                dominant_baseline: "middle",
                "{number(max)} {unit}"
            }
            if min < max {
                text {
                    x: 70,
                    y: y(min),
                    text_anchor: "end",
                    dominant_baseline: "middle",
                    "{number(min)} {unit}"
                }
            }
            text { x: 78, y: 178, "{number(start)} s" }
            text { x: 524, y: 178, text_anchor: "end", "{number(end)} s" }
        }
    }
}
