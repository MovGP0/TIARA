use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(MacroProperties, Snapshot, PropertiesCommand, render);

#[derive(Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Storage {
    Linked,
    Embedded,
    Unresolved,
    Schematic,
    Block,
    Vhdl,
    Verilog,
}

impl Storage {
    const fn title(self) -> &'static str {
        match self {
            Self::Linked => "Linked SPICE file",
            Self::Embedded => "Embedded SPICE model",
            Self::Unresolved => "Unresolved source",
            Self::Schematic => "Embedded schematic",
            Self::Block => "Schematic block",
            Self::Vhdl => "Embedded VHDL",
            Self::Verilog => "Embedded Verilog",
        }
    }

    const fn language(self) -> Option<&'static str> {
        match self {
            Self::Vhdl => Some("VHDL"),
            Self::Verilog => Some("Verilog"),
            _ => None,
        }
    }

    const fn spice(self) -> bool {
        matches!(self, Self::Linked | Self::Embedded)
    }
}

#[derive(Deserialize)]
struct Shape {
    device: String,
    library: Option<String>,
}

#[derive(Deserialize)]
struct Preview {
    label: String,
    pins: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    token: String,
    storage: Storage,
    original: String,
    name: String,
    label: String,
    source: String,
    defaults: String,
    parameters: String,
    shape: String,
    shapes: Vec<Shape>,
    has_spice: bool,
    value: String,
    revision: usize,
    preview: Option<Preview>,
    failure: String,
    error: String,
}

#[derive(Serialize)]
struct Spec {
    token: String,
    name: String,
    label: String,
    parameters: String,
    embed: bool,
    device: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    library: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    vhdl: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    verilog: Option<String>,
}

#[derive(Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
enum PropertiesCommand {
    Fields {
        spec: Spec,
        revision: usize,
        initial: bool,
        error: String,
        invalid_source: bool,
        editable: bool,
    },
    Diagnostic {
        line: usize,
        start: usize,
        end: usize,
    },
}

struct Fields {
    name: String,
    prefix: String,
    symbol: Option<usize>,
    embed: bool,
    edited: bool,
}

impl Fields {
    fn prefix(&self) -> &str {
        match self.prefix.trim() {
            "" => "U",
            prefix => prefix,
        }
    }

    fn invalid_prefix(&self) -> bool {
        let prefix = self.prefix();
        prefix.len() > 128 || !prefix.bytes().all(|c| c.is_ascii_alphabetic())
    }

    fn problem(&self, view: &Snapshot) -> String {
        if self.name.trim().is_empty() {
            return "Enter a macro name.".to_owned();
        }
        if self.invalid_prefix() {
            return "Use up to 128 letters A–Z for the default prefix.".to_owned();
        }
        if let Some(language) = view.storage.language()
            && view.value.trim().is_empty()
        {
            return format!("Enter the {language} source.");
        }
        String::new()
    }

    fn command(&self, view: &Snapshot) -> PropertiesCommand {
        let shape = self.symbol.and_then(|index| view.shapes.get(index));
        let hdl = view.storage.language().is_some();
        let spec = Spec {
            token: view.token.clone(),
            name: self.name.trim().to_owned(),
            label: self.prefix().to_owned(),
            parameters: if hdl {
                view.parameters.clone()
            } else {
                view.value.clone()
            },
            embed: self.embed,
            device: shape.map(|s| s.device.clone()),
            library: shape.and_then(|s| s.library.clone()),
            vhdl: (view.storage == Storage::Vhdl).then(|| view.value.clone()),
            verilog: (view.storage == Storage::Verilog).then(|| view.value.clone()),
        };
        PropertiesCommand::Fields {
            spec,
            revision: view.revision,
            initial: !self.edited && view.revision == 0,
            error: self.problem(view),
            invalid_source: hdl && view.value.trim().is_empty(),
            editable: view.storage.spice() && !view.defaults.trim().is_empty(),
        }
    }
}

enum Change {
    Name(String),
    Prefix(String),
    Symbol(Option<usize>),
    Embed(bool),
}

fn render(view: &Snapshot, send: Callback<PropertiesCommand>) -> Element {
    let source = use_context::<Signal<Snapshot>>();
    let mut fields = use_signal(|| Fields {
        name: view.name.clone(),
        prefix: view.label.clone(),
        symbol: None,
        embed: false,
        edited: false,
    });
    // Browser editors own their selection and send a revision on each text change.
    // Preview responses must never start another preview.
    use_effect(use_reactive((&view.revision,), move |_| {
        send.call(fields.peek().command(&source.peek()));
    }));
    let edit = use_callback(move |change| {
        let mut next = fields.write();
        next.edited = true;
        match change {
            Change::Name(value) => next.name = value,
            Change::Prefix(value) => next.prefix = value,
            Change::Symbol(index) => next.symbol = index,
            Change::Embed(value) => next.embed = value,
        }
        let command = next.command(&source.peek());
        drop(next);
        send.call(command);
    });
    let current = fields.read();
    rsx! {
        div {
            class: "macro-wizard-split",
            div {
                class: "macro-wizard-page",
                h3 {
                    class: "macro-wizard-title",
                    "{view.original} · {view.storage.title()}"
                }
                if view.storage.language().is_none() && !view.source.is_empty() {
                    p { class: "macro-wizard-hint", "{view.source}" }
                }
                if view.storage == Storage::Linked {
                    label {
                        class: "macro-wizard-check",
                        input {
                            r#type: "checkbox",
                            checked: current.embed,
                            onchange: move |event| edit.call(Change::Embed(event.checked())),
                        }
                        "Embed a copy and remove the file link"
                    }
                }
                {identity(view, &current, edit)}
                if let Some(language) = view.storage.language() {
                    {hdl_editor(view, language, send)}
                } else if view.storage.spice() || !view.defaults.is_empty() || !view.parameters.is_empty() {
                    {parameters(view)}
                }
                if view.has_spice {
                    details {
                        class: "macro-wizard-excerpt",
                        summary { "SPICE source" }
                        div { "data-rsx-slot": "spice" }
                    }
                }
            }
            {preview(view, &current)}
        }
    }
}

fn identity(view: &Snapshot, fields: &Fields, edit: Callback<Change>) -> Element {
    let selected = fields
        .symbol
        .map_or_else(|| "-1".to_owned(), |index| index.to_string());
    rsx! {
        label {
            class: "dialog-field",
            "Macro name"
            input {
                aria_label: "Macro name",
                value: "{fields.name}",
                spellcheck: "false",
                aria_invalid: fields.name.trim().is_empty().to_string(),
                onmounted: move |event| async move {
                    let _ = event.set_focus(true).await;
                },
                oninput: move |event| edit.call(Change::Name(event.value())),
            }
        }
        label {
            class: "dialog-field",
            "Default prefix"
            input {
                value: "{fields.prefix}",
                placeholder: "U",
                spellcheck: "false",
                aria_invalid: fields.invalid_prefix().to_string(),
                oninput: move |event| edit.call(Change::Prefix(event.value())),
            }
        }
        p {
            class: "macro-wizard-hint",
            "The prefix applies to future placements. This instance keeps {view.original}."
        }
        label {
            class: "dialog-field",
            "Symbol"
            select {
                aria_label: "Symbol",
                disabled: view.shapes.is_empty(),
                value: "{selected}",
                onchange: move |event| edit.call(Change::Symbol(event.value().parse().ok())),
                option {
                    value: "-1",
                    selected: fields.symbol.is_none(),
                    "{view.shape} (current)"
                }
                for (index, shape) in view.shapes.iter().enumerate() {
                    option {
                        value: "{index}",
                        selected: fields.symbol == Some(index),
                        if let Some(library) = shape.library.as_deref().filter(|s| !s.is_empty()) {
                            "{library} / "
                        }
                        if shape.device.is_empty() { "Automatic" } else { "{shape.device}" }
                    }
                }
            }
        }
    }
}

fn diagnostic(message: &str, source: &str) -> Option<(usize, usize, usize, usize)> {
    ["VHDL line ", "Verilog line "].iter().find_map(|prefix| {
        let (_, text) = message.split_once(prefix)?;
        let (line, text) = text.split_once(", column ")?;
        let (column, _) = text.split_once(':')?;
        let line = line.parse::<usize>().ok()?;
        let column = column.parse::<usize>().ok()?;
        // HDL diagnostics count Unicode scalars, textarea selections count UTF-16 units.
        let mut rows = source.split_inclusive('\n');
        let mut start = rows
            .by_ref()
            .take(line.checked_sub(1)?)
            .map(|row| row.encode_utf16().count())
            .sum::<usize>();
        let mut chars = rows
            .next()
            .unwrap_or_default()
            .trim_end_matches('\n')
            .chars();
        start += chars
            .by_ref()
            .take(column.checked_sub(1)?)
            .map(char::len_utf16)
            .sum::<usize>();
        let end = start + chars.next().map_or(0, char::len_utf16);
        Some((line, column, start, end))
    })
}

fn hdl_editor(view: &Snapshot, language: &str, send: Callback<PropertiesCommand>) -> Element {
    let message = if view.error.is_empty() {
        &view.failure
    } else {
        &view.error
    };
    rsx! {
        label {
            class: "macro-wizard-stack",
            "{language} source"
            span { "data-rsx-slot": "hdl" }
        }
        if let Some((line, column, start, end)) = diagnostic(message, &view.value) {
            button {
                r#type: "button",
                onclick: move |_| send.call(PropertiesCommand::Diagnostic { line, start, end }),
                "Go to line {line}, column {column}"
            }
        }
        p {
            class: "macro-wizard-hint",
            "Keep the "
            if view.storage == Storage::Vhdl { "entity" } else { "module" }
            " name, port names, directions, vector ranges and order."
            if view.storage == Storage::Verilog { " Verilog names are case-sensitive." }
            " Apply updates only this instance. Run Digital Timing Analysis to see the new waveforms."
        }
    }
}

fn parameters(view: &Snapshot) -> Element {
    rsx! {
        label {
            class: "macro-wizard-stack",
            "SPICE defaults"
            span { "data-rsx-slot": "defaults" }
        }
        label {
            class: "macro-wizard-stack",
            "Parameter overrides"
            span { "data-rsx-slot": "parameters" }
        }
        if view.storage.spice() && !view.defaults.trim().is_empty() {
            p {
                class: "macro-wizard-hint",
                "Enter assignments such as GAIN=2 for this instance. Clear them to use the source defaults."
            }
        }
    }
}

fn preview(view: &Snapshot, fields: &Fields) -> Element {
    let unavailable = !fields.problem(view).is_empty() || !view.failure.is_empty();
    let pending = !unavailable && view.preview.is_none();
    rsx! {
        aside {
            class: "macro-wizard-preview",
            aria_label: "Macro symbol preview",
            aria_busy: pending.to_string(),
            if view.preview.is_some() {
                div {
                    class: "model-symbol-preview",
                    "data-rsx-slot": "preview",
                }
            } else {
                div { class: "macro-wizard-placeholder" }
            }
            p {
                class: "macro-wizard-hint",
                role: "status",
                if unavailable {
                    "Preview unavailable"
                } else if let Some(data) = &view.preview {
                    "{data.label} · {fields.name.trim()} · {data.pins} pins"
                } else if let Some(language) = view.storage.language() {
                    "Checking {language}…"
                } else {
                    "Updating preview…"
                }
            }
        }
    }
}
