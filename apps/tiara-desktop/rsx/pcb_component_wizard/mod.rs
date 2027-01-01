//! PCB-only macro creation. The native adapter owns the picker rows and async replies.
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

mod picker;

crate::instrument_view!(PcbComponentWizard, Snapshot, WizardMessage, render);

#[derive(Deserialize)]
struct Library {
    name: String,
    format: Option<String>,
    revision: u64,
    count: u64,
}

impl Library {
    fn ddb(&self) -> bool {
        self.format.as_deref() == Some("ddb")
    }

    fn group(&self) -> bool {
        matches!(self.format.as_deref(), None | Some("" | "kicad_sym"))
    }
}

#[derive(Deserialize)]
struct Field {
    name: String,
    value: String,
}

#[derive(Deserialize)]
struct Pin {
    name: String,
    number: String,
}

#[derive(Deserialize)]
struct Symbol {
    fields: Vec<Field>,
    pins: Vec<Pin>,
}

impl Symbol {
    fn issue(&self) -> Option<String> {
        if let Some(field) = self.fields.iter().find(|f| f.name == "TINA Preview")
            && !field.value.is_empty()
        {
            return Some(format!("{} Choose a fully displayable shape.", field.value));
        }
        if self.pins.is_empty() {
            return Some("This shape has no contacts.".into());
        }
        let mut names = HashSet::new();
        for pin in &self.pins {
            let name = pin.name.to_lowercase();
            if name.is_empty() || !printable(&name) || !names.insert(name) {
                return Some("Every contact needs a distinct, nonempty ASCII name.".into());
            }
        }
        None
    }
}

fn printable(name: &str) -> bool {
    name.trim() == name && name.bytes().all(|b| (b' '..=b'~').contains(&b))
}

fn invalid(name: &str) -> bool {
    !printable(name)
        || name.len() > 128
        || name.starts_with(['!', '$'])
        || name.ends_with('.')
        || name.contains(|ch: char| r#"[],;%/\:*?"<>|"#.contains(ch))
}

#[derive(Deserialize)]
struct Comparison {
    library: String,
    name: String,
    check: Check,
}

#[derive(Deserialize)]
struct Check {
    pin_numbers: usize,
    copper_numbers: usize,
    missing: Vec<String>,
    extra: Vec<String>,
    ambiguous: Vec<String>,
    mapping: Option<Vec<serde::de::IgnoredAny>>,
}

impl Comparison {
    fn matched(&self) -> bool {
        self.check
            .mapping
            .as_ref()
            .is_some_and(|pins| !pins.is_empty())
    }

    fn message(&self) -> Element {
        let c = &self.check;
        if self.matched() {
            return rsx! {
                div {
                    role: "status",
                    class: "pcw-match",
                    strong { "Pin and pad numbers match" }
                    div { "{self.library}:{self.name}" }
                    small { "{c.pin_numbers} pin numbers · {c.copper_numbers} copper pad numbers" }
                }
            };
        }
        rsx! {
            p {
                role: "alert",
                "No complete pin mapping."
                for (title, items) in [("Missing pads", &c.missing), ("Extra pads", &c.extra), ("Ambiguous pins", &c.ambiguous)] {
                    if !items.is_empty() {
                        {format!(" {title}: {}.", items.join(", "))}
                    }
                }
            }
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    #[serde(default)]
    shapes: picker::Results,
    #[serde(default)]
    footprints: picker::Results,
    #[serde(default)]
    imports: u64,
    libraries: Option<Vec<Library>>,
    imported: Option<u64>,
    refresh_failed: bool,
    previous_revision: Option<u64>,
    shape: Option<u64>,
    symbol: Option<Symbol>,
    shape_error: String,
    footprint: Option<u64>,
    comparison: Option<Comparison>,
    match_error: String,
}

#[derive(Default)]
struct Draft {
    name: String,
    destination: String,
    new_group: String,
    source: String,
    assign: bool,
    append_registry: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SaveRequest {
    name: String,
    group: String,
    shape: u64,
    append_registry: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    footprint: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    revision: Option<u64>,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all_fields = "camelCase")]
enum WizardMessage {
    SearchQuery {
        picker: picker::Kind,
        query: String,
        offset: usize,
        reset: bool,
    },
    ChooseEvent {
        picker: picker::Kind,
        id: Option<u64>,
    },
    ImportCommand,
    ImportedEvent {
        reset_shape: bool,
        error: String,
    },
    ClearErrorEvent,
    ClearShapeEvent,
    ClearFootprintEvent,
    DialogEvent {
        library: Option<String>,
        revision: Option<u64>,
        request: Option<SaveRequest>,
        compare: Option<(u64, u64)>,
    },
}

struct Form<'a> {
    snapshot: &'a Snapshot,
    draft: &'a Draft,
    library: Option<&'a Library>,
    existing: Option<&'a Library>,
    group: &'a str,
    name_error: Option<&'static str>,
    issue: Option<String>,
}

impl Snapshot {
    fn items(&self) -> &[Library] {
        self.libraries.as_deref().unwrap_or_default()
    }

    fn form<'a>(&'a self, draft: &'a Draft) -> Form<'a> {
        let items = self.items();
        let mut sources = items.iter().filter(|item| item.ddb());
        let library = sources
            .clone()
            .find(|item| item.name == draft.source)
            .or_else(|| sources.next());
        let existing = items
            .iter()
            .find(|item| item.group() && item.name == draft.destination);
        let group = existing.map_or(draft.new_group.as_str(), |item| item.name.as_str());
        let name_error = if invalid(&draft.name) || invalid(group) {
            Some(
                "Use printable ASCII names without outer spaces, path or registry separators, a leading ! or $, or a final period.",
            )
        } else if existing.is_none()
            && items
                .iter()
                .any(|item| item.name.eq_ignore_ascii_case(group))
        {
            Some("This group already exists. Select it from the list or use a different name.")
        } else {
            None
        };
        Form {
            snapshot: self,
            draft,
            library,
            existing,
            group,
            name_error,
            issue: self.symbol.as_ref().and_then(Symbol::issue),
        }
    }

    fn imported(&self, id: u64, draft: &mut Draft) -> WizardMessage {
        let items = self.items();
        let added = items
            .iter()
            .find(|item| id >= item.revision && id - item.revision < item.count);
        let ddb = added.filter(|item| item.ddb());
        let reset_shape = ddb.is_some()
            || !items
                .iter()
                .any(|item| Some(item.revision) == self.previous_revision);
        if reset_shape {
            draft.source = ddb.map_or_else(String::new, |item| item.name.clone());
        }
        let error = if added.is_some() && ddb.is_none() {
            "For shape selection, import a DDB symbol library."
        } else {
            ""
        };
        WizardMessage::ImportedEvent {
            reset_shape,
            error: error.into(),
        }
    }
}

impl Form<'_> {
    const fn supported(&self) -> bool {
        self.snapshot.symbol.is_some() && self.issue.is_none()
    }

    fn request(&self) -> Option<SaveRequest> {
        let draft = self.draft;
        if !self.supported()
            || draft.name.is_empty()
            || self.group.is_empty()
            || self.name_error.is_some()
        {
            return None;
        }
        let footprint = if draft.assign {
            self.snapshot.comparison.as_ref().filter(|c| c.matched())?;
            Some(self.snapshot.footprint?)
        } else {
            None
        };
        Some(SaveRequest {
            shape: self.snapshot.shape?,
            footprint,
            name: draft.name.clone(),
            group: self.group.into(),
            revision: self.existing.map(|item| item.revision),
            append_registry: draft.append_registry,
        })
    }

    fn dialog(&self) -> WizardMessage {
        let compare = if self.supported() && self.draft.assign {
            self.snapshot.shape.zip(self.snapshot.footprint)
        } else {
            None
        };
        WizardMessage::DialogEvent {
            library: self.library.map(|item| item.name.clone()),
            revision: self.library.map(|item| item.revision),
            request: self.request(),
            compare,
        }
    }
}

#[derive(Clone, Copy)]
struct Editor {
    draft: Signal<Draft>,
    send: Callback<WizardMessage>,
}

fn render(snapshot: &Snapshot, send: Callback<WizardMessage>) -> Element {
    let mut draft = use_signal(Draft::default);
    let state = use_context::<Signal<Snapshot>>();
    use_effect(move || {
        let snapshot = state.read();
        if snapshot.refresh_failed && !draft.peek().destination.is_empty() {
            draft.write().destination.clear();
        }
        if let Some(id) = snapshot.imported {
            send.call(snapshot.imported(id, &mut draft.write()));
        } else {
            send.call(snapshot.form(&draft.read()).dialog());
        }
    });
    let editor = Editor { draft, send };
    let values = draft.read();
    let form = snapshot.form(&values);
    rsx! {
        {names(&form, editor)}
        {shape(&form, editor)}
        {footprint(&form, editor)}
        label {
            class: "pcw-registry",
            input {
                r#type: "checkbox",
                checked: values.append_registry,
                onchange: move |event| {
                    draft.write().append_registry = event.checked();
                    send.call(WizardMessage::ClearErrorEvent);
                },
            }
            " Add to existing registry"
        }
        p {
            if values.append_registry {
                "After choosing a new .tsm file, select the .tcr registry to update."
            } else {
                "Save creates a new .tsm macro and a matching .tcr registry in the same folder."
            }
        }
    }
}

fn focus(event: MountedEvent) {
    spawn(async move {
        let _ = event.set_focus(true).await;
    });
}

fn names(form: &Form<'_>, Editor { mut draft, send }: Editor) -> Element {
    let values = form.draft;
    rsx! {
        div {
            class: "pcw-grid",
            label {
                "Component name"
                input {
                    maxlength: "128",
                    value: "{values.name}",
                    onmounted: focus,
                    oninput: move |event| {
                        draft.write().name = event.value();
                        send.call(WizardMessage::ClearErrorEvent);
                    },
                }
            }
            div {
                class: "pcw-group",
                label {
                    "Group"
                    select {
                        value: "{values.destination}",
                        onchange: move |event| {
                            draft.write().destination = event.value();
                            send.call(WizardMessage::ClearErrorEvent);
                        },
                        option { value: "", "New group" }
                        for item in form.snapshot.items().iter().filter(|item| item.group()) {
                            option {
                                key: "{item.name}",
                                value: "{item.name}",
                                "{item.name}"
                            }
                        }
                    }
                }
                if form.existing.is_none() {
                    label {
                        "New group name"
                        input {
                            value: "{values.new_group}",
                            maxlength: "128",
                            oninput: move |event| {
                                draft.write().new_group = event.value();
                                send.call(WizardMessage::ClearErrorEvent);
                            },
                        }
                    }
                }
            }
        }
        if let Some(message) = form.name_error {
            p { role: "alert", "{message}" }
        }
    }
}

fn shape(form: &Form<'_>, Editor { mut draft, send }: Editor) -> Element {
    let loaded = form.snapshot.libraries.is_some();
    let source = form.library.map_or("", |item| item.name.as_str());
    rsx! {
        fieldset {
            legend { "Shape" }
            div {
                class: "pcw-grid",
                div {
                    div {
                        class: "pcw-row",
                        select {
                            aria_label: "DDB library",
                            value: "{source}",
                            disabled: form.library.is_none(),
                            onchange: move |event| {
                                draft.write().source = event.value();
                                send.call(WizardMessage::ClearShapeEvent);
                            },
                            if form.library.is_none() {
                                option {
                                    value: "",
                                    if loaded { "No DDB library" } else { "Loading…" }
                                }
                            }
                            for item in form.snapshot.items().iter().filter(|item| item.ddb()) {
                                option {
                                    key: "{item.name}",
                                    value: "{item.name}",
                                    "{item.name}"
                                }
                            }
                        }
                        button {
                            r#type: "button",
                            disabled: !loaded,
                            onclick: move |_| send.call(WizardMessage::ImportCommand),
                            "Import DDB…"
                        }
                    }
                    for library in form.library.into_iter() {
                        picker::Picker {
                            key: "{library.revision}",
                            kind: picker::Kind::Shape,
                            send,
                        }
                    }
                    if loaded && form.library.is_none() {
                        p { "Import a .ddb file to choose a shape." }
                    }
                }
                {preview(form)}
            }
            p { "Terminal numbers follow DDB drawing order. Verify physical pad numbering and orientation." }
        }
    }
}

fn preview(form: &Form<'_>) -> Element {
    let snapshot = form.snapshot;
    rsx! {
        div {
            class: "pcw-preview",
            if !snapshot.shape_error.is_empty() {
                p { role: "alert", "{snapshot.shape_error}" }
            } else if let Some(symbol) = &snapshot.symbol {
                div { "data-rsx-slot": "preview" }
                div {
                    class: "pcw-pins",
                    role: "list",
                    aria_label: "Contacts",
                    for pin in &symbol.pins {
                        span {
                            role: "listitem",
                            b { "{pin.number}" }
                            " {pin.name}"
                        }
                    }
                }
                if let Some(issue) = &form.issue {
                    p { role: "alert", "{issue}" }
                }
            } else if snapshot.shape.is_some() {
                p { "Loading shape…" }
            } else {
                p { "Select a shape with ordinary, on-grid contacts and distinct ASCII pin names." }
            }
        }
    }
}

fn footprint(form: &Form<'_>, Editor { mut draft, send }: Editor) -> Element {
    let snapshot = form.snapshot;
    rsx! {
        fieldset {
            legend {
                label {
                    input {
                        r#type: "checkbox",
                        checked: form.draft.assign,
                        onchange: move |event| {
                            draft.write().assign = event.checked();
                            send.call(WizardMessage::ClearFootprintEvent);
                        },
                    }
                    " Assign a footprint in TIARA only"
                }
            }
            if form.draft.assign {
                div {
                    class: "pcw-grid",
                    for generation in [snapshot.imports] {
                        picker::Picker {
                            key: "{generation}",
                            kind: picker::Kind::Footprint,
                            send,
                        }
                    }
                    div {
                        button {
                            r#type: "button",
                            onclick: move |_| send.call(WizardMessage::ImportCommand),
                            "Import footprint…"
                        }
                        if !snapshot.match_error.is_empty() {
                            p { role: "alert", "{snapshot.match_error}" }
                        } else if let Some(comparison) = &snapshot.comparison {
                            {comparison.message()}
                        } else if !form.supported() {
                            p { "Choose a supported shape first." }
                        } else if snapshot.footprint.is_some() {
                            p { "Checking pad numbers…" }
                        } else {
                            p { "Select a session footprint to check its pad numbers." }
                        }
                    }
                }
            }
            p { "The native .tsm keeps the original DDB shape. Only the local library copy stores the footprint link." }
        }
    }
}
