use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsCast;

crate::instrument_view!(PostProcessorDialog, Snapshot, ProcessorCommand, render);

const REAL: &[&str] = &[
    "+", "-", "*", "/", "^", "sin", "cos", "tan", "log10", "atan", "arc", "radtodeg", "degtorad",
    "ln", "exp", "abs",
];
const AC: &[&str] = &[
    "+",
    "-",
    "*",
    "/",
    "^",
    "mag",
    "phase",
    "real",
    "imag",
    "conj",
    "db",
    "abs",
    "sqrt",
    "exp",
    "ln",
    "log10",
    "sin",
    "cos",
    "tan",
    "atan",
    "arc",
    "radtodeg",
    "degtorad",
    "frequency",
    "pi",
    "j",
];

#[derive(Clone, Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct Definition {
    name: String,
    expression: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    x_expression: Option<String>,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Curve {
    name: String,
    title: String,
    definition: Option<Definition>,
    #[serde(default)]
    ac_input: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Project {
    definitions: Vec<Definition>,
    errors: Vec<String>,
    source_columns: usize,
    ac_signals: Option<serde::de::IgnoredAny>,
    #[serde(default)]
    trajectory: bool,
}

#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
enum Mode {
    Add,
    Evaluate,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent native and result flags"
)]
struct Snapshot {
    mode: Mode,
    count: usize,
    signals: Vec<Curve>,
    project: Option<Project>,
    transient: bool,
    unavailable: Option<String>,
    stale: bool,
    busy: bool,
    error: String,
    created: usize,
    help_available: bool,
}

impl Snapshot {
    fn ac(&self) -> bool {
        self.project
            .as_ref()
            .is_some_and(|p| p.ac_signals.is_some())
    }

    fn curves(&self) -> Vec<Curve> {
        let mut curves = self.signals.clone();
        let Some(project) = self
            .project
            .as_ref()
            .filter(|p| !p.trajectory && p.ac_signals.is_none())
        else {
            return curves;
        };
        let mut unmapped = project.definitions.clone();
        for curve in curves
            .iter_mut()
            .skip(project.source_columns.saturating_sub(1))
        {
            if let Some(i) = unmapped
                .iter()
                .position(|d| d.name.to_lowercase() == curve.name.to_lowercase())
            {
                curve.definition = Some(unmapped.remove(i));
            }
        }
        // Keep trace indexes stable even for functions without a plotted column.
        for definition in unmapped {
            let suffix = if definition.x_expression.is_some() {
                "XY"
            } else {
                "unavailable"
            };
            curves.push(Curve {
                name: definition.name.clone(),
                title: format!("{} · {suffix}", definition.name),
                definition: Some(definition),
                ac_input: false,
            });
        }
        curves
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
enum Action {
    Apply,
    Create,
    Preview,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
enum Change {
    Insert,
    Replace,
    Show,
}

#[derive(Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum ProcessorCommand {
    Cancel,
    Help,
    Clear,
    Focus {
        horizontal: bool,
        caret: Option<usize>,
        focus: bool,
    },
    Process {
        action: Action,
        selected: Vec<usize>,
        definitions: Vec<Definition>,
        #[serde(skip_serializing_if = "Option::is_none")]
        edit: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        remove: Option<String>,
        change: Change,
    },
}

enum Pending {
    Trace(usize),
    Function(Definition),
}

#[derive(Default)]
enum Operation {
    #[default]
    Insert,
    Edit(String),
    Delete(String),
}

#[derive(Default)]
enum Axis {
    X,
    #[default]
    Y,
}

#[derive(Default)]
struct Editor {
    curves: Vec<Curve>,
    more: bool,
    filter: String,
    chosen: Vec<usize>,
    removed: Vec<usize>,
    pending: Vec<Pending>,
    operation: Operation,
    active: Axis,
    token: usize,
    counter: usize,
    draft: Definition,
    hidden_x: String,
    error: String,
    created: usize,
}

impl Editor {
    fn new(snapshot: &Snapshot) -> Self {
        let mut editor = Self {
            curves: snapshot.curves(),
            more: snapshot.mode == Mode::Evaluate,
            created: snapshot.created,
            ..Self::default()
        };
        editor.advance();
        editor
    }

    fn duplicate(&self, name: &str) -> bool {
        self.pending.iter().any(|entry|matches!(entry,Pending::Function(d) if d.name.to_lowercase()==name.to_lowercase()))
    }

    fn advance(&mut self) {
        loop {
            self.counter += 1;
            let name = format!("MyFunction{}", self.counter);
            if !self.duplicate(&name)
                && !self
                    .curves
                    .iter()
                    .any(|c| c.name.eq_ignore_ascii_case(&name))
            {
                self.draft.name = name;
                break;
            }
        }
    }

    fn definition(&self) -> Definition {
        let mut definition = self.draft.clone();
        definition.name = definition.name.trim().into();
        definition
    }

    fn selected(&self) -> Option<&Curve> {
        let [i] = self.chosen.as_slice() else {
            return None;
        };
        self.curves.get(*i)
    }

    fn traces_only(&self, snapshot: &Snapshot) -> bool {
        !self.chosen.is_empty() && self.chosen.iter().all(|i| *i < snapshot.count)
    }

    fn input(&self, snapshot: &Snapshot) -> String {
        self.selected()
            .filter(|curve| {
                if snapshot.ac() {
                    curve.ac_input
                } else {
                    self.traces_only(snapshot)
                }
            })
            .map_or_else(String::new, |curve| {
                format!(
                    "{}{}",
                    curve.name,
                    if snapshot.transient { "(t)" } else { "" }
                )
            })
    }

    fn clear(&mut self, send: Callback<ProcessorCommand>) {
        self.error.clear();
        send.call(ProcessorCommand::Clear);
    }

    fn edit(&mut self, definition: Option<Definition>, send: Callback<ProcessorCommand>) {
        self.operation = definition
            .as_ref()
            .map_or(Operation::Insert, |d| Operation::Edit(d.name.clone()));
        self.draft = definition.unwrap_or_else(|| Definition {
            name: format!("MyFunction{}", self.counter),
            ..Definition::default()
        });
        self.hidden_x.clear();
        self.active = Axis::Y;
        self.more = true;
        self.clear(send);
        send.call(ProcessorCommand::Focus {
            horizontal: false,
            caret: None,
            focus: true,
        });
    }

    fn process(&mut self, action: Action, send: Callback<ProcessorCommand>) {
        let mut selected = vec![];
        let mut definitions = vec![];
        let edit = if let Operation::Edit(name) = &self.operation {
            Some(name.clone())
        } else {
            None
        };
        let remove = if let Operation::Delete(name) = &self.operation {
            Some(name.clone())
        } else {
            None
        };
        if action != Action::Apply || edit.is_some() {
            let definition = self.definition();
            if action != Action::Apply && self.duplicate(&definition.name) {
                self.error = "A function with that name is already in Curves to insert.".into();
                return;
            }
            definitions.push(definition);
        } else {
            for item in &self.pending {
                match item {
                    Pending::Trace(index) => selected.push(*index),
                    Pending::Function(d) => definitions.push(d.clone()),
                }
            }
        }
        let change = if edit.is_some() || remove.is_some() {
            Change::Replace
        } else if definitions.is_empty() {
            Change::Show
        } else {
            Change::Insert
        };
        self.error.clear();
        send.call(ProcessorCommand::Process {
            action,
            selected,
            definitions,
            edit,
            remove,
            change,
        });
    }

    fn insert(&mut self, value: &str, call: bool, send: Callback<ProcessorCommand>) {
        let horizontal = matches!(self.active, Axis::X) && self.draft.x_expression.is_some();
        let selector = if horizontal {
            "[data-horizontal]"
        } else {
            "[data-expression]"
        };
        let Some(field) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|doc| {
                doc.query_selector(&format!(".post-processor {selector}"))
                    .ok()
                    .flatten()
            })
            .and_then(|element| element.dyn_into::<web_sys::HtmlInputElement>().ok())
        else {
            return;
        };
        // Selection offsets from the browser count UTF-16 code units.
        let mut text: Vec<_> = field.value().encode_utf16().collect();
        let start = field
            .selection_start()
            .ok()
            .flatten()
            .map_or(text.len(), |i| i as usize);
        let end = field
            .selection_end()
            .ok()
            .flatten()
            .map_or(start, |i| i as usize);
        let mut content: Vec<_> = value.encode_utf16().collect();
        if call {
            content.push(u16::from(b'('));
            content.extend_from_slice(&text[start..end]);
            content.push(u16::from(b')'));
        }
        let caret = start + content.len() - usize::from(call && start == end);
        text.splice(start..end, content);
        let next = String::from_utf16_lossy(&text);
        if horizontal {
            self.draft.x_expression = Some(next);
        } else {
            self.draft.expression = next;
        }
        self.clear(send);
        send.call(ProcessorCommand::Focus {
            horizontal,
            caret: Some(caret),
            focus: true,
        });
    }

    fn token(&mut self, functions: &[&str], index: usize, send: Callback<ProcessorCommand>) {
        if let Some(&value) = functions.get(index) {
            self.token = index;
            self.insert(
                value,
                index >= 5 && !matches!(value, "j" | "pi" | "frequency"),
                send,
            );
        }
    }
}

const FILTERS: [(&str, &str); 4] = [
    ("smooth", "Moving average"),
    ("median", "Median"),
    ("lowpass", "Low-pass RC"),
    ("highpass", "High-pass RC"),
];

fn window(method: &str) -> bool {
    matches!(method, "smooth" | "median")
}

struct Filter<'a> {
    method: &'static str,
    input: &'a str,
    parameter: &'a str,
}

fn filter_call(text: &str) -> Option<Filter<'_>> {
    let (name, body) = text.split_once('(')?;
    let method = FILTERS
        .iter()
        .find(|(key, _)| name.trim_end().eq_ignore_ascii_case(key))?
        .0;
    let mut depth = 0_usize;
    for (i, c) in body.char_indices() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.checked_sub(1)?,
            ',' if depth == 0 => {
                return Some(Filter {
                    method,
                    input: &body[..i],
                    parameter: &body[i + 1..],
                });
            }
            _ => {}
        }
    }
    None
}

fn read_filter(text: &str) -> Option<Filter<'_>> {
    filter_call(text.trim().strip_suffix(')')?)
}

fn contains_filter(text: &str) -> bool {
    text.char_indices().any(|(i, c)| {
        matches!(c.to_ascii_lowercase(), 's' | 'm' | 'l' | 'h')
            && !text[..i].ends_with(|ch: char| ch.is_ascii_alphanumeric() || ch == '_')
            && filter_call(&text[i..]).is_some()
    })
}

fn issue(snapshot: &Snapshot, draft: &Definition) -> Option<&'static str> {
    if snapshot.ac() {
        return None;
    }
    let y = &draft.expression;
    if draft
        .x_expression
        .as_ref()
        .is_some_and(|x| contains_filter(x) || contains_filter(y))
    {
        return Some(
            "Filters require an ordinary function. Turn off XY Plot or remove the filter.",
        );
    }
    let Some(filter) = read_filter(y) else {
        return contains_filter(y).then_some("Use a single outer filter with an expression and a parameter, such as smooth(In(t),5).");
    };
    if filter.input.trim().is_empty() {
        return Some("Enter an expression or select a signal and click Add curve.");
    }
    if contains_filter(filter.input) {
        return Some(
            "Apply one filter at a time. Create a separate function for the inner filter.",
        );
    }
    let value = filter.parameter.trim();
    if window(filter.method) {
        if !value
            .parse::<u16>()
            .is_ok_and(|n| (3..=1001).contains(&n) && n % 2 == 1)
        {
            return Some("Window size must be an odd number from 3 to 1001 samples.");
        }
    } else if !snapshot.transient {
        return Some("Low-pass and high-pass filters require a transient analysis.");
    } else if !value.parse::<f64>().is_ok_and(|n| n.is_finite() && n > 0.0) {
        return Some("Enter a positive cutoff in Hz, such as 1000 or 1e3.");
    }
    None
}

fn choose_method(
    mut state: Signal<Editor>,
    method: &str,
    selected: &str,
    send: Callback<ProcessorCommand>,
) {
    let mut editor = state.write();
    let filter = read_filter(&editor.draft.expression);
    let body = filter
        .as_ref()
        .map_or(editor.draft.expression.as_str(), |f| f.input);
    let input = if !method.is_empty() && body.trim().is_empty() {
        selected
    } else {
        body
    };
    let mut caret = input.encode_utf16().count();
    editor.draft.expression = if method.is_empty() {
        input.into()
    } else {
        caret += method.len() + 1;
        let samples = window(method);
        let parameter = filter
            .filter(|f| window(f.method) == samples)
            .map_or(if samples { "5" } else { "1000" }, |f| f.parameter);
        format!("{method}({input},{parameter})")
    };
    editor.clear(send);
    send.call(ProcessorCommand::Focus {
        horizontal: false,
        caret: Some(caret),
        focus: false,
    });
}

fn filters(
    snapshot: &Snapshot,
    mut state: Signal<Editor>,
    send: Callback<ProcessorCommand>,
) -> Element {
    let editor = state.read();
    let selected = editor.input(snapshot);
    let filter = read_filter(&editor.draft.expression);
    let invalid = issue(snapshot, &editor.draft).is_some();
    let method = filter.as_ref().map_or("", |f| f.method);
    let hint = if method.is_empty() {
        "Low-pass and high-pass filters require a transient analysis."
    } else if window(method) {
        "Centered odd window of 3–1001 samples, clipped at both ends."
    } else {
        "First-order RC filter. Enter a positive cutoff frequency in Hz."
    };
    rsx! {
        div { class: "processor-actions processor-filter",
            label { "Signal filter"
                select {
                    aria_label: "Signal filter",
                    value: method,
                    onchange: move |event| choose_method(state, &event.value(), &selected, send),
                    option {value: "", selected: method.is_empty(), "No filter"}
                    for (key, title) in FILTERS {
                        option {
                            value: key,
                            disabled: !snapshot.transient && !window(key),
                            selected: method == key,
                            "{title}"
                        }
                    }
                }
            }
            if let Some(f) = filter {
                label {
                    if window(method) {"Window (samples)"} else {"Cutoff (Hz)"}
                    input {
                        value: "{f.parameter}",
                        aria_invalid: invalid,
                        oninput: move |event| {
                            let mut editor=state.write();
                            if let Some(current) = read_filter(&editor.draft.expression) {
                                editor.draft.expression = format!("{}({},{})", current.method, current.input, event.value());
                                editor.clear(send);
                            }
                        },
                    }
                }
            }
            if !invalid && (!method.is_empty() || !snapshot.transient) {
                p {class: "presentation-hint", "{hint}"}
            }
        }
    }
}

fn indexes(event: &FormEvent) -> Vec<usize> {
    event
        .values()
        .into_iter()
        .filter_map(|(_, value)| {
            if let dioxus::html::FormValue::Text(text) = value {
                text.parse().ok()
            } else {
                None
            }
        })
        .collect()
}

fn focus(event: MountedEvent) {
    spawn(async move {
        let _ = event.set_focus(true).await;
    });
}

fn lists(
    snapshot: &Snapshot,
    mut state: Signal<Editor>,
    send: Callback<ProcessorCommand>,
) -> Element {
    let editor = state.read();
    let initial = snapshot.mode == Mode::Add;
    let filter = editor.filter.to_lowercase();
    let available = editor.curves.iter().enumerate().filter(|(index, c)| {
        !editor
            .pending
            .iter()
            .any(|entry| matches!(entry, Pending::Trace(i) if i == index))
            && format!("{} {}", c.name, c.title)
                .to_lowercase()
                .contains(&filter)
    });
    let can_show = editor.traces_only(snapshot)
        && matches!(editor.operation, Operation::Insert)
        && !(snapshot.ac()
            && editor
                .pending
                .iter()
                .any(|entry| matches!(entry, Pending::Function(_))));
    let add = move |_| {
        if can_show {
            let mut data = state.write();
            let chosen = std::mem::take(&mut data.chosen);
            data.pending.extend(chosen.into_iter().map(Pending::Trace));
            data.error.clear();
            send.call(ProcessorCommand::Clear);
        }
    };
    rsx! {
        label {class: "dialog-field", "Filter"
            input {
                r#type: "search",
                value: "{editor.filter}",
                oninput: move |event| {
                    let mut data=state.write();
                    data.filter = event.value();
                    data.chosen.clear();
                },
            }
        }
        div {class: "processor-lists",
            label {"Available curves"
                select {
                    "data-available": "true",
                    multiple: true,
                    size: 6,
                    onmounted: move |event| if initial {focus(event);},
                    onchange: move |event| state.write().chosen = indexes(&event),
                    ondoubleclick: add,
                    for (index, curve) in available {
                        option {
                            key: "{index}",
                            selected: editor.chosen.contains(&index),
                            value: "{index}",
                            title: "{curve.name}",
                            "{curve.title}"
                        }
                    }
                }
            }
            div {
                button {
                    r#type: "button",
                    disabled: !can_show,
                    onclick: add,
                    "Add >>"
                }
                button {
                    r#type: "button",
                    disabled: editor.removed.is_empty(),
                    onclick: move |_| {
                        let mut data=state.write();
                        let removed=std::mem::take(&mut data.removed);
                        for i in removed.into_iter().rev() {data.pending.remove(i);}
                        data.error.clear();
                        send.call(ProcessorCommand::Clear);
                    },
                    "<< Remove"
                }
            }
            label {"Curves to insert"
                select {
                    multiple: true,
                    size: 6,
                    onchange: move |event| state.write().removed = indexes(&event),
                    for (i, entry) in editor.pending.iter().enumerate() {
                        option {
                            key: "{i}",
                            value: "{i}",
                            selected: editor.removed.contains(&i),
                            {match entry {
                                Pending::Trace(index)=>editor.curves[*index].title.as_str(),
                                Pending::Function(d)=>d.name.as_str(),
                            }}
                        }
                    }
                }
            }
        }
    }
}

fn project(
    snapshot: &Snapshot,
    mut state: Signal<Editor>,
    send: Callback<ProcessorCommand>,
) -> Element {
    if let Some(reason) = &snapshot.unavailable {
        return rsx! {p {"{reason}"}};
    }
    let Some(project) = &snapshot.project else {
        return rsx! {};
    };
    let editor = state.read();
    let saved = editor.selected().and_then(|c| c.definition.as_ref());
    let disabled = saved.is_none() || !editor.pending.is_empty() || snapshot.stale;
    rsx! {
        section {
            class: "processor-project",
            aria_label: "Project functions",
            if let Operation::Delete(name) = &editor.operation {
                p {"Delete " strong {"{name}"} " from this project? This removes the calculated curve."}
            } else if let Operation::Edit(name) = &editor.operation {
                div {class: "processor-actions",
                    strong {"Editing {name}"}
                    button {
                        r#type: "button",
                        onclick: move |_| state.write().edit(None, send),
                        "Stop editing"
                    }
                }
            } else if !project.definitions.is_empty() {
                div {class: "processor-actions",
                    button {
                        r#type: "button",
                        disabled,
                        onclick: move |_| {
                            let saved=state.read().selected().and_then(|c|c.definition.clone());
                            if saved.is_some() {state.write().edit(saved, send);}
                        },
                        "Edit function"
                    }
                    button {
                        r#type: "button",
                        disabled,
                        onclick: move |_| {
                            let mut data=state.write();
                            if let Some(d) = data.selected().and_then(|c|c.definition.as_ref()) {
                                data.operation = Operation::Delete(d.name.clone());
                                data.clear(send);
                            }
                        },
                        "Delete function"
                    }
                    span {
                        if !editor.pending.is_empty() {"Apply or remove pending curves first."}
                        else if let Some(d)=saved {
                            code {
                                if let Some(x) = &d.x_expression {"({x}, {d.expression})"} else {"{d.expression}"}
                            }
                        } else {"Select a project function in Available curves."}
                    }
                }
            }
            p {"Save the circuit to keep your functions. Running this analysis again recalculates them."}
        }
    }
}

fn expressions(
    snapshot: &Snapshot,
    mut state: Signal<Editor>,
    send: Callback<ProcessorCommand>,
) -> Element {
    let editor = state.read();
    let ac = snapshot.ac();
    let functions = if ac { AC } else { REAL };
    let selected = editor.input(snapshot);
    let xy = editor.draft.x_expression.is_some();
    let initial = snapshot.mode == Mode::Evaluate;
    rsx! {
        div {class: "processor-actions",
            button {
                r#type: "button",
                disabled: selected.is_empty(),
                onclick: move |_| state.write().insert(&selected, false, send),
                "Add curve"
            }
            label {"Built-in functions "
                select {
                    value: "{editor.token}",
                    onchange: move |event| if let Ok(index) = event.value().parse() {
                        state.write().token(functions, index, send);
                    },
                    for (i, &token) in functions.iter().enumerate() {
                        option {
                            value: "{i}",
                            selected: editor.token == i,
                            disabled: !ac && token == "arc",
                            "{token}"
                        }
                    }
                }
            }
            button {
                r#type: "button",
                onclick: move |_| {
                    let index=state.read().token;
                    state.write().token(functions, index, send);
                },
                "Add function"
            }
            if !ac {
                label {
                    input {
                        r#type: "checkbox",
                        checked: xy,
                        onchange: move |event| {
                            let mut data=state.write();
                            if event.checked() {
                                data.active = Axis::X;
                                data.draft.x_expression = Some(std::mem::take(&mut data.hidden_x));
                            } else {
                                data.active = Axis::Y;
                                data.hidden_x = data.draft.x_expression.take().unwrap_or_default();
                            }
                            data.clear(send);
                        },
                    }
                    " XY Plot"
                }
            }
        }
        if ac {
            p {class: "presentation-hint",
                "Use the original phasors in expressions. " code {"mag"} " returns magnitude and "
                code {"phase"} " returns degrees. Use " code {"frequency"} " for Hz and "
                code {"j"} " for the imaginary unit."
            }
        }
        div {class: "processor-expressions",
            if let Some(x) = &editor.draft.x_expression {
                label {"Line Edit - X Part"
                    input {
                        "data-horizontal": "true",
                        value: "{x}",
                        onfocus: move |_| state.write().active = Axis::X,
                        oninput: move |event| {
                            let mut data=state.write();
                            data.draft.x_expression = Some(event.value());
                            data.clear(send);
                        },
                    }
                }
            }
            label {
                if xy {"Line Edit - Y Part"} else {"Line Edit"}
                input {
                    "data-expression": "true",
                    value: "{editor.draft.expression}",
                    onmounted: move |event| if initial {focus(event);},
                    onfocus: move |_| state.write().active = Axis::Y,
                    oninput: move |event| {
                        let mut data=state.write();
                        data.draft.expression = event.value();
                        data.clear(send);
                    },
                }
            }
        }
    }
}

fn calculation(
    snapshot: &Snapshot,
    mut state: Signal<Editor>,
    send: Callback<ProcessorCommand>,
) -> Element {
    let editor = state.read();
    let editing = matches!(editor.operation, Operation::Edit(_));
    let ac = snapshot.ac();
    let xy = editor.draft.x_expression.is_some();
    let showing = ac
        && editor
            .pending
            .iter()
            .any(|entry| matches!(entry, Pending::Trace(_)));
    let problem = issue(snapshot, &editor.draft);
    let disabled = snapshot.stale || problem.is_some();
    rsx! {
        section {class: "processor-edit",
            {expressions(snapshot, state, send)}
            if !xy && !ac {{filters(snapshot, state, send)}}
            if let Some(message) = problem {
                p {
                    role: "alert",
                    class: "dialog-error",
                    "{message}"
                }
            }
            div {class: "processor-actions",
                label {
                    if editing {"Function name "} else {"New function name "}
                    input {
                        value: "{editor.draft.name}",
                        oninput: move |event| {
                            state.write().draft.name = event.value();
                            send.call(ProcessorCommand::Clear);
                        },
                    }
                }
                if !editing {
                    button {
                        r#type: "button",
                        disabled: disabled || showing,
                        onclick: move |_| state.write().process(Action::Create, send),
                        "Create"
                    }
                }
                button {
                    r#type: "button",
                    disabled,
                    onclick: move |_| state.write().process(Action::Preview, send),
                    "Preview"
                }
            }
            p {
                if editing {"Preview checks the new expression. OK updates the project function."}
                else if showing {"Show the selected curves or remove them before creating an AC function."}
                else if ac {"Create queues the function. OK opens each AC function on a separate page."}
                else if xy {"An XY plot opens on its own page. Insert it separately."}
                else {"Create adds the function to Curves to insert. OK applies the list to this page."}
            }
            div {"data-rsx-slot": "preview"}
        }
    }
}

fn actions(
    snapshot: &Snapshot,
    mut state: Signal<Editor>,
    send: Callback<ProcessorCommand>,
    disabled: bool,
) -> Element {
    let editor = state.read();
    let deleting = matches!(editor.operation, Operation::Delete(_));
    let inserting = matches!(editor.operation, Operation::Insert);
    let busy = snapshot.busy;
    let help = snapshot.help_available;
    rsx! {
        footer {
            button {
                r#type: "button",
                disabled: busy || !help,
                title: if help {"Open the TIARA wiki (F1)"} else {"Help is unavailable."},
                onclick: move |_| send.call(ProcessorCommand::Help),
                "Help"
            }
            span {class: "toolbar-spacer"}
            if inserting {
                button {
                    r#type: "button",
                    disabled: busy || snapshot.unavailable.is_some(),
                    title: snapshot.unavailable.clone(),
                    onclick: move |_| {
                        let mut data=state.write();
                        data.more = !data.more;
                    },
                    if editor.more {"Less <<"} else {"More >>"}
                }
            }
            button {
                r#type: "button",
                disabled: busy,
                onclick: move |_| send.call(ProcessorCommand::Cancel),
                "Cancel"
            }
            button {
                r#type: "submit",
                class: "primary",
                disabled,
                if busy {"Running…"} else if deleting {"Delete"} else {"OK"}
            }
        }
    }
}

fn render(snapshot: &Snapshot, send: Callback<ProcessorCommand>) -> Element {
    let mut state = use_signal(|| Editor::new(snapshot));
    let updates = use_context::<Signal<Snapshot>>();
    use_effect(move || {
        let created = updates.read().created;
        if created > state.peek().created {
            let mut editor = state.write();
            let definition = editor.definition();
            editor.pending.push(Pending::Function(definition));
            editor.advance();
            editor.created = created;
        }
    });
    let editor = state.read();
    let deleting = matches!(editor.operation, Operation::Delete(_));
    let inserting = matches!(editor.operation, Operation::Insert);
    let busy = snapshot.busy;
    let disabled = busy
        || snapshot.stale
        || (inserting && editor.pending.is_empty())
        || (matches!(editor.operation, Operation::Edit(_))
            && issue(snapshot, &editor.draft).is_some());
    let error = if snapshot.stale {
        "The result changed. Close this dialog and select the current page."
    } else if editor.error.is_empty() {
        &snapshot.error
    } else {
        &editor.error
    };
    rsx! {
        form {
            onsubmit: move |event| {
                event.prevent_default();
                if !disabled {state.write().process(Action::Apply, send);}
            },
            header {
                h2 {"Post-processor"}
                button {
                    r#type: "button",
                    aria_label: "Close Post-processor",
                    disabled: busy,
                    onclick: move |_| send.call(ProcessorCommand::Cancel),
                    "×"
                }
            }
            fieldset {
                class: "dialog-fields",
                disabled: busy,
                if let Some(source)=snapshot.project.as_ref().filter(|p| !p.errors.is_empty()) {
                    ul {
                        class: "processor-errors",
                        role: "alert",
                        for message in &source.errors {li {"{message}"}}
                    }
                }
                {lists(snapshot, state, send)}
                {project(snapshot, state, send)}
                if editor.more && !deleting {{calculation(snapshot, state, send)}}
            }
            if !error.is_empty() {
                p {
                    class: "dialog-error",
                    role: "alert",
                    "{error}"
                }
            }
            {actions(snapshot, state, send, disabled)}
        }
    }
}
