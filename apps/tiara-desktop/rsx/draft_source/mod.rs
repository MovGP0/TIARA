mod parser;
pub use parser::summary;

use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt::Write as _;

const LIMIT: usize = 256;

use parser::{Field, Parsed, Shape};

impl Field {
    fn label(&self, unit: &str) -> String {
        let suffix = if self.unit == "level" {
            unit
        } else {
            &self.unit
        };
        let mut label = self.name.clone();
        if self.optional {
            label.push_str(" (optional)");
        }
        if !suffix.is_empty() {
            let _ = write!(label, " [{suffix}]");
        }
        label
    }

    fn problem(&self, value: &str, unit: &str) -> Option<String> {
        let text = value.trim();
        if !self.optional && text.is_empty() {
            return Some(format!("Enter {}.", self.label(unit)));
        }
        if text.contains(char::is_whitespace)
            || text.contains(['(', ')', ',', '{', '}', '\'', '"', '='])
        {
            return Some(format!(
                "{} must be one value without spaces, commas, quotes or parentheses.",
                self.label(unit)
            ));
        }
        None
    }
}

fn join(left: &str, right: &str) -> String {
    [left.trim(), right.trim()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

impl Parsed {
    fn compose(&self, call: &str) -> String {
        match self {
            Self::Unsupported { .. } => call.into(),
            Self::Supported {
                before,
                after,
                shape: Some(_),
                ..
            } if !call.is_empty() => format!("{before}{call}{after}"),
            Self::Supported { before, after, .. } if call.is_empty() => join(before, after),
            Self::Supported { before, .. } => join(before, call),
        }
    }
}

#[derive(Clone, PartialEq, Deserialize, Serialize)]
struct PreviewQuery {
    value: String,
    duration: String,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Samples {
    Points(Vec<[f64; 2]>),
    Invalid(serde::de::IgnoredAny),
}

#[derive(Deserialize)]
struct Preview {
    unit: String,
    points: Samples,
}

#[derive(Deserialize)]
struct PreviewResponse {
    query: PreviewQuery,
    preview: Option<Preview>,
    error: Option<String>,
}

impl PreviewResponse {
    fn samples(&self, unit: &str) -> Result<&[[f64; 2]], String> {
        let invalid = "The preview returned no plottable samples.";
        let Some(preview) = &self.preview else {
            return Err(self.error.clone().unwrap_or_else(|| invalid.into()));
        };
        if preview.unit != unit {
            return Err(format!(
                "The preview is in {}, but this source is in {unit}.",
                preview.unit
            ));
        }
        if let Samples::Points(points) = &preview.points
            && let [first, .., last] = points.as_slice()
            && last[0] > first[0]
        {
            return Ok(points);
        }
        Err(invalid.into())
    }
}

#[derive(Deserialize)]
struct Editor {
    value: String,
    unit: String,
    #[serde(skip, default = "parser::shapes")]
    shapes: Vec<(String, Shape)>,
    response: Option<PreviewResponse>,
}

#[derive(Clone, PartialEq, Serialize)]
struct Update {
    query: Option<PreviewQuery>,
    accepted: Option<String>,
    error: String,
}

#[derive(Serialize)]
enum EditorCommand {
    Focus,
    Update(Update),
}

struct Draft {
    parsed: Parsed,
    shape: String,
    values: BTreeMap<String, Vec<String>>,
    advanced: bool,
    replace: bool,
    duration: String,
}

impl Draft {
    fn new(view: &Editor) -> Self {
        let mut values: BTreeMap<_, _> = view
            .shapes
            .iter()
            .map(|(key, shape)| (key.clone(), shape.starter.clone()))
            .collect();
        let mut advanced = false;
        let parsed = parser::parse(&view.value);
        let shape = match &parsed {
            Parsed::Unsupported { .. } => "pulse".into(),
            Parsed::Supported { shape: None, .. } => "none".into(),
            Parsed::Supported {
                shape: Some(key),
                args,
                ..
            } => {
                values.insert(key.clone(), args.clone());
                advanced = view
                    .fields(key)
                    .iter()
                    .zip(args)
                    .any(|(field, text)| field.advanced && text != "0");
                key.clone()
            }
        };
        Self {
            parsed,
            shape,
            values,
            advanced,
            replace: false,
            duration: "1m".into(),
        }
    }

    fn args(&self) -> &[String] {
        self.values.get(&self.shape).map_or(&[], Vec::as_slice)
    }
}

impl Editor {
    fn fields(&self, key: &str) -> &[Field] {
        self.shapes
            .iter()
            .find(|(name, _)| name == key)
            .map_or(&[], |(_, shape)| shape.fields.as_slice())
    }

    fn composed(&self, draft: &Draft) -> String {
        let Some((_, shape)) = self.shapes.iter().find(|(key, _)| *key == draft.shape) else {
            return draft.parsed.compose("");
        };
        let args = shape
            .fields
            .iter()
            .zip(draft.args())
            .filter_map(|(field, value)| {
                let text = value.trim();
                (!field.optional || !text.is_empty()).then_some(text)
            })
            .collect::<Vec<_>>()
            .join(" ");
        draft.parsed.compose(&format!("{}({args})", shape.keyword))
    }

    fn problem(&self, draft: &Draft, value: &str) -> Option<String> {
        if let Some(error) = self
            .fields(&draft.shape)
            .iter()
            .zip(draft.args())
            .find_map(|(field, text)| field.problem(text, &self.unit))
        {
            return Some(error);
        }
        let length = value.encode_utf16().count();
        if length > LIMIT {
            return Some(format!(
                "The value has {length} characters; the limit is {LIMIT}."
            ));
        }
        let duration = draft.duration.trim();
        if duration.is_empty() {
            return Some("Enter a preview time.".into());
        }
        if duration.contains(char::is_whitespace) {
            return Some("Preview time must be one value such as 2m.".into());
        }
        None
    }
}

crate::instrument_view!(DraftSourceEditor, Editor, EditorCommand, render);

fn render(view: &Editor, send: Callback<EditorCommand>) -> Element {
    let mut draft = use_signal(|| Draft::new(view));
    let state = draft.read();
    let editable = state.replace || matches!(state.parsed, Parsed::Supported { .. });
    let value = if editable {
        view.composed(&state)
    } else {
        view.value.clone()
    };
    let problem = editable.then(|| view.problem(&state, &value)).flatten();
    let query = (editable && problem.is_none()).then(|| PreviewQuery {
        value: value.clone(),
        duration: state.duration.trim().into(),
    });
    let current = view
        .response
        .as_ref()
        .filter(|reply| Some(&reply.query) == query.as_ref())
        .map(|reply| reply.samples(&view.unit));
    let pending = query.is_some() && current.is_none();
    let update = Update {
        query,
        accepted: matches!(current, Some(Ok(_))).then(|| value.clone()),
        error: problem
            .or_else(|| current.as_ref()?.as_ref().err().cloned())
            .unwrap_or_default(),
    };
    use_effect(use_reactive((&update,), move |(update,)| {
        send.call(EditorCommand::Update(update));
    }));
    rsx! {
        label { class: "dialog-field signal-shape", "Waveform"
            select {
                value: "{state.shape}",
                onmounted: move |_| send.call(EditorCommand::Focus),
                onchange: move |event| draft.write().shape = event.value(),
                if matches!(state.parsed, Parsed::Supported { .. }) {
                    option { value: "none", selected: state.shape == "none", "None (DC/AC only)" }
                }
                for (key, shape) in &view.shapes {
                    option {
                        value: "{key}",
                        selected: state.shape == *key,
                        "{shape.label}"
                    }
                }
            }
        }
        {clauses(draft, &view.value)}
        div {
            class: "signal-preview",
            "aria-busy": pending,
            if let Some(Ok(points)) = current {
                {crate::signal_editor::source_plot(points, &view.unit)}
            } else {
                p { role: "status",
                    if !editable { "Choose Replace to preview a new signal" }
                    else if pending { "Updating preview…" }
                    else { "Preview unavailable" }
                }
            }
        }
        {controls(view, draft, editable)}
        label { class: "dialog-field draft-result", "Resulting value"
            output { "aria-live": "polite", "{value}" }
        }
    }
}

fn clauses(mut draft: Signal<Draft>, value: &str) -> Element {
    let state = draft.read();
    match &state.parsed {
        Parsed::Supported { before, after, .. } => {
            let kept = join(before, after);
            rsx! {
                if !kept.is_empty() {
                    p { class: "draft-kept", "Kept with the signal: " code { "{kept}" } }
                }
            }
        }
        Parsed::Unsupported { reason } => rsx! {
            div { class: "draft-unsupported",
                p { "The current value has text this editor cannot keep ({reason}):" }
                code { "{value}" }
                label {
                    input {
                        r#type: "checkbox",
                        checked: state.replace,
                        onchange: move |event| draft.write().replace = event.checked(),
                    }
                    " Replace the entire value with this signal"
                }
            }
        },
    }
}

fn controls(view: &Editor, mut draft: Signal<Draft>, editable: bool) -> Element {
    let state = draft.read();
    let fields = view.fields(&state.shape);
    let incomplete = fields
        .iter()
        .zip(state.args())
        .any(|(field, text)| field.advanced && field.problem(text, &view.unit).is_some());
    let show = state.advanced || incomplete;
    rsx! {
        fieldset {
            class: "draft-signal-fields",
            disabled: !editable,
            div { class: "signal-fields",
                {inputs(view, draft, false)}
            }
            if fields.iter().any(|field| field.advanced) {
                label { class: "pwl-repeat",
                    input {
                        r#type: "checkbox",
                        checked: show,
                        disabled: incomplete,
                        onchange: move |event| draft.write().advanced = event.checked(),
                    }
                    "Advanced parameters"
                }
                if show {
                    div {
                        class: "signal-fields",
                        role: "group",
                        "aria-label": "Advanced parameters",
                        {inputs(view, draft, true)}
                    }
                }
            }
            div { class: "signal-fields",
                label { "Preview time [s]"
                    input {
                        value: "{state.duration}",
                        maxlength: 64,
                        spellcheck: false,
                        oninput: move |event| draft.write().duration = event.value(),
                    }
                }
            }
        }
    }
}

fn inputs(view: &Editor, mut draft: Signal<Draft>, advanced: bool) -> Element {
    let state = draft.read();
    let fields = view
        .fields(&state.shape)
        .iter()
        .zip(state.args())
        .enumerate()
        .filter(|(_, (field, _))| field.advanced == advanced);
    rsx! {
        for (index, (field, text)) in fields {
            label { key: "{field.name}", "{field.label(&view.unit)}"
                input {
                    value: "{text}",
                    maxlength: "{LIMIT}",
                    spellcheck: false,
                    oninput: move |event| {
                        let mut state = draft.write();
                        let Draft { values, shape, .. } = &mut *state;
                        if let Some(value) = values.get_mut(shape).and_then(|args| args.get_mut(index)) {
                            *value = event.value();
                        }
                    },
                }
            }
        }
    }
}
