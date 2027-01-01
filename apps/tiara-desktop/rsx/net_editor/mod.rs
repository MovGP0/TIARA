use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

crate::instrument_view!(NetEditor, Snapshot, NetCommand, render);

const PAGE: usize = 32;

#[derive(Clone, Deserialize, Serialize)]
struct Class {
    name: String,
    width: f64,
}

#[derive(Clone, Deserialize, Serialize)]
struct RoutingRule {
    net: String,
    class: Option<String>,
    width: Option<f64>,
}

#[derive(Clone, Deserialize, Serialize)]
struct Rules {
    layers: u8,
    grid: f64,
    clearance: f64,
    width: f64,
    classes: Vec<Class>,
    nets: Vec<RoutingRule>,
}

#[derive(Deserialize)]
struct Snapshot {
    rules: Rules,
    nets: Vec<String>,
    layers: Vec<Option<String>>,
    busy: bool,
    error: String,
}

#[derive(Clone, Serialize)]
enum NetCommand {
    Cancel,
    Apply { rules: Rules, resize: bool },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Unit {
    Mm,
    Mil,
}

impl Unit {
    const fn factor(self) -> f64 {
        match self {
            Self::Mm => 1.,
            Self::Mil => 0.0254,
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Mm => "mm",
            Self::Mil => "mil",
        }
    }
}

// Unit changes only affect the display. Retain the original value or input
// text to avoid accumulating rounding errors on repeated conversions.
#[derive(Clone)]
enum Length {
    Saved(f64),
    Edited(String, Unit),
}

impl Length {
    fn mm(&self) -> f64 {
        match self {
            Self::Saved(mm) => *mm,
            Self::Edited(text, unit) => text.parse::<f64>().unwrap_or_default() * unit.factor(),
        }
    }

    fn valid(&self) -> bool {
        (0.001..=100.).contains(&self.mm())
    }

    fn formatted(&self, unit: Unit) -> String {
        let value = self.mm() / unit.factor();
        format!("{value:.9e}")
            .parse::<f64>()
            .unwrap_or(value)
            .to_string()
    }

    fn display(&self, unit: Unit) -> String {
        if let Self::Edited(text, original) = self
            && *original == unit
        {
            return text.clone();
        }
        self.formatted(unit)
    }
}

struct NetClass {
    id: usize,
    name: String,
    width: Length,
}

struct Assignment {
    net: String,
    class: Option<usize>,
    width: Option<Length>,
}

enum Patch {
    Class(Option<usize>),
    Width(Option<Length>),
}

struct Draft {
    unit: Unit,
    layers: u8,
    grid: Length,
    clearance: Length,
    width: Length,
    classes: Vec<NetClass>,
    assignments: Vec<Assignment>,
    selection: Vec<String>,
    search: String,
    page: usize,
    resize: bool,
    submitted: bool,
}

impl Draft {
    fn new(rules: &Rules) -> Self {
        Self {
            unit: Unit::Mm,
            layers: rules.layers,
            grid: Length::Saved(rules.grid),
            clearance: Length::Saved(rules.clearance),
            width: Length::Saved(rules.width),
            classes: rules
                .classes
                .iter()
                .enumerate()
                .map(|(id, item)| NetClass {
                    id,
                    name: item.name.clone(),
                    width: Length::Saved(item.width),
                })
                .collect(),
            assignments: rules
                .nets
                .iter()
                .map(|item| Assignment {
                    net: item.net.clone(),
                    class: item
                        .class
                        .as_ref()
                        .and_then(|name| rules.classes.iter().position(|c| &c.name == name)),
                    width: item.width.map(Length::Saved),
                })
                .collect(),
            selection: Vec::new(),
            search: String::new(),
            page: 0,
            resize: false,
            submitted: false,
        }
    }

    fn class(&self, id: usize) -> Option<&NetClass> {
        self.classes.iter().find(|class| class.id == id)
    }

    fn issue(&self, layers: &[Option<String>]) -> &'static str {
        let mut names = HashSet::new();
        for class in &self.classes {
            let name = class.name.trim();
            if name.is_empty() || name.len() > 64 {
                return "Enter a class name of up to 64 bytes.";
            }
            if !names.insert(name.to_lowercase()) {
                return "Class names must be unique.";
            }
        }
        if self.layers == 1 && layers.iter().any(|layer| layer.as_deref() == Some("back")) {
            return "Remove back tracks before switching to front copper only.";
        }
        if ![&self.width, &self.grid, &self.clearance]
            .into_iter()
            .chain(self.classes.iter().map(|class| &class.width))
            .chain(
                self.assignments
                    .iter()
                    .filter_map(|item| item.width.as_ref()),
            )
            .all(Length::valid)
        {
            return "Widths, grid and clearance must be between 0.001 and 100 mm.";
        }
        ""
    }

    fn save(&self) -> NetCommand {
        NetCommand::Apply {
            rules: Rules {
                layers: self.layers,
                grid: self.grid.mm(),
                clearance: self.clearance.mm(),
                width: self.width.mm(),
                classes: self
                    .classes
                    .iter()
                    .map(|class| Class {
                        name: class.name.trim().to_owned(),
                        width: class.width.mm(),
                    })
                    .collect(),
                nets: self
                    .assignments
                    .iter()
                    .map(|item| RoutingRule {
                        net: item.net.clone(),
                        class: item
                            .class
                            .and_then(|id| self.class(id))
                            .map(|class| class.name.trim().to_owned()),
                        width: item.width.as_ref().map(Length::mm),
                    })
                    .collect(),
            },
            resize: self.resize,
        }
    }

    fn add(&mut self) {
        let id = self.classes.last().map_or(0, |class| class.id + 1);
        let mut suffix = self.classes.len() + 1;
        while self.classes.iter().any(|class| {
            class
                .name
                .trim()
                .eq_ignore_ascii_case(&format!("Class {suffix}"))
        }) {
            suffix += 1;
        }
        self.classes.push(NetClass {
            id,
            name: format!("Class {suffix}"),
            width: self.width.clone(),
        });
    }

    fn remove(&mut self, id: usize) {
        self.classes.retain(|class| class.id != id);
        self.assignments.retain_mut(|item| {
            if item.class != Some(id) {
                return true;
            }
            item.class = None;
            item.width.is_some()
        });
    }

    fn assign(&mut self, net: &str, patch: &Patch) {
        let grouped = self.selection.iter().any(|key| key == net);
        let selected = if grouped {
            self.selection.as_slice()
        } else {
            &[]
        };
        for key in selected
            .iter()
            .map(String::as_str)
            .chain((!grouped).then_some(net))
        {
            let index = self
                .assignments
                .iter()
                .position(|item| item.net == key)
                .unwrap_or_else(|| {
                    self.assignments.push(Assignment {
                        net: key.to_owned(),
                        class: None,
                        width: None,
                    });
                    self.assignments.len() - 1
                });
            let item = &mut self.assignments[index];
            match patch {
                Patch::Class(id) => item.class = *id,
                Patch::Width(width) => item.width.clone_from(width),
            }
            if item.class.is_none() && item.width.is_none() {
                self.assignments.remove(index);
            }
        }
    }
}

fn focus(event: MountedEvent) {
    spawn(async move {
        let _ = event.set_focus(true).await;
    });
}

#[derive(Clone, Copy)]
enum Field<'a> {
    Grid,
    Clearance,
    Track,
    Class,
    Override(&'a str),
}

fn measure(
    field: Field<'_>,
    unit: Unit,
    value: Option<&Length>,
    mut change: impl FnMut(Length) + 'static,
) -> Element {
    let optional = matches!(field, Field::Override(_));
    let initial = matches!(field, Field::Track);
    let label = match field {
        Field::Grid => "Grid",
        Field::Clearance => "Clearance",
        Field::Track => "Track width",
        Field::Class => "Width",
        Field::Override(label) => label,
    };

    let input = rsx! {
        input {
            r#type: "number",
            step: "any",
            "aria-label": "{label}",
            required: !optional,
            placeholder: optional.then_some("Inherit"),
            "aria-invalid": value.map_or(!optional, |length| !length.valid()).to_string(),
            value: value.map_or_else(String::new, |length| length.display(unit)),
            onmounted: move |event| if initial { focus(event); },
            oninput: move |event| change(Length::Edited(event.value(), unit)),
        }
    };
    if optional {
        input
    } else {
        rsx! { label { "{label}" {input} } }
    }
}

fn defaults(mut draft: Signal<Draft>) -> Element {
    let state = draft.read();
    let unit = state.unit;
    rsx! {
        div { class: "net-heading",
            h3 { "Board defaults" }
            label {
                "Units "
                select {
                    value: unit.label(),
                    onchange: move |event| {
                        draft.write().unit = if event.value() == "mil" { Unit::Mil } else { Unit::Mm };
                    },
                    option { value: "mm", "mm" }
                    option { value: "mil", "mil" }
                }
            }
        }
        div { class: "net-defaults",
            label {
                "Copper layers"
                select {
                    value: state.layers.to_string(),
                    onchange: move |event| {
                        if let Ok(count) = event.value().parse() {
                            draft.write().layers = count;
                        }
                    },
                    option { value: "1", "1 · Front" }
                    option { value: "2", "2 · Front and back" }
                    option { value: "4", "4 · Front, back and two inner planes" }
                }
            }
            {measure(
                Field::Grid,
                state.unit,
                Some(&state.grid),
                move |value| draft.write().grid = value,
            )}
            {measure(
                Field::Clearance,
                state.unit,
                Some(&state.clearance),
                move |value| draft.write().clearance = value,
            )}
            {measure(
                Field::Track,
                state.unit,
                Some(&state.width),
                move |value| draft.write().width = value,
            )}
            button {
                r#type: "button",
                disabled: state.assignments.is_empty() || !state.width.valid(),
                onclick: move |_| draft.write().assignments.clear(),
                title: "Reset every net to the default track width, clearing class assignments and width overrides",
                "Modify all"
            }
        }
        small { "Modify all resets every net to the default track width. Class definitions are kept." }
    }
}

fn classes(mut draft: Signal<Draft>, original: usize) -> Element {
    let state = draft.read();
    rsx! {
        div { class: "net-heading",
            h3 { "Net classes " span { "{state.classes.len()}" } }
            button {
                r#type: "button",
                disabled: state.classes.len() >= 128 || !state.width.valid(),
                onclick: move |_| draft.write().add(),
                "Add class"
            }
        }
        if state.classes.is_empty() {
            small { "Add a class to share a track width across several nets." }
        } else {
            div { class: "net-classes",
                for (i, class) in state.classes.iter().enumerate() {
                    {
                        let id = class.id;
                        rsx! {
                            div { key: "{id}",
                                input {
                                    "aria-label": "Class name {i + 1}",
                                    value: "{class.name}",
                                    onmounted: move |event| if id >= original { focus(event); },
                                    oninput: move |event| draft.write().classes[i].name = event.value(),
                                }
                                {measure(
                                    Field::Class,
                                    state.unit,
                                    Some(&class.width),
                                    move |value| draft.write().classes[i].width = value,
                                )}
                                button {
                                    r#type: "button",
                                    "aria-label": "Delete class {class.name}",
                                    title: "Return assigned nets to the default class. Keep width overrides.",
                                    onclick: move |_| draft.write().remove(id),
                                    "Delete"
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn row(mut draft: Signal<Draft>, net: &str) -> Element {
    let state = draft.read();
    let item = state.assignments.iter().find(|item| item.net == net);
    let id = item.and_then(|item| item.class);
    let width = item.and_then(|item| item.width.as_ref());
    let effective = width
        .or_else(|| id.and_then(|id| state.class(id)).map(|class| &class.width))
        .unwrap_or(&state.width);
    let selected = state.selection.iter().any(|key| key == net);
    let selection_key = net.to_owned();
    let class_key = net.to_owned();
    let width_key = net.to_owned();
    rsx! {
        tr {
            key: "{net}",
            "data-selected": selected.to_string(),
            th { scope: "row",
                label {
                    input {
                        r#type: "checkbox",
                        checked: selected,
                        onchange: move |event| {
                            let selection = &mut draft.write().selection;
                            if event.checked() {
                                selection.push(selection_key.clone());
                            } else {
                                selection.retain(|key| key != &selection_key);
                            }
                        },
                    }
                    "{net}"
                }
            }
            td {
                select {
                    "aria-label": "Class for {net}",
                    value: id.map_or_else(String::new, |id| id.to_string()),
                    onchange: move |event| draft.write().assign(&class_key, &Patch::Class(event.value().parse().ok())),
                    option { value: "", "Board default" }
                    for class in &state.classes {
                        option {
                            key: "{class.id}",
                            value: class.id.to_string(),
                            selected: id == Some(class.id),
                            "{class.name}"
                        }
                    }
                }
            }
            td {
                {measure(
                    Field::Override(&format!("Override for {net}")),
                    state.unit,
                    width,
                    move |value| {
                        let empty = matches!(&value, Length::Edited(text, _) if text.is_empty());
                        draft.write().assign(&width_key, &Patch::Width((!empty).then_some(value)));
                    },
                )}
            }
            td {
                if effective.valid() {
                    "{effective.formatted(state.unit)}"
                } else {
                    "—"
                }
            }
        }
    }
}

fn table(mut draft: Signal<Draft>, nets: &[String]) -> Element {
    let state = draft.read();
    let search = state.search.to_lowercase();
    let filtered: Vec<_> = nets
        .iter()
        .filter(|net| net.to_lowercase().contains(&search))
        .collect();
    let start = state.page * PAGE;
    let end = (start + PAGE).min(filtered.len());
    let visible = filtered.get(start..end).unwrap_or_default();
    let unit = state.unit.label();
    rsx! {
        div { class: "net-heading",
            h3 { "Nets " span { "{nets.len()}" } }
            if !state.selection.is_empty() {
                button {
                    r#type: "button",
                    onclick: move |_| draft.write().selection.clear(),
                    "Clear selection ({state.selection.len()})"
                }
            }
            input {
                r#type: "search",
                "aria-label": "Filter nets",
                placeholder: "Filter nets",
                value: "{state.search}",
                onkeydown: move |event| if event.key() == Key::Enter { event.prevent_default(); },
                oninput: move |event| {
                    let mut state = draft.write();
                    state.search = event.value();
                    state.page = 0;
                },
            }
        }
        small { "Check nets to edit them together. A width override takes priority over the class." }
        div { class: "net-table",
            table {
                thead { tr {
                    th { "Net" }
                    th { "Class" }
                    th { "Override ({unit})" }
                    th { "Width ({unit})" }
                } }
                tbody {
                    for net in visible {
                        {row(draft, net)}
                    }
                }
            }
            if visible.is_empty() {
                small {
                    if nets.is_empty() {
                        "This board has no named nets."
                    } else {
                        "No matching nets."
                    }
                }
            }
        }
        if filtered.len() > PAGE {
            div { class: "net-pagination",
                button {
                    r#type: "button",
                    disabled: start == 0,
                    onclick: move |_| draft.write().page -= 1,
                    "Previous"
                }
                "{start + 1}–{end} of {filtered.len()}"
                button {
                    r#type: "button",
                    disabled: end >= filtered.len(),
                    onclick: move |_| draft.write().page += 1,
                    "Next"
                }
            }
        }
    }
}

fn render(snapshot: &Snapshot, send: Callback<NetCommand>) -> Element {
    let mut draft = use_signal(|| Draft::new(&snapshot.rules));
    let state = draft.read();
    let busy = snapshot.busy;
    let issue = state.issue(&snapshot.layers);
    let disabled = busy || !issue.is_empty();
    let error = if issue.is_empty() && state.submitted {
        snapshot.error.as_str()
    } else {
        issue
    };
    rsx! {
        form {
            style: "display:flex;flex-direction:column;max-height:calc(100dvh - 42px)",
            onsubmit: move |event| {
                event.prevent_default();
                if !disabled {
                    draft.write().submitted = true;
                    let command = draft.peek().save();
                    send.call(command);
                }
            },
            header {
                h2 { "Net Editor" }
                button {
                    r#type: "button",
                    "aria-label": "Close Net Editor",
                    disabled: busy,
                    onclick: move |_| send.call(NetCommand::Cancel),
                    "×"
                }
            }
            fieldset {
                class: "dialog-fields",
                disabled: busy,
                {defaults(draft)}
                {classes(draft, snapshot.rules.classes.len())}
                {table(draft, &snapshot.nets)}
                if !snapshot.layers.is_empty() {
                    label { class: "net-resize",
                        input {
                            r#type: "checkbox",
                            checked: state.resize,
                            onchange: move |event| draft.write().resize = event.checked(),
                        }
                        " Resize existing tracks to match these widths"
                    }
                }
            }
            if !error.is_empty() {
                p { class: "dialog-error", role: "alert", "{error}" }
            }
            footer {
                span { class: "toolbar-spacer" }
                button {
                    r#type: "button",
                    disabled: busy,
                    onclick: move |_| send.call(NetCommand::Cancel),
                    "Cancel"
                }
                button {
                    r#type: "submit",
                    class: "primary",
                    disabled,
                    if busy { "Running…" } else { "Apply" }
                }
            }
        }
    }
}
