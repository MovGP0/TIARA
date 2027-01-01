//! Gerber controls. Only compact metadata crosses the bridge, even for large drill files.
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

mod canvas;
mod navigation;
mod session;
mod stage;

use navigation::{Camera, Navigation, cursor_text, extent_text};
use tiara_artwork::{Bounds, Point};

#[derive(Clone)]
struct Layer {
    name: String,
    color: String,
    function: Option<String>,
    polarity: Option<String>,
    holes: Option<usize>,
    slots: usize,
}

impl Layer {
    fn details(&self) -> String {
        let mut parts = Vec::new();
        if let Some(function) = self.function.as_ref().filter(|s| !s.is_empty()) {
            parts.push(function.replace(',', " · "));
        }
        if let Some(holes) = self.holes {
            parts.push(count_label(holes, "hole"));
            if self.slots > 0 {
                parts.push(count_label(self.slots, "slot"));
            }
        }
        match self.polarity.as_deref() {
            Some("negative") => parts.push("Negative film · openings shown".into()),
            Some("positive") => parts.push("Positive film".into()),
            _ => {}
        }
        parts.join(" · ")
    }
}

fn count_label(count: usize, noun: &str) -> String {
    let suffix = if count == 1 { "" } else { "s" };
    format!("{count} {noun}{suffix}")
}

#[derive(Deserialize, Serialize)]
struct Feedback {
    kind: String,
    text: String,
}

#[derive(Default, Deserialize, Serialize)]
struct Panel {
    visible: Vec<bool>,
    camera: Option<Camera>,
    choice: String,
    confirming: Option<usize>,
    feedback: Option<Feedback>,
}

struct Snapshot {
    title: String,
    layers: Vec<Layer>,
    panel: Panel,
    navigation: Navigation,
    extent: Option<Bounds>,
    editable: bool,
    job: bool,
    exporting: Option<String>,
}

enum Command {
    ShowAll,
    Toggle {
        index: usize,
        checked: bool,
    },
    Solo {
        index: usize,
    },
    Edit {
        index: isize,
    },
    ZoomIn,
    ZoomOut,
    Fit,
    Choose {
        value: String,
    },
    Confirm {
        index: usize,
    },
    Cancel,
    Export,
    Close,
    Escape,
    StageReady,
    Pan(Point),
    Wheel {
        steps: f64,
        at: Point,
    },
    Press {
        id: i32,
        client: Point,
    },
    Track {
        id: i32,
        client: Point,
        local: Point,
    },
    Release(i32),
    Leave,
}

fn render(view: &Snapshot, send: Callback<Command>) -> Element {
    let disabled = view.navigation.mapping.is_none();
    let fitted = !disabled && view.panel.camera.is_none();
    let zoom = view.navigation.percent();
    rsx! {
        div { class: "gerber-body",
            {sidebar(view, send)}
            div { class: "gerber-column",
                div { class: "gerber-toolbar", role: "toolbar", aria_label: "Gerber view",
                    button { r#type: "button", aria_label: "Zoom out", title: "Zoom out (−)", disabled,
                        onclick: move |_| send.call(Command::ZoomOut), "−" }
                    button { r#type: "button", aria_label: "Zoom in", title: "Zoom in (+)", disabled,
                        onclick: move |_| send.call(Command::ZoomIn), "+" }
                    button { r#type: "button", aria_label: "Fit artwork", title: "Fit artwork (0)", disabled,
                        aria_pressed: "{fitted}", onclick: move |_| send.call(Command::Fit), "Fit" }
                    span { class: "separator" }
                    output { aria_label: "Zoom", "{zoom}" }
                    span { class: "toolbar-spacer" }
                    span { class: "gerber-hint", "Drag to pan · wheel to zoom" }
                    if !view.editable { span { class: "gerber-read-only", "READ-ONLY" } }
                }
                {stage::render(view, send)}
            }
        }
        if let Some(layer) = view.panel.confirming.and_then(|i| view.layers.get(i)) {
            {confirmation(view, layer, send)}
        } else if let Some(feedback) = &view.panel.feedback {
            p { class: "gerber-export-message", aria_label: "Export result", "data-kind": "{feedback.kind}",
                role: if feedback.kind == "error" { "alert" } else { "status" }, "{feedback.text}" }
        }
        {footer(view, send)}
    }
}

fn sidebar(view: &Snapshot, send: Callback<Command>) -> Element {
    let shown = view.panel.visible.iter().filter(|&&v| v).count();
    let total = view.layers.len();
    let locked = view.exporting.is_some() || view.panel.confirming.is_some();
    rsx! {
        aside { class: "gerber-layers", aria_label: "Gerber layers",
            div { class: "gerber-layer-actions",
                div { class: "section-label", "LAYERS · {shown}/{total}" }
                button { r#type: "button", disabled: shown == total, onclick: move |_| send.call(Command::ShowAll), "Show all" }
            }
            ul { "data-editable": view.editable.then_some("true"),
                for (index, layer) in view.layers.iter().enumerate() {
                    {
                        let details = layer.details();
                        let id = format!("{}-{index}", view.title);
                        let visible = view.panel.visible.get(index).copied().unwrap_or_default();
                        rsx! {
                            li { key: "{index}", "data-hidden": (!visible).then_some("true"),
                                label { title: "{layer.name}",
                                    input { r#type: "checkbox", checked: visible, aria_describedby: (!details.is_empty()).then_some(id.as_str()),
                                        onchange: move |e| send.call(Command::Toggle { index, checked: e.checked() }) }
                                    span { class: "gerber-swatch", "data-gerber-swatch": "true", background: "{layer.color}", aria_hidden: "true" }
                                    span { class: "gerber-layer-name", "{layer.name}" }
                                }
                                if view.editable {
                                    button { r#type: "button", class: "gerber-edit", aria_label: "Edit source {layer.name}",
                                        title: "Edit source {layer.name}", disabled: locked,
                                        onclick: move |_| if let Ok(index) = isize::try_from(index) { send.call(Command::Edit { index }); },
                                        svg { width: "15", height: "15", view_box: "0 0 24 24", fill: "none", stroke: "currentColor",
                                            stroke_width: "1.8", stroke_linecap: "round", stroke_linejoin: "round", "aria-hidden": "true",
                                            path { d: "M4 16 16 4a2.83 2.83 0 0 1 4 4L8 20l-5 1z M14 6l4 4" }
                                        }
                                    }
                                }
                                button { r#type: "button", aria_label: "Isolate {layer.name}", disabled: visible && shown == 1,
                                    onclick: move |_| send.call(Command::Solo { index }), "Solo" }
                                if !details.is_empty() { small { id: "{id}", "{details}" } }
                            }
                        }
                    }
                }
            }
            if view.job && view.editable {
                button { r#type: "button", class: "gerber-job", title: "Inspect Gerber job JSON", disabled: locked,
                    onclick: move |_| send.call(Command::Edit { index: -1 }),
                    span { aria_hidden: "true", "{{ }}" } " Job JSON"
                }
            }
        }
    }
}

fn confirmation(view: &Snapshot, layer: &Layer, send: Callback<Command>) -> Element {
    let drill = layer.holes.is_some();
    rsx! {
        section { class: "gerber-export-confirm", tabindex: "-1", aria_labelledby: "{view.title}-export",
            aria_describedby: "{view.title}-export-notes", "data-drill": drill.then_some("true"),
            h3 { id: "{view.title}-export", "Export one layer as Gerber" }
            p { class: "gerber-export-layer", title: "{layer.name}",
                span { class: "gerber-swatch", background: "{layer.color}", aria_hidden: "true" }
                span { "{layer.name}" }
            }
            ul { id: "{view.title}-export-notes",
                li { strong { "Geometry only." } " Strokes, flashes and regions are written in millimetres." }
                li { strong { "Arcs are approximated" } " by straight segments." }
                li { "The file omits metadata, including layer function, film polarity and comments." }
                li { "Dark and clear objects retain their plotted order."
                    if layer.polarity.as_deref() == Some("negative") { " This negative film shows openings." }
                }
                if drill { li { strong { "Drill marks become artwork." } " A drilling machine needs the original drill file." } }
            }
            div { class: "gerber-export-buttons",
                if view.exporting.is_some() { span { role: "status", "Waiting for the save dialog…" } }
                button { r#type: "button", disabled: view.exporting.is_some(), onclick: move |_| send.call(Command::Cancel), "Cancel" }
                button { r#type: "button", class: "primary", disabled: view.exporting.is_some(), onclick: move |_| send.call(Command::Export),
                    if view.exporting.is_some() { "Exporting…" } else { "Export…" }
                }
            }
        }
    }
}

fn footer(view: &Snapshot, send: Callback<Command>) -> Element {
    let extent = extent_text(view.extent);
    let cursor = cursor_text(view.navigation.cursor);
    let chosen = view
        .panel
        .choice
        .parse::<usize>()
        .ok()
        .filter(|&i| i < view.layers.len());
    let locked = view.exporting.is_some() || view.panel.confirming.is_some();
    rsx! {
        footer {
            output { aria_label: "Cursor position", "{cursor}" }
            span { class: "separator" }
            output { aria_label: "Artwork extent", "{extent}" }
            span { class: "toolbar-spacer" }
            div { class: "gerber-export", role: "group", aria_label: "Export Gerber layer",
                select { aria_label: "Layer to export", value: "{view.panel.choice}", title: chosen.map(|i| view.layers[i].name.clone()),
                    disabled: locked || view.layers.is_empty(), onchange: move |e| send.call(Command::Choose { value: e.value() }),
                    option { value: "", disabled: true, selected: chosen.is_none(), "Choose a layer…" }
                    for (index, layer) in view.layers.iter().enumerate() {
                        option { key: "{index}", value: "{index}", selected: chosen == Some(index),
                            "{layer.name}" if layer.holes.is_some() { " (drill)" }
                        }
                    }
                }
                button { r#type: "button", title: "Export the chosen layer's geometry to a new Gerber file",
                    disabled: chosen.is_none() || locked,
                    onclick: move |_| if let Some(index) = chosen { send.call(Command::Confirm { index }); }, "Export Gerber…" }
            }
            button { r#type: "button", disabled: view.exporting.is_some(), title: "Close Gerber Viewer (Esc)",
                onclick: move |_| send.call(Command::Close), "Close" }
        }
    }
}
