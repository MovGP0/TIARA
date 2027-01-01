use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(FlowchartEditor, Snapshot, EditorCommand, render);

fn icon_path(kind: &str) -> &'static str {
    match kind {
        "start" => "M8 4h8a6 6 0 0 1 0 12H8A6 6 0 0 1 8 4Z M10 7l4 3-4 3Z",
        "stop" => "M8 4h8a6 6 0 0 1 0 12H8A6 6 0 0 1 8 4Z M10 8h4v4h-4Z",
        "delay" => "M3 3h10a7 7 0 0 1 0 14H3Z M11 6v5h4",
        "testBit" => "M2 10l10-8 10 8-10 8Z",
        "assign" => "M3 3h18v14H3Z M8 8h8M8 12h8",
        "copy" => "M9 3h12v10H9Z M15 14v3H3V7h5",
        "add" => "M3 3h18v14H3Z M8 10h8M12 6v8",
        "writeVariable" => "M6 3h16l-4 14H2Z M9 7l2 6h1l4-6",
        "read" => "M6 3h16l-4 14H2Z M8 10h8l-3-3m3 3-3 3",
        "write" => "M6 3h16l-4 14H2Z M16 10H8l3-3m-3 3 3 3",
        "code" => "M7 5l-5 5 5 5m10-10 5 5-5 5m-3-13-4 16",
        _ => "",
    }
}

#[derive(Deserialize)]
struct PaletteItem {
    kind: String,
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Link {
    frequency_hz: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "The native editor and inspector expose independent action availability flags"
)]
struct Snapshot {
    busy: bool,
    draft: bool,
    properties_only: bool,
    can_apply: bool,
    can_undo: bool,
    can_redo: bool,
    save_label: String,
    reselect: String,
    component: String,
    link: Option<Link>,
    notice: String,
    problem: String,
    block_count: usize,
    connection_count: usize,
    target: String,
    place: Option<String>,
    blocks: Vec<PaletteItem>,
    error: String,
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Flowchart,
    Split,
    Code,
}

impl Mode {
    const fn label(self) -> &'static str {
        match self {
            Self::Flowchart => "Flowchart",
            Self::Split => "Split",
            Self::Code => "Code",
        }
    }
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum EditorCommand {
    New,
    Open,
    Save,
    SaveAs,
    Undo,
    Redo,
    Place { index: Option<usize> },
    Target { target: String },
    Dismiss,
}

type Sender = Callback<EditorCommand>;

fn render(view: &Snapshot, send: Sender) -> Element {
    let mode = use_signal(|| Mode::Flowchart);
    let current = mode();
    rsx! {
        section {
            class: "fc-editor",
            aria_label: "Flowchart Editor",
            aria_busy: view.busy.to_string(),
            "data-mode": current.label(),
            {toolbar(view, mode, send)}
            div {
                class: "fc-body",
                if current != Mode::Code {
                    div {
                        class: "fc-chart",
                        {palette(view, send)}
                        div { "data-rsx-slot": "diagram" }
                        div { "data-rsx-slot": "inspector" }
                    }
                }
                if current != Mode::Flowchart {
                    div { "data-rsx-slot": "code" }
                }
            }
            if !view.error.is_empty() {
                div {
                    role: "alert",
                    class: "fc-error",
                    "{view.error}"
                    button {
                        r#type: "button",
                        aria_label: "Dismiss error",
                        onclick: move |_| send.call(EditorCommand::Dismiss),
                        span { "data-rsx-slot": "close" }
                    }
                }
            }
            {footer_panel(view, current, send)}
            div { "data-rsx-slot": "prompt" }
        }
    }
}

fn toolbar(view: &Snapshot, mut mode: Signal<Mode>, send: Sender) -> Element {
    let save_title = if !view.reselect.is_empty() {
        &view.reselect
    } else if view.link.is_some() {
        "Update the MCU (Ctrl+S), then save the schematic to keep your changes."
    } else {
        "Save flowchart (Ctrl+S)"
    };
    let locked = view.busy || view.draft;
    rsx! {
        div {
            class: "fc-bar",
            button {
                r#type: "button",
                disabled: view.busy,
                onclick: move |_| send.call(EditorCommand::New),
                title: "New flowchart (Ctrl+N)",
                span { class: "fc-new", "+" }
                "New"
            }
            button {
                r#type: "button",
                disabled: view.busy,
                onclick: move |_| send.call(EditorCommand::Open),
                title: "Open flowchart (Ctrl+O)",
                span { "data-rsx-slot": "open" }
                "Open…"
            }
            button {
                r#type: "button",
                disabled: view.busy || !view.can_apply,
                onclick: move |_| send.call(EditorCommand::Save),
                title: "{save_title}",
                span { "data-rsx-slot": "save" }
                "{view.save_label}"
            }
            button {
                r#type: "button",
                disabled: view.busy,
                onclick: move |_| send.call(EditorCommand::SaveAs),
                title: if view.link.is_some() { "Save a separate TFC file and keep editing this MCU (Ctrl+Shift+S)" } else { "Save a copy (Ctrl+Shift+S)" },
                if view.link.is_some() { "Save copy…" } else { "Save as…" }
            }
            span { class: "fc-divider" }
            button {
                r#type: "button",
                disabled: !view.can_undo || locked,
                onclick: move |_| send.call(EditorCommand::Undo),
                aria_label: "Undo",
                title: "Undo (Ctrl+Z)",
                span { "data-rsx-slot": "undo" }
            }
            button {
                r#type: "button",
                disabled: !view.can_redo || locked,
                onclick: move |_| send.call(EditorCommand::Redo),
                aria_label: "Redo",
                title: "Redo (Ctrl+Y)",
                span { "data-rsx-slot": "redo" }
            }
            if view.properties_only {
                span { role: "note", "TFC 111 · Only block properties and labels can be edited." }
            }
            span { class: "toolbar-spacer" }
            div {
                class: "fc-segment",
                role: "group",
                aria_label: "Editor view",
                for item in [Mode::Flowchart, Mode::Split, Mode::Code] {
                    button {
                        r#type: "button",
                        aria_pressed: (mode() == item).to_string(),
                        disabled: item == Mode::Code && view.draft,
                        onclick: move |_| {
                            mode.set(item);
                            send.call(EditorCommand::Place { index: None });
                        },
                        {item.label()}
                    }
                }
            }
        }
    }
}

fn palette(view: &Snapshot, send: Sender) -> Element {
    rsx! {
        div {
            class: "fc-palette",
            role: "group",
            aria_label: "Place a block",
            strong { "Blocks" }
            for (index, item) in view.blocks.iter().enumerate() {
                button {
                    key: "{item.kind}",
                    r#type: "button",
                    disabled: view.busy || view.draft || view.properties_only,
                    aria_pressed: (view.place.as_ref() == Some(&item.kind)).to_string(),
                    title: "Place {item.name}",
                    aria_label: (item.kind == "code").then_some("Assembly block"),
                    onclick: {
                        let next = (view.place.as_ref() != Some(&item.kind)).then_some(index);
                        move |_| send.call(EditorCommand::Place { index: next })
                    },
                    svg {
                        view_box: "0 0 24 20",
                        fill: "none",
                        stroke: "currentColor",
                        stroke_width: "1.5",
                        "aria-hidden": "true",
                        path { d: icon_path(&item.kind) }
                    }
                    "{item.name}"
                }
            }
        }
    }
}

fn status(view: &Snapshot, mode: Mode) -> String {
    if view.busy {
        return "Working…".to_owned();
    }
    if view.draft {
        return if view.reselect.is_empty() {
            "Apply or revert the block changes.".to_owned()
        } else {
            view.reselect.clone()
        };
    }
    if !view.notice.is_empty() || !view.reselect.is_empty() {
        return [view.notice.as_str(), view.reselect.as_str()]
            .into_iter()
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
    }
    if mode == Mode::Flowchart && !view.problem.is_empty() {
        return view.problem.clone();
    }
    if view.link.is_some() {
        return format!(
            "Apply changes to {}, then save the schematic.",
            view.component
        );
    }
    if mode == Mode::Code {
        String::new()
    } else if view.properties_only {
        "Select a block to edit it.".to_owned()
    } else {
        "Select a block to edit it. Drag to move.".to_owned()
    }
}

fn footer_panel(view: &Snapshot, mode: Mode, send: Sender) -> Element {
    let frequency = view
        .link
        .as_ref()
        .map_or(4.0, |link| link.frequency_hz / 1e6);
    rsx! {
        footer {
            span { "{view.block_count} blocks" }
            span { "{view.connection_count} connections" }
            span { role: "status", {status(view, mode)} }
            label {
                class: "fc-device",
                title: if view.link.is_some() { "Target and clock come from the selected MCU." } else { "Compiler target for this session only. TFC files do not store this setting." },
                select {
                    aria_label: "Target MCU",
                    value: "{view.target}",
                    disabled: view.busy || view.draft || view.link.is_some(),
                    onchange: move |event| send.call(EditorCommand::Target { target: event.value() }),
                    for target in ["PIC16F84A", "PIC16F73"] {
                        option {
                            value: "{target}",
                            selected: view.target == target,
                            "{target}"
                        }
                    }
                }
                " · {frequency} MHz"
            }
        }
    }
}
