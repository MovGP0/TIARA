use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;
use wasm_bindgen::JsCast;

#[derive(Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Mode {
    Light,
    Dark,
}

#[derive(Clone, Deserialize, Serialize)]
struct Scheme {
    id: String,
    name: String,
    mode: Mode,
    colors: Vec<String>,
    mappings: Vec<String>,
}

#[derive(Deserialize)]
struct Initial {
    definitions: Vec<Scheme>,
    active: Option<String>,
}

#[derive(Deserialize)]
struct Snapshot {
    initial: Initial,
    defaults: Vec<Scheme>,
    roles: Vec<[String; 4]>,
    sources: Vec<String>,
    request: Option<Request>,
}

#[derive(Deserialize)]
struct Request {
    sequence: usize,
    query: SchemeQuery,
}

#[derive(Deserialize)]
enum SchemeQuery {
    Save,
    Finish {
        action: Action,
        name: String,
        id: String,
    },
}

#[derive(Clone, Copy, PartialEq, Deserialize, Serialize)]
enum Action {
    Add,
    Copy,
    Rename,
    Delete,
}

impl Action {
    const fn title(self) -> &'static str {
        match self {
            Self::Add => "Add",
            Self::Copy => "Copy",
            Self::Rename => "Rename",
            Self::Delete => "Delete",
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Prompt {
    action: Action,
    suggested: String,
    reserved: Vec<String>,
}

#[derive(Serialize)]
enum SchemeCommand {
    Preview(Option<Scheme>),
    Prompt(Prompt),
    Save {
        definitions: Vec<Scheme>,
        active: String,
    },
}

struct Draft {
    definitions: Vec<Scheme>,
    index: usize,
    preview: bool,
}

impl Draft {
    fn new(snapshot: &Snapshot) -> Self {
        let definitions = if snapshot.initial.definitions.is_empty() {
            &snapshot.defaults
        } else {
            &snapshot.initial.definitions
        };
        let index = definitions
            .iter()
            .position(|item| Some(&item.id) == snapshot.initial.active.as_ref())
            .unwrap_or_default();
        Self {
            definitions: definitions.clone(),
            index,
            preview: true,
        }
    }

    fn scheme(&self) -> &Scheme {
        &self.definitions[self.index]
    }

    fn scheme_mut(&mut self) -> &mut Scheme {
        &mut self.definitions[self.index]
    }

    fn prompt(&self, action: Action) -> Prompt {
        let scheme = self.scheme();
        let suggested = match action {
            Action::Add => "New Scheme".into(),
            Action::Copy => format!("{} (copy)", scheme.name),
            Action::Rename | Action::Delete => scheme.name.clone(),
        };
        let reserved = self
            .definitions
            .iter()
            .filter(|item| action != Action::Rename || item.id != scheme.id)
            .map(|item| item.name.to_lowercase())
            .collect();
        Prompt {
            action,
            suggested,
            reserved,
        }
    }

    fn finish(&mut self, action: Action, name: &str, id: &str, default: &Scheme) {
        match action {
            Action::Delete => {
                self.definitions.remove(self.index);
                self.index = 0;
            }
            Action::Rename => self.scheme_mut().name = name.into(),
            Action::Add | Action::Copy => {
                let template = if action == Action::Copy {
                    self.scheme()
                } else {
                    default
                };
                let next = Scheme {
                    id: id.into(),
                    name: name.into(),
                    mode: Mode::Light,
                    colors: template.colors.clone(),
                    mappings: template.mappings.clone(),
                };
                self.index = self.definitions.len();
                self.definitions.push(next);
            }
        }
    }

    fn paint(&mut self, mapping: bool, index: usize, color: String) {
        let scheme = self.scheme_mut();
        if mapping {
            scheme.mappings[index] = color;
        } else {
            scheme.colors[index] = color;
        }
    }
}

crate::instrument_view!(ColorSchemeDialog, Snapshot, SchemeCommand, render);

fn render(view: &Snapshot, send: Callback<SchemeCommand>) -> Element {
    let mut draft = use_signal(|| Draft::new(view));
    let mut mapping = use_signal(|| false);
    let mut handled = use_signal(|| 0);
    let snapshot = use_context::<Signal<Snapshot>>();
    use_effect(move || {
        let current = snapshot.read();
        if let Some(request) = &current.request
            && request.sequence != *handled.peek()
        {
            handled.set(request.sequence);
            match &request.query {
                SchemeQuery::Save => {
                    let state = draft.peek();
                    send.call(SchemeCommand::Save {
                        definitions: state.definitions.clone(),
                        active: state.scheme().id.clone(),
                    });
                }
                SchemeQuery::Finish { action, name, id } => {
                    draft
                        .write()
                        .finish(*action, name, id, &current.defaults[0]);
                }
            }
        }
    });
    use_effect(move || {
        let state = draft.read();
        send.call(SchemeCommand::Preview(
            state.preview.then(|| state.scheme().clone()),
        ));
    });
    let state = draft.read();
    let scheme = state.scheme();
    let system = view.defaults.iter().any(|item| item.id == scheme.id);
    let mapped = mapping();
    rsx! {
        div {
            class: "scheme-tools",
            {selector(&state, system, draft, send)}
            {mode_picker(scheme.mode, system, draft)}
            {sample(scheme, &view.roles)}
            label {
                input {
                    r#type: "checkbox",
                    checked: state.preview,
                    onchange: move |event| draft.write().preview = event.checked()
                }
                "Preview on sheet"
            }
            small { "OK saves these definitions. In Editor Options, choose Apply or OK to switch the sheet to this scheme." }
        }
        div {
            class: "scheme-colors",
            div {
                class: "scheme-switch",
                button {
                    r#type: "button",
                    "aria-pressed": !mapped,
                    onclick: move |_| mapping.set(false),
                    "Sheet colors"
                }
                button {
                    r#type: "button",
                    "aria-pressed": mapped,
                    onclick: move |_| mapping.set(true),
                    "Symbol mappings"
                }
            }
            if mapped {
                small { "Replace matching native symbol colors on screen. Select the arrow to restore the original." }
            }
            div {
                key: "{mapped}",
                class: "scheme-swatches",
                if mapped {
                    for (index, label) in view.sources.iter().enumerate() {
                        {swatch(label, &scheme.mappings[index], index, true, draft)}
                    }
                } else {
                    for (index, role) in view.roles.iter().enumerate() {
                        {swatch(&role[0], &scheme.colors[index], index, false, draft)}
                    }
                }
            }
        }
    }
}

fn selector(
    state: &Draft,
    system: bool,
    mut draft: Signal<Draft>,
    send: Callback<SchemeCommand>,
) -> Element {
    rsx! {
        label {
            "Scheme"
            select {
                value: "{state.scheme().id}",
                onmounted: move |event| async move { let _ = event.set_focus(true).await; },
                onchange: move |event| {
                    let id = event.value();
                    let mut current = draft.write();
                    if let Some(index) = current.definitions.iter().position(|item| item.id == id) {
                        current.index = index;
                    }
                },
                for (index, item) in state.definitions.iter().enumerate() {
                    option {
                        key: "{item.id}",
                        value: "{item.id}",
                        selected: index == state.index,
                        "{item.name}"
                    }
                }
            }
        }
        div {
            for action in [Action::Add, Action::Copy, Action::Rename, Action::Delete] {
                button {
                    r#type: "button",
                    disabled: system && action == Action::Delete,
                    onclick: move |_| send.call(SchemeCommand::Prompt(draft.peek().prompt(action))),
                    "{action.title()}"
                }
            }
        }
    }
}

fn mode_picker(selected: Mode, system: bool, mut draft: Signal<Draft>) -> Element {
    rsx! {
        div {
            role: "group",
            "aria-label": "Mode",
            "Mode"
            for (mode, title) in [(Mode::Light, "Light"), (Mode::Dark, "Dark")] {
                label {
                    input {
                        r#type: "radio",
                        name: "scheme-mode",
                        disabled: system,
                        checked: selected == mode,
                        onchange: move |_| draft.write().scheme_mut().mode = mode
                    }
                    "{title}"
                }
            }
        }
    }
}

fn swatch(
    label: &str,
    value: &str,
    index: usize,
    mapping: bool,
    mut draft: Signal<Draft>,
) -> Element {
    let title = if mapping {
        format!("Replace {label}")
    } else {
        label.to_owned()
    };
    let original = label.to_owned();
    rsx! {
        div {
            key: "{label}",
            if mapping {
                button {
                    r#type: "button",
                    "aria-label": "Reset {label}",
                    title: "Restore original color",
                    onclick: move |_| draft.write().paint(true, index, original.clone()),
                    i { background: "{label}" }
                    "→"
                }
            }
            label {
                "{label}"
                input {
                    r#type: "color",
                    "aria-label": title,
                    value: "{value}",
                    oninput: move |event| draft.write().paint(mapping, index, event.value())
                }
                code { "{value}" }
            }
        }
    }
}

fn sample(scheme: &Scheme, roles: &[[String; 4]]) -> Element {
    let mut css = match scheme.mode {
        Mode::Light => String::from("color-scheme:light;"),
        Mode::Dark => String::from("color-scheme:dark;"),
    };
    for (role, color) in roles.iter().zip(&scheme.colors) {
        let _ = write!(css, "--{}:{color};", role[1]);
    }
    rsx! {
        svg {
            view_box: "0 0 264 114",
            "aria-label": "Scheme sample",
            role: "img",
            class: "scheme-sample",
            style: css,
            defs {
                pattern {
                    id: "sample-grid",
                    width: "12",
                    height: "12",
                    "patternUnits": "userSpaceOnUse",
                    circle {
                        cx: "6",
                        cy: "6",
                        r: "1",
                        fill: "var(--grid)"
                    }
                }
            }
            rect {
                width: "264",
                height: "114",
                fill: "url(#sample-grid)"
            }
            g {
                stroke_width: "2",
                fill: "none",
                path {
                    d: "M18 54H90 M174 54H246 M210 54V90",
                    stroke: "var(--wire)"
                }
                path {
                    d: "M90 54H102 M162 54H174 M194 90H226 M200 96H220 M205 102H215",
                    stroke: "var(--symbol)"
                }
                rect {
                    x: "102",
                    y: "43",
                    width: "60",
                    height: "22",
                    stroke: "var(--symbol)",
                    fill: "var(--body-paper)"
                }
                for x in [90, 174] {
                    circle {
                        cx: "{x}",
                        cy: "54",
                        r: "3",
                        stroke: "var(--pin)",
                        fill: "var(--pin-center)"
                    }
                }
                circle {
                    cx: "210",
                    cy: "54",
                    r: "3.5",
                    fill: "var(--junction)"
                }
            }
            text {
                x: "132",
                y: "33",
                text_anchor: "middle",
                fill: "var(--reference)",
                "R1"
            }
            text {
                x: "132",
                y: "86",
                text_anchor: "middle",
                fill: "var(--value)",
                "10 kΩ"
            }
            text {
                x: "18",
                y: "43",
                fill: "var(--net)",
                "IN"
            }
        }
    }
}

#[derive(Serialize)]
struct NameResponse {
    name: String,
    error: &'static str,
}

crate::instrument_view!(SchemeAction, Prompt, NameResponse, action);

fn action(view: &Prompt, send: Callback<NameResponse>) -> Element {
    let mut name = use_signal(|| view.suggested.clone());
    let prompt = use_context::<Signal<Prompt>>();
    use_effect(move || {
        let prompt = prompt.read();
        let name = name.read().trim().to_owned();
        let error = if prompt.action == Action::Delete {
            ""
        } else if name.is_empty() {
            "Enter a name."
        } else if prompt.reserved.contains(&name.to_lowercase()) {
            "This name is already in use."
        } else {
            ""
        };
        send.call(NameResponse { name, error });
    });
    rsx! {
        if view.action == Action::Delete {
            span { "Delete “{view.suggested}”?" }
        } else {
            label {
                "Scheme name"
                input {
                    value: "{name}",
                    onmounted: move |event| async move { let _ = event.set_focus(true).await; },
                    onfocus: move |event| {
                        if let Some(input) = event.as_web_event().target().and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok()) {
                            input.select();
                        }
                    },
                    oninput: move |event| name.set(event.value())
                }
            }
        }
    }
}
