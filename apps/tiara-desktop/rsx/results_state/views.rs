use super::{Drawing, Tool};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(ResultsHeader, Header, HeaderCommand, header);
crate::instrument_view!(ResultsFooter, Footer, NoticeCommand, footer);
crate::instrument_view!(ResultsCurveList, CurveList, CurveCommand, curves);

#[derive(Deserialize)]
struct Header {
    title: String,
    page: String,
    engine: Option<String>,
    theme: String,
    busy: bool,
}

#[derive(Serialize)]
enum HeaderCommand {
    CloseCommand,
    ThemeCommand(String),
}

fn header(view: &Header, send: Callback<HeaderCommand>) -> Element {
    rsx! {
        header {
            class: "results-window-heading",
            div {
                h2 { id: "{view.title}", "Analysis results" }
                span {
                    "{view.page}"
                    if let Some(engine) = &view.engine { " · {engine}" }
                }
            }
            label {
                class: "results-theme",
                "Theme"
                select {
                    value: "{view.theme}",
                    onchange: move |event| send.call(HeaderCommand::ThemeCommand(event.value())),
                    option { value: "dark", "Dark" }
                    option { value: "light", "Light" }
                    option { value: "contrast", "High contrast" }
                }
            }
            button {
                aria_label: "Close Analysis results",
                disabled: view.busy,
                onclick: move |_| send.call(HeaderCommand::CloseCommand),
                "×"
            }
        }
    }
}

#[derive(Deserialize)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent cursor, placement and comparison flags"
)]
struct Footer {
    drawing: Option<Drawing>,
    tool: Tool,
    pointer: bool,
    pending: bool,
    summary: Option<String>,
    width: Option<String>,
    vector: Option<String>,
    comparing: bool,
    message: Option<String>,
    review: Option<String>,
    unavailable: bool,
    error: String,
    saved: Option<String>,
}

#[derive(Serialize)]
enum NoticeCommand {
    EvaluateCommand,
}

impl Footer {
    fn hint(&self) -> String {
        match (self.drawing, self.tool) {
            (Some(Drawing::Line), _) => "Click vertices. Right-click or double-click to finish. Escape cancels. Links to the first selected visible curve.",
            (Some(Drawing::Circle), _) => "Drag between opposite corners. Escape cancels. Links to the first selected visible curve.",
            (_, Tool::Pointer) if self.pointer => "Click a visible curve in the same row, or press Escape to cancel.",
            (_, Tool::Pointer) => "Click a text label, or press Escape to cancel.",
            _ if self.pending => "Click the diagram to place text, or press Escape to cancel.",
            (_, Tool::Zoom) => "Drag a rectangle to zoom. Escape cancels.",
            (_, Tool::A) => "Select a point for Cursor A.",
            (_, Tool::B) => "Select a point for Cursor B.",
            (_, Tool::Select) => return format!("{} · Select", self.summary.as_deref().unwrap_or("No result pages")),
        }.to_owned()
    }
}

fn footer(view: &Footer, send: Callback<NoticeCommand>) -> Element {
    rsx! {
        if let Some(message) = &view.review {
            p {
                role: "alert",
                class: "dialog-error",
                "{message} "
                button {
                    disabled: view.unavailable,
                    onclick: move |_| send.call(NoticeCommand::EvaluateCommand),
                    "Review functions…"
                }
            }
        }
        if !view.error.is_empty() {
            p { role: "alert", class: "dialog-error", "{view.error}" }
        } else if let Some(path) = view.saved.as_ref().filter(|s| !s.is_empty()) {
            p { role: "status", class: "presentation-hint", "Saved {path}" }
        }
        footer {
            {view.hint()}
            if let Some(width) = &view.width {
                span {
                    class: "result-default-summary",
                    "New curves: {width} · New vector labels: "
                    {view.vector.as_deref().unwrap_or("unset").to_owned()}
                }
            }
            if view.comparing { span { "Comparison · Remove pasted curves to restore the saved view." } }
            if let Some(message) = view.message.as_ref().filter(|s| !s.is_empty()) {
                span { role: "status", "{message}" }
            }
        }
    }
}

#[derive(Deserialize)]
struct Trace {
    title: String,
    color: Option<String>,
    palette: usize,
}

#[derive(Deserialize)]
struct Overlay {
    index: usize,
    title: String,
    traces: Vec<Trace>,
}

#[derive(Deserialize)]
struct CurveList {
    busy: bool,
    selected: std::collections::BTreeSet<usize>,
    visible: std::collections::BTreeSet<usize>,
    traces: Vec<Trace>,
    overlays: Vec<Overlay>,
}

#[derive(Serialize)]
#[allow(
    clippy::enum_variant_names,
    reason = "Each tag describes a typed interop command"
)]
enum CurveCommand {
    PropertiesCommand,
    BindingCommand(usize),
    ShowCommand(usize, bool),
    SelectCommand(usize, bool),
}

fn curves(view: &CurveList, send: Callback<CurveCommand>) -> Element {
    rsx! {
        aside {
            class: "results-curve-list",
            aria_label: "Result curves",
            h3 { "Curves" }
            p { "Selection and visibility are independent." }
            button {
                disabled: view.selected.is_empty(),
                onclick: move |_| send.call(CurveCommand::PropertiesCommand),
                "Properties..."
            }
            for (index, trace) in view.traces.iter().enumerate() {
                div {
                    key: "{index}",
                    class: "color-{trace.palette}",
                    color: trace.color.clone(),
                    label {
                        input {
                            r#type: "checkbox",
                            aria_label: "Show {trace.title}",
                            checked: view.visible.contains(&index),
                            disabled: view.busy,
                            onchange: move |event| send.call(CurveCommand::ShowCommand(index, event.checked())),
                        }
                        "{trace.title}"
                    }
                    label {
                        input {
                            r#type: "checkbox",
                            aria_label: "Select {trace.title}",
                            checked: view.selected.contains(&index),
                            onchange: move |event| send.call(CurveCommand::SelectCommand(index, event.checked())),
                        }
                        "Select"
                    }
                }
            }
            for overlay in &view.overlays {
                {overlay_section(overlay, send)}
            }
        }
    }
}

fn overlay_section(overlay: &Overlay, send: Callback<CurveCommand>) -> Element {
    let index = overlay.index;
    rsx! {
        section {
            button {
                onclick: move |_| send.call(CurveCommand::BindingCommand(index)),
                "{overlay.title}"
            }
            for trace in &overlay.traces {
                div {
                    class: "color-{trace.palette}",
                    color: trace.color.clone(),
                    "{trace.title}"
                }
            }
        }
    }
}
