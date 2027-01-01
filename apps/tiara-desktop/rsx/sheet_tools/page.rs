use super::focus;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const EDGES: [(&str, &str); 4] = [
    ("left", "Left"),
    ("top", "Top"),
    ("right", "Right"),
    ("bottom", "Bottom"),
];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    title: String,
    unit: String,
    suffix: String,
    paper: String,
    orientation: String,
    papers: Vec<[String; 3]>,
    orientations: Vec<String>,
    margins: [String; 4],
    printable: [String; 2],
    pending: usize,
    closing: bool,
    margin_errors: BTreeMap<String, String>,
    error: String,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum PageCommand {
    Close,
    Paper {
        value: String,
    },
    Orientation {
        value: String,
    },
    Margin {
        edge: &'static str,
        value: String,
        unit: String,
    },
}

crate::instrument_view!(PageSetupDialog, Snapshot, PageCommand, render);

fn render(view: &Snapshot, send: Callback<PageCommand>) -> Element {
    let mut paper = use_signal(|| view.paper.clone());
    let mut orientation = use_signal(|| view.orientation.clone());
    let margins = use_signal(|| view.margins.clone());
    let [width, height] = &view.printable;
    rsx! {
        header {
            h2 {
                id: "{view.title}",
                "Page Setup"
            }
            button {
                r#type: "button",
                "aria-label": "Close Page Setup",
                disabled: view.closing,
                onclick: move |_| send.call(PageCommand::Close),
                "×"
            }
        }
        fieldset {
            disabled: view.closing,
            class: "dialog-fields",
            label {
                class: "dialog-field",
                "Paper"
                select {
                    value: "{paper}",
                    onmounted: focus,
                    onchange: move |event| {
                        paper.set(event.value());
                        send.call(PageCommand::Paper { value: event.value() });
                    },
                    for [name, w, h] in &view.papers {
                        option {
                            value: "{name}",
                            selected: name == &*paper.read(),
                            "{name} ({w} × {h} {view.suffix})"
                        }
                    }
                }
            }
            label {
                class: "dialog-field",
                "Orientation"
                select {
                    value: "{orientation}",
                    onchange: move |event| {
                        orientation.set(event.value());
                        send.call(PageCommand::Orientation { value: event.value() });
                    },
                    for value in &view.orientations {
                        option {
                            value: "{value}",
                            selected: value == &*orientation.read(),
                            "{value}"
                        }
                    }
                }
            }
            p {
                class: "page-setup-caption",
                "Margins ({view.suffix})"
            }
            div {
                class: "page-setup-margins",
                for index in 0..EDGES.len() {
                    {margin(view, index, margins, send)}
                }
            }
        }
        p {
            class: "page-setup-summary",
            role: "status",
            "aria-live": "polite",
            "{view.paper} {view.orientation.to_lowercase()} · {width} × {height} {view.suffix} to draw on"
        }
        {messages(view)}
        footer {
            span { class: "toolbar-spacer" }
            button {
                r#type: "button",
                disabled: view.closing,
                onclick: move |_| send.call(PageCommand::Close),
                "Close"
            }
        }
    }
}

fn margin(
    view: &Snapshot,
    index: usize,
    mut margins: Signal<[String; 4]>,
    send: Callback<PageCommand>,
) -> Element {
    let (edge, label) = EDGES[index];
    let unit = view.unit.clone();
    rsx! {
        label {
            class: "dialog-field",
            "{label}"
            input {
                "aria-label": "{label} margin ({view.suffix})",
                "aria-invalid": view.margin_errors.contains_key(edge),
                inputmode: "decimal",
                maxlength: "64",
                value: "{margins.read()[index]}",
                oninput: move |event| {
                    margins.write()[index] = event.value();
                    send.call(PageCommand::Margin { edge, value: event.value(), unit: unit.clone() });
                },
                onblur: move |_| {
                    let negative = margins.peek()[index].trim().parse::<f64>().is_ok_and(|n| n.is_finite() && n < 0.0);
                    if negative { margins.write()[index] = "0".into(); }
                }
            }
        }
    }
}

fn messages(view: &Snapshot) -> Element {
    rsx! {
        if view.pending > 0 {
            p {
                class: "page-setup-caption",
                role: "status",
                "Applying page settings…"
            }
        }
        for (edge, title) in EDGES {
            if let Some(reason) = view.margin_errors.get(edge) {
                p {
                    class: "dialog-error",
                    role: "alert",
                    "{title} margin: {reason}"
                }
            }
        }
        if !view.error.is_empty() {
            p {
                class: "dialog-error",
                role: "alert",
                "{view.error}"
            }
        }
    }
}
