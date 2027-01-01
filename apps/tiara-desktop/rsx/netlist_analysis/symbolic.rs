use crate::instruments::units::reading;
use dioxus::prelude::*;
use js_sys::Number;
use serde::{Deserialize, Serialize};

crate::instrument_view!(SymbolicAnalysis, Snapshot, SymbolicCommand, render);

#[derive(Deserialize)]
struct Snapshot {
    data: Report,
    id: String,
    busy: bool,
    error: String,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
enum Kind {
    DcSymbolicResult,
    DcSemiSymbolicResult,
    AcSymbolicResult,
    AcSemiSymbolicResult,
    AcTransfer,
    AcSemiSymbolicTransfer,
    PolesAndZeros,
    SemiSymbolicTransient,
}

impl Kind {
    const fn title(self) -> &'static str {
        match self {
            Self::DcSymbolicResult => "DC Result",
            Self::DcSemiSymbolicResult => "Semi-symbolic DC Result",
            Self::AcSymbolicResult => "AC Result",
            Self::AcSemiSymbolicResult => "Semi-symbolic AC Result",
            Self::AcTransfer => "AC transfer",
            Self::AcSemiSymbolicTransfer => "Semi-symbolic AC transfer",
            Self::PolesAndZeros => "Poles and Zeros",
            Self::SemiSymbolicTransient => "Semi-symbolic transient",
        }
    }
}

#[derive(Deserialize)]
struct Report {
    kind: Kind,
    node: String,
    source: Option<String>,
    nodes: Vec<String>,
    sources: Vec<String>,
    expression: String,
    text: String,
    drives: Vec<Drive>,
    roots: Option<Roots>,
}

#[derive(Deserialize)]
struct Drive {
    name: String,
    magnitude: f64,
    degrees: f64,
}

#[derive(Deserialize)]
struct Roots {
    poles: Vec<[f64; 2]>,
    zeros: Vec<[f64; 2]>,
}

#[derive(Serialize)]
#[serde(tag = "type")]
#[allow(
    clippy::enum_variant_names,
    reason = "The adapter uses explicit command tags"
)]
enum SymbolicCommand {
    CalculateCommand {
        kind: Kind,
        node: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        source: Option<String>,
    },
    CloseCommand,
    FocusCommand,
}

fn number_text(value: f64) -> String {
    Number::from(value)
        .to_string_with_radix(10)
        .map_or_else(|_| value.to_string(), String::from)
}

fn cell(value: f64) -> Element {
    let title = number_text(value);
    // Match Number(x.toPrecision(8)), including decimal halfway cases.
    let rounded = Number::from(value)
        .to_precision(8)
        .ok()
        .and_then(|text| String::from(text).parse().ok())
        .unwrap_or(value);
    let shown = number_text(rounded);
    rsx! {
        td {
            title,
            "{shown}"
        }
    }
}

fn roots(name: &str, values: &[[f64; 2]]) -> Element {
    let count = values.len();
    rsx! {
        section {
            h3 { "{name} ({count})" }
            if values.is_empty() {
                p { "None" }
            } else {
                table {
                    aria_label: name,
                    thead {
                        tr {
                            th { "Real [1/s]" }
                            th { "Imaginary [1/s]" }
                        }
                    }
                    tbody {
                        for &[real, imaginary] in values {
                            tr {
                                {cell(real)}
                                {cell(imaginary)}
                            }
                        }
                    }
                }
            }
        }
    }
}

fn amplitude_text(value: f64, unit: &str) -> String {
    // Analysis axes only use prefixes from pico to tera.
    if value != 0.0
        && let Ok(text) = Number::from(value).to_precision(6)
        && let Ok(rounded) = String::from(text).parse::<f64>()
        && !(1e-12..1e15).contains(&rounded.abs())
    {
        return format!("{rounded:e} {unit}");
    }
    reading(value, unit)
}

fn drive_row(drive: &Drive) -> Element {
    let unit = if drive.name.starts_with(['i', 'I']) {
        "A"
    } else {
        "V"
    };
    let amplitude = amplitude_text(drive.magnitude, unit);
    let phase = if drive.magnitude == 0.0 {
        "—".to_owned()
    } else {
        format!("{}°", number_text(drive.degrees))
    };
    rsx! {
        tr {
            th {
                scope: "row",
                "{drive.name}"
            }
            td { "{amplitude}" }
            td { "{phase}" }
        }
    }
}

fn result(data: &Report) -> Element {
    let rows = data
        .expression
        .encode_utf16()
        .count()
        .div_ceil(60)
        .clamp(2, 8);
    rsx! {
        div {
            class: "symbolic-result",
            aria_live: "polite",
            textarea {
                readonly: true,
                aria_label: "Symbolic expression",
                value: "{data.expression}",
                rows: "{rows}",
            }
            p { "{data.text}" }
            if !data.drives.is_empty() {
                table {
                    aria_label: "AC sources",
                    thead {
                        tr {
                            th { "Source" }
                            th { "Amplitude" }
                            th { "Phase" }
                        }
                    }
                    tbody {
                        for drive in &data.drives {
                            {drive_row(drive)}
                        }
                    }
                }
            }
            if let Some(locations) = &data.roots {
                div {
                    class: "symbolic-roots",
                    {roots("Poles", &locations.poles)}
                    {roots("Zeros", &locations.zeros)}
                }
            }
        }
    }
}

fn selector(label: &str, names: &[String], mut value: Signal<String>) -> Element {
    rsx! {
        label {
            "{label} "
            select {
                onchange: move |event| value.set(event.value()),
                for name in names {
                    option {
                        selected: name == &*value.read(),
                        "{name}"
                    }
                }
            }
        }
    }
}

fn render(snapshot: &Snapshot, send: Callback<SymbolicCommand>) -> Element {
    let data = &snapshot.data;
    let kind = data.kind;
    let busy = snapshot.busy;
    let title = kind.title();
    let node = use_signal(|| data.node.clone());
    let source = use_signal(|| data.source.clone().unwrap_or_default());
    let input = data.source.as_deref().unwrap_or_default();
    let pending = *node.read() != data.node || *source.read() != input;
    rsx! {
        header {
            h2 {
                id: "{snapshot.id}",
                "{title}"
            }
            button {
                r#type: "button",
                aria_label: "Close symbolic analysis",
                disabled: busy,
                onclick: move |_| send.call(SymbolicCommand::CloseCommand),
                "×"
            }
        }
        form {
            onmounted: move |_| send.call(SymbolicCommand::FocusCommand),
            onsubmit: move |event| {
                event.prevent_default();
                if !busy {
                    send.call(SymbolicCommand::CalculateCommand {
                        kind,
                        node: node(),
                        source: (!source.read().is_empty()).then(&*source),
                    });
                }
            },
            fieldset {
                class: "dialog-fields",
                disabled: busy,
                {selector("Output node", &data.nodes, node)}
                if !input.is_empty() {
                    {selector("Input source", &data.sources, source)}
                }
                button {
                    r#type: "submit",
                    class: "primary",
                    "Calculate"
                }
            }
            if !snapshot.error.is_empty() {
                p {
                    role: "alert",
                    "{snapshot.error}"
                }
            }
            if pending {
                p {
                    role: "status",
                    "Calculate to update the result for the new selection."
                }
            }
            {result(data)}
            footer {
                span { "Reference node 0" }
                span { class: "toolbar-spacer" }
                button {
                    r#type: "button",
                    disabled: busy,
                    onclick: move |_| send.call(SymbolicCommand::CloseCommand),
                    "Close"
                }
            }
        }
    }
}
