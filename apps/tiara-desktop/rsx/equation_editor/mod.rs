//! Equation editor controls. The browser owns caret, clipboard and text memo events.
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[path = "../equation_state/mod.rs"]
mod state;

#[derive(Clone, Copy, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
enum Mode {
    Edit,
    View,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
enum Operation {
    Help,
    Open,
    Save,
    Format,
    ReadResult,
    Cut,
    Copy,
    Paste,
    Export,
    Worksheet,
    Translate,
}

impl Operation {
    const fn status(self) -> &'static str {
        match self {
            Self::Help => "Opening help…",
            Self::Open => "Opening equation…",
            Self::Save => "Saving equation…",
            Self::Format => "Formatting equation…",
            Self::ReadResult => "Reading current result…",
            Self::Cut => "Cutting equation text…",
            Self::Copy => "Copying equation…",
            Self::Paste => "Pasting equation text…",
            Self::Export => "Exporting equation…",
            Self::Worksheet => "Exporting worksheet…",
            Self::Translate => "Generating program…",
        }
    }
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
enum Capability {
    Open,
    Save,
    Help,
    Result,
    Interpreter,
    Drawing,
}

#[derive(Deserialize)]
struct Snapshot {
    title: String,
    mode: Mode,
    operation: Option<Operation>,
    available: Vec<Capability>,
    error: String,
}

impl Snapshot {
    fn disabled(&self, capability: Capability) -> bool {
        self.operation.is_some() || !self.available.contains(&capability)
    }
}

#[derive(Clone, Copy, Serialize)]
enum Template {
    #[serde(rename = "insertFraction")]
    Fraction,
    #[serde(rename = "insertExponent")]
    Exponent,
    #[serde(rename = "insertIndex")]
    Index,
    #[serde(rename = "insertSpecialCharacter")]
    SpecialCharacter,
    #[serde(rename = "insertSymbol")]
    Symbol,
    #[serde(rename = "insertAnchor")]
    Anchor,
}

#[derive(Clone, Copy, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
enum EquationCommand {
    New,
    Open,
    Save,
    Edit,
    View,
    Settings,
    Result,
    Cut,
    Copy,
    Paste,
    SelectAll,
    Interpreter,
    Drawing,
    KeepResults(bool),
    Template(Template),
    Help,
    FocusSheet,
    Close,
    Undo,
    Redo,
}

crate::instrument_view!(EquationEditorWindow, Snapshot, EquationCommand, render);
type SendCommand = Callback<EquationCommand>;

fn tools(view: &Snapshot, send: SendCommand) -> Element {
    let busy = view.operation.is_some();
    let editing = view.mode == Mode::Edit;
    rsx! {
        div {
            class: "equation-window-toolbar",
            role: "toolbar",
            aria_label: "Equation tools",
            div { "data-rsx-slot": "menu" }
            for (name, action, disabled) in [
                ("New", EquationCommand::New, busy),
                ("Open…", EquationCommand::Open, view.disabled(Capability::Open)),
                ("Save", EquationCommand::Save, view.disabled(Capability::Save)),
                ("Save As…", EquationCommand::Save, view.disabled(Capability::Save)),
            ] {
                button {
                    r#type: "button",
                    disabled,
                    onclick: move |_| send.call(action),
                    "{name}"
                }
            }
            for (name, action, pressed) in [
                ("Edit", EquationCommand::Edit, editing),
                ("View", EquationCommand::View, !editing),
            ] {
                button {
                    r#type: "button",
                    disabled: busy,
                    aria_pressed: "{pressed}",
                    onclick: move |_| send.call(action),
                    "{name}"
                }
            }
            button {
                r#type: "button",
                "data-command-id": "EESettingsMnu",
                disabled: busy,
                onclick: move |_| send.call(EquationCommand::Settings),
                "Settings…"
            }
            span { class: "toolbar-spacer" }
            button {
                r#type: "button",
                disabled: view.disabled(Capability::Result),
                onclick: move |_| send.call(EquationCommand::Result),
                "Insert current result"
            }
        }
    }
}

fn commands(view: &Snapshot, send: SendCommand, mut keep: Signal<bool>) -> Element {
    let busy = view.operation.is_some();
    rsx! {
        div {
            class: "equation-window-toolbar equation-commands",
            role: "toolbar",
            aria_label: "Equation editing",
            if view.mode == Mode::Edit {
                for (name, id, hint, action) in [
                    ("Cut", Some("EECutMnu"), "Cut (Ctrl+X)", EquationCommand::Cut),
                    ("Copy", Some("EECopyMnu"), "Copy selection or all (Ctrl+C)", EquationCommand::Copy),
                    ("Paste", Some("EEPasteMnu"), "Paste (Ctrl+V)", EquationCommand::Paste),
                    ("Select all", None, "Select all (Ctrl+A)", EquationCommand::SelectAll),
                ] {
                    button {
                        r#type: "button",
                        "data-command-id": id,
                        disabled: busy,
                        title: hint,
                        onclick: move |_| send.call(action),
                        "{name}"
                    }
                }
            } else {
                button {
                    r#type: "button",
                    "data-command-id": "EEInterpreterBtn",
                    disabled: view.disabled(Capability::Interpreter),
                    title: "Generate editable Interpreter source from all equations",
                    onclick: move |_| send.call(EquationCommand::Interpreter),
                    "Interpreter"
                }
                button {
                    r#type: "button",
                    "data-command-id": "EECpyBtn",
                    disabled: view.disabled(Capability::Drawing),
                    title: "Copy the drawing and equation source where supported",
                    onclick: move |_| send.call(EquationCommand::Drawing),
                    "Copy"
                }
            }
            span { class: "toolbar-spacer" }
            label {
                title: "Append successful results instead of replacing earlier generated lines",
                input {
                    r#type: "checkbox",
                    "data-command-id": "KeepresultsMnu",
                    checked: keep(),
                    disabled: busy,
                    onchange: move |event| {
                        keep.set(event.checked());
                        send.call(EquationCommand::KeepResults(event.checked()));
                    },
                }
                " Keep results"
            }
        }
    }
}

fn templates(busy: bool, send: SendCommand) -> Element {
    rsx! {
        div {
            class: "equation-window-toolbar equation-templates",
            role: "toolbar",
            aria_label: "Equation templates",
            for (name, id, action) in [
                ("Fraction", "EEFractBtn", Template::Fraction),
                ("Exponent", "EEExponBtn", Template::Exponent),
                ("Index", "EEIndxBtn", Template::Index),
                ("Special character", "EESpecBtn", Template::SpecialCharacter),
                ("Symbol", "EESymbolBtn", Template::Symbol),
                ("Anchor", "EEAnchorBtn", Template::Anchor),
            ] {
                button {
                    r#type: "button",
                    "data-command-id": id,
                    disabled: busy,
                    title: "Insert {name.to_lowercase()} at the caret",
                    onclick: move |_| send.call(EquationCommand::Template(action)),
                    "{name}"
                }
            }
        }
    }
}

fn render(view: &Snapshot, send: SendCommand) -> Element {
    let keep = use_signal(|| false);
    let busy = view.operation.is_some();
    let status = view.operation.map_or(
        match view.mode {
            Mode::Edit => "Edit mode",
            Mode::View => "View mode",
        },
        Operation::status,
    );
    let help = if view.available.contains(&Capability::Help) {
        "Open the TIARA wiki (F1)"
    } else {
        "Help is unavailable."
    };
    rsx! {
        {state::heading(&view.title, busy, send)}
        {tools(view, send)}
        {commands(view, send, keep)}
        if view.mode == Mode::Edit {
            {templates(busy, send)}
        }
        div { "data-rsx-slot": "document" }
        if !view.error.is_empty() {
            p {
                class: "dialog-error",
                role: "alert",
                "{view.error}"
            }
        }
        footer {
            span {
                role: "status",
                "{status}"
            }
            span { class: "toolbar-spacer" }
            button {
                r#type: "button",
                "data-command-id": "EEEquationEditorMnu",
                disabled: view.disabled(Capability::Help),
                title: help,
                onclick: move |_| send.call(EquationCommand::Help),
                "Help"
            }
            button {
                r#type: "button",
                onclick: move |_| send.call(EquationCommand::FocusSheet),
                "Focus schematic"
            }
            button {
                r#type: "button",
                disabled: busy,
                onclick: move |_| send.call(EquationCommand::Close),
                "Close"
            }
        }
    }
}
