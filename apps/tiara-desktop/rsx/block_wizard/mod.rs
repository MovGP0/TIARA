use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

crate::instrument_view!(BlockWizard, Snapshot, BlockCommand, render);

const MAX_NAME: usize = 128;
const MAX_PINS: usize = 512;

#[derive(Clone, Default, PartialEq, Deserialize, Serialize)]
struct Spec {
    name: String,
    top: String,
    right: String,
    bottom: String,
    left: String,
}

#[derive(Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Macro,
    Block,
}

#[derive(Deserialize)]
struct Editing {
    kind: Kind,
    spec: Spec,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    id: String,
    initial_name: String,
    editing: Option<Editing>,
    sequence: usize,
    event: Option<BlockEvent>,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum BlockEvent {
    Submit,
    Back,
    Skip,
    Response { revision: usize, error: String },
}

#[derive(Serialize)]
#[serde(rename_all = "lowercase")]
enum Action {
    Skip,
    Back,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum BlockCommand {
    Dialog {
        label: &'static str,
        disabled: bool,
        action: Option<Action>,
    },
    Preview {
        spec: Spec,
        revision: usize,
        immediate: bool,
    },
    Cancel {
        clear: bool,
    },
    Place {
        spec: Spec,
    },
}

#[derive(Clone, Copy)]
enum Field {
    Name,
    Top,
    Right,
    Bottom,
    Left,
}

impl Field {
    const fn value(self, spec: &mut Spec) -> &mut String {
        match self {
            Self::Name => &mut spec.name,
            Self::Top => &mut spec.top,
            Self::Right => &mut spec.right,
            Self::Bottom => &mut spec.bottom,
            Self::Left => &mut spec.left,
        }
    }
}

struct Edge {
    field: Field,
    key: &'static str,
    label: &'static str,
    rows: u8,
    placeholder: &'static str,
}

const EDGES: [Edge; 4] = [
    Edge {
        field: Field::Top,
        key: "top",
        label: "Top pins",
        rows: 2,
        placeholder: "",
    },
    Edge {
        field: Field::Right,
        key: "right",
        label: "Right pins",
        rows: 5,
        placeholder: "OUT, ~Q~",
    },
    Edge {
        field: Field::Bottom,
        key: "bottom",
        label: "Bottom pins",
        rows: 2,
        placeholder: "",
    },
    Edge {
        field: Field::Left,
        key: "left",
        label: "Left pins",
        rows: 5,
        placeholder: "IN1, IN2",
    },
];

struct Check {
    spec: Spec,
    count: usize,
    name_error: String,
    count_error: String,
    errors: [String; 4],
}

fn clip(name: &str) -> String {
    if name.chars().count() > 24 {
        format!("{}…", name.chars().take(24).collect::<String>())
    } else {
        name.to_owned()
    }
}

fn edge_error(pins: &[&str], uses: &HashMap<String, usize>) -> String {
    if let Some(long) = pins.iter().find(|pin| pin.chars().count() > MAX_NAME) {
        return format!(
            "Pin names can have at most {MAX_NAME} characters ({}).",
            clip(long)
        );
    }
    // Preserve first occurrence order and the last spelling on this edge.
    let mut positions = HashMap::new();
    let mut repeated = Vec::new();
    for pin in pins {
        let key = pin.to_lowercase();
        if uses[&key] > 1 {
            let position = positions.entry(key).or_insert_with(|| {
                repeated.push(String::new());
                repeated.len() - 1
            });
            repeated[*position] = clip(pin);
        }
    }
    if repeated.is_empty() {
        String::new()
    } else {
        format!(
            "Use unique pin names. Check {} for duplicates, ignoring case.",
            repeated.join(", ")
        )
    }
}

impl Spec {
    fn edges(&self) -> [&str; 4] {
        [&self.top, &self.right, &self.bottom, &self.left]
    }

    fn check(&self) -> Check {
        let name = self.name.trim();
        let name_error = if name.is_empty() {
            "Enter a block name.".to_owned()
        } else if name.chars().count() > MAX_NAME {
            format!("The block name can have at most {MAX_NAME} characters.")
        } else {
            String::new()
        };
        let lists = self.edges().map(|text| {
            text.split([',', '\r', '\n'])
                .map(str::trim)
                .filter(|pin| !pin.is_empty())
                .collect::<Vec<_>>()
        });
        let mut uses = HashMap::new();
        for pin in lists.iter().flatten() {
            *uses.entry(pin.to_lowercase()).or_default() += 1;
        }
        let count = lists.iter().map(Vec::len).sum();
        let count_error = match count {
            0 => "Add at least one pin name to an edge.".to_owned(),
            1..=MAX_PINS => String::new(),
            _ => format!("A block can have at most {MAX_PINS} pins. This one has {count}."),
        };
        Check {
            spec: Self {
                name: name.to_owned(),
                top: lists[0].join("\n"),
                right: lists[1].join("\n"),
                bottom: lists[2].join("\n"),
                left: lists[3].join("\n"),
            },
            count,
            name_error,
            count_error,
            errors: lists.each_ref().map(|pins| edge_error(pins, &uses)),
        }
    }
}

impl Check {
    fn valid(&self) -> bool {
        self.name_error.is_empty()
            && self.count_error.is_empty()
            && self.errors.iter().all(String::is_empty)
    }

    fn plural(&self) -> String {
        format!(
            "{} pin{}",
            self.count,
            if self.count == 1 { "" } else { "s" }
        )
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Step {
    Pins,
    Checking,
    Symbol,
}

struct Preview {
    spec: Spec,
    error: String,
}

struct Wizard {
    fields: Spec,
    check: Check,
    step: Step,
    attempted: bool,
    editing: Option<Kind>,
    preview: Option<Preview>,
    revision: usize,
}

type Sender = Callback<BlockCommand>;

impl Wizard {
    fn new(snapshot: &Snapshot) -> Self {
        let fields = snapshot.editing.as_ref().map_or_else(
            || Spec {
                name: snapshot.initial_name.clone(),
                ..Spec::default()
            },
            |edit| edit.spec.clone(),
        );
        Self {
            check: fields.check(),
            fields,
            step: if snapshot.editing.is_some() {
                Step::Symbol
            } else {
                Step::Pins
            },
            attempted: false,
            editing: snapshot.editing.as_ref().map(|edit| edit.kind),
            preview: None,
            revision: 0,
        }
    }

    fn current(&self) -> Option<&Preview> {
        self.preview
            .as_ref()
            .filter(|preview| preview.spec == self.check.spec)
    }

    fn ready(&self) -> bool {
        self.check.valid() && self.current().is_some_and(|p| p.error.is_empty())
    }

    fn sync_dialog(&self, send: Sender) {
        let (label, disabled, action) = match self.step {
            Step::Pins => ("OK", false, Some(Action::Skip)),
            Step::Checking => ("Checking…", true, Some(Action::Skip)),
            Step::Symbol if self.editing.is_some() => ("Apply", !self.ready(), None),
            Step::Symbol => ("Place", !self.ready(), Some(Action::Back)),
        };
        send.call(BlockCommand::Dialog {
            label,
            disabled,
            action,
        });
    }

    fn refresh(&mut self, send: Sender) {
        self.revision += 1;
        if self.check.valid()
            && (self.step == Step::Checking
                || (self.step == Step::Symbol && self.current().is_none()))
        {
            send.call(BlockCommand::Preview {
                revision: self.revision,
                spec: self.check.spec.clone(),
                immediate: self.step == Step::Checking,
            });
        } else {
            send.call(BlockCommand::Cancel {
                clear: self.preview.is_none(),
            });
        }
    }

    fn edit(&mut self, field: Field, value: String, send: Sender) {
        *field.value(&mut self.fields) = value;
        let check = self.fields.check();
        let changed = check.spec != self.check.spec;
        self.check = check;
        if self.step == Step::Checking {
            self.step = Step::Pins;
        }
        if changed || self.step != Step::Symbol || self.current().is_some() {
            self.refresh(send);
        }
        self.sync_dialog(send);
    }

    fn handle(&mut self, snapshot: &Snapshot, send: Sender) {
        match &snapshot.event {
            None => self.refresh(send),
            Some(BlockEvent::Submit) if self.step == Step::Pins => {
                self.attempted = true;
                if self.check.valid() {
                    self.step = Step::Checking;
                    self.refresh(send);
                }
            }
            Some(BlockEvent::Submit) if self.step == Step::Symbol && self.ready() => {
                send.call(BlockCommand::Place {
                    spec: self.check.spec.clone(),
                });
            }
            Some(BlockEvent::Back) => {
                self.step = Step::Pins;
                self.refresh(send);
            }
            Some(BlockEvent::Skip) => {
                self.attempted = false;
                self.fields = Spec {
                    name: snapshot.initial_name.clone(),
                    ..Spec::default()
                };
                self.check = self.fields.check();
                self.step = Step::Symbol;
                self.preview = None;
                self.refresh(send);
            }
            Some(BlockEvent::Response { revision, error }) if *revision == self.revision => {
                if self.step == Step::Checking && !error.is_empty() {
                    self.step = Step::Pins;
                } else {
                    self.preview = Some(Preview {
                        spec: self.check.spec.clone(),
                        error: error.clone(),
                    });
                    self.step = Step::Symbol;
                }
            }
            _ => {}
        }
        self.sync_dialog(send);
    }
}

fn focus(event: MountedEvent) {
    spawn(async move {
        let _ = event.set_focus(true).await;
    });
}

fn render(snapshot: &Snapshot, send: Sender) -> Element {
    let source = use_context::<Signal<Snapshot>>();
    let mut wizard = use_signal(|| Wizard::new(snapshot));
    use_effect(use_reactive((&snapshot.sequence,), move |_| {
        wizard.write().handle(&source.peek(), send);
    }));
    let state = wizard.read();
    let symbol = state.step == Step::Symbol;
    let editing = state.editing.is_some();
    let id = &snapshot.id;
    let title = if editing {
        "Move pins by name or rename them in place"
    } else if symbol {
        "Edit the block symbol"
    } else {
        "Name the block and its pins"
    };
    let edit = use_callback(move |(field, value)| wizard.write().edit(field, value, send));
    rsx! {
        if !editing {
            ol {
                class: "block-wizard-steps",
                aria_label: "Wizard steps",
                li {
                    aria_current: (!symbol).then_some("step"),
                    "1. Pins"
                }
                li {
                    aria_current: symbol.then_some("step"),
                    "2. Symbol"
                }
            }
        }
        for page in [symbol] {
            h3 {
                key: "{page}",
                tabindex: "-1",
                class: "block-wizard-title",
                onmounted: move |event| if page && !editing { focus(event); },
                "{title}"
            }
        }
        div {
            class: if symbol { "block-wizard-layout block-wizard-editor" } else { "block-wizard-layout" },
            aria_busy: (state.step == Step::Checking).then_some("true"),
            for (index, edge) in EDGES.iter().enumerate() {
                {edge_field(id, edge, state.fields.edges()[index], &state.check.errors[index], edit)}
            }
            div {
                class: "block-wizard-center",
                if symbol {
                    {name_field(id, &state, editing, edit)}
                    {preview(&state)}
                } else {
                    div {
                        class: "block-wizard-outline",
                        {name_field(id, &state, true, edit)}
                    }
                }
            }
        }
        p {
            id: "{id}-hint",
            class: "block-wizard-hint",
            if let Some(kind) = state.editing {
                if kind == Kind::Macro {
                    "Keep one pin per source terminal. "
                } else {
                    "Disconnect a pin on both sheets before removing it. "
                }
            }
            "Separate pin names with commas or new lines. Wrap text in paired tildes, like "
            code { "~Q~" }
            ", to draw an overbar. Edges may be left empty. Ctrl+Enter confirms from a pin list."
        }
        if !symbol {
            {count_note(&state)}
        }
    }
}

type Edit = Callback<(Field, String)>;

fn edge_field(id: &str, edge: &Edge, value: &str, problem: &str, edit: Edit) -> Element {
    let field = edge.field;
    let problem_id = format!("{id}-{}-problem", edge.key);
    let invalid = !problem.is_empty();
    let described_by = if invalid {
        format!("{id}-hint {problem_id}")
    } else {
        format!("{id}-hint")
    };
    rsx! {
        label {
            class: "block-wizard-edge block-wizard-{edge.key}",
            span { "{edge.label}" }
            textarea {
                aria_label: "{edge.label}",
                rows: "{edge.rows}",
                value: "{value}",
                spellcheck: "false",
                autocomplete: "off",
                placeholder: "{edge.placeholder}",
                aria_invalid: invalid.then_some("true"),
                aria_describedby: "{described_by}",
                oninput: move |event| edit.call((field, event.value())),
            }
            if invalid {
                span {
                    id: "{problem_id}",
                    class: "block-wizard-problem",
                    "{problem}"
                }
            }
        }
    }
}

fn name_field(id: &str, state: &Wizard, autofocus: bool, edit: Edit) -> Element {
    let invalid = !state.check.name_error.is_empty();
    rsx! {
        label {
            class: "block-wizard-name",
            span { "Block name" }
            input {
                aria_label: "Block name",
                value: "{state.fields.name}",
                spellcheck: "false",
                autocomplete: "off",
                aria_invalid: invalid.then_some("true"),
                aria_describedby: invalid.then(|| format!("{id}-name-problem")),
                onmounted: move |event| if autofocus { focus(event); },
                oninput: move |event| edit.call((Field::Name, event.value())),
            }
            if invalid {
                span {
                    id: "{id}-name-problem",
                    class: "block-wizard-problem",
                    "{state.check.name_error}"
                }
            }
        }
    }
}

fn count_note(state: &Wizard) -> Element {
    let check = &state.check;
    if (state.attempted || check.count > MAX_PINS) && !check.count_error.is_empty() {
        return rsx! {
            p {
                class: "block-wizard-problem",
                role: "alert",
                "{check.count_error}"
            }
        };
    }
    rsx! {
        p {
            class: "block-wizard-hint",
            role: "status",
            if state.step == Step::Checking {
                "Checking the block…"
            } else {
                {check.plural()}
            }
        }
    }
}

fn preview(state: &Wizard) -> Element {
    let check = &state.check;
    let current = state.current();
    let pending = check.valid() && current.is_none();
    let error = current.map_or("", |p| p.error.as_str());
    let problem = check.count > MAX_PINS || (check.valid() && !error.is_empty());
    let status = if check.count > MAX_PINS {
        check.count_error.clone()
    } else if check.count == 0 {
        "Add pin names to an edge to preview the block.".to_owned()
    } else if !check.valid() {
        "Fix the problems to update the preview.".to_owned()
    } else if pending {
        "Updating preview…".to_owned()
    } else if error.is_empty() {
        check.plural()
    } else {
        error.to_owned()
    };
    rsx! {
        figure {
            class: "block-wizard-preview",
            aria_label: "Block symbol preview",
            aria_busy: pending.to_string(),
            if state.preview.as_ref().is_some_and(|p| p.error.is_empty()) {
                div {
                    class: if current.is_some() { "model-symbol-preview" } else { "model-symbol-preview block-wizard-stale" },
                    "data-rsx-slot": "preview",
                }
            } else {
                div {
                    class: "block-wizard-placeholder",
                    aria_hidden: "true",
                }
            }
            figcaption {
                class: if problem { "block-wizard-problem" } else { "block-wizard-hint" },
                role: if problem && state.editing.is_some() { "alert" } else { "status" },
                "{status}"
            }
        }
    }
}
