//! Text entry controls. The memo slot keeps the browser's selection and IME session.
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;

crate::instrument_view!(TextDialog, Snapshot, Message, render);
crate::instrument_view!(TextDialogActions, Footer, Message, footer);

#[derive(Clone, Copy, Deserialize, PartialEq)]
enum Mode {
    View,
    Edit,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Border {
    None,
    Solid,
    Dotted,
}

#[derive(Clone, Serialize, Deserialize)]
struct Appearance {
    border: Border,
    background: Option<u32>,
    popup: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    properties: Option<Value>,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
enum Panel {
    Settings,
    Font,
    Color,
}

#[derive(Clone, Serialize, Deserialize)]
struct Frame {
    appearance: Appearance,
    color: u32,
    #[serde(default)]
    wrap: bool,
    #[serde(skip)]
    panel: Option<Panel>,
    #[serde(skip_serializing)]
    styled: bool,
}

#[derive(Deserialize)]
struct Point {
    x: f64,
    y: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    initial: Frame,
    at: Point,
    mode: Mode,
    available: bool,
    can_copy: bool,
    request: Option<Request>,
}

#[derive(Deserialize)]
struct Footer {
    busy: bool,
    editable: bool,
}

#[derive(Deserialize)]
struct Request {
    sequence: u32,
    action: Action,
}

#[derive(Deserialize)]
enum Action {
    WrapCommand,
    BorderCommand(Border),
    OpaqueCommand,
    TransparentCommand,
    PopupCommand,
    SettingsCommand,
    FontCommand,
    SettingsResponse(Option<Value>),
    ColorResponse(u32),
    SubmitQuery { body: String, format: Format },
}

#[derive(Clone, Copy, Serialize, Deserialize)]
enum Format {
    Plain,
    Tina,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum Submission {
    #[serde(rename = "accept")]
    Plain { body: String },
    #[serde(rename = "acceptEquation")]
    Equation { body: String },
    #[serde(rename = "acceptStyled")]
    Styled {
        body: String,
        format: Format,
        appearance: Appearance,
    },
}

#[derive(Clone, Copy, Serialize)]
enum Template {
    #[serde(rename = "insertFraction")]
    Fraction,
    #[serde(rename = "insertExponent")]
    Exponent,
    #[serde(rename = "insertSpecialCharacter")]
    SpecialCharacter,
    #[serde(rename = "insertIndex")]
    Index,
    #[serde(rename = "insertSymbol")]
    Symbol,
    #[serde(rename = "insertAnchor")]
    Anchor,
}

#[derive(Serialize)]
enum Message {
    EditCommand,
    ViewCommand,
    CopyAllCommand,
    InsertCommand(Template),
    FontCommand,
    SettingsCommand,
    FrameEvent {
        frame: Frame,
        panel: Option<Panel>,
        restore: bool,
    },
    SubmitCommand(Submission),
}

impl Frame {
    fn submit(&self, body: String, format: Format) -> Submission {
        if self.styled {
            Submission::Styled {
                body,
                format,
                appearance: self.appearance.clone(),
            }
        } else {
            match format {
                Format::Tina => Submission::Equation { body },
                Format::Plain => Submission::Plain { body },
            }
        }
    }

    fn update(&mut self, action: &Action) -> Message {
        let restore = matches!(
            action,
            Action::SettingsResponse(_) | Action::ColorResponse(_) | Action::WrapCommand
        );
        match action {
            Action::SubmitQuery { body, format } => {
                return Message::SubmitCommand(self.submit(body.clone(), *format));
            }
            Action::SettingsCommand => self.panel = Some(Panel::Settings),
            Action::FontCommand => self.panel = Some(Panel::Font),
            Action::WrapCommand => self.wrap = !self.wrap,
            Action::SettingsResponse(properties) => {
                if let Some(properties) = properties {
                    self.appearance.properties = Some(properties.clone());
                    self.styled = true;
                }
                self.panel = None;
            }
            Action::BorderCommand(border) => {
                self.appearance.border = *border;
                self.styled = true;
            }
            Action::OpaqueCommand => {
                self.appearance.background = Some(self.color);
                self.styled = true;
                self.panel = Some(Panel::Color);
            }
            Action::ColorResponse(color) => {
                self.color = *color;
                self.appearance.background = Some(*color);
                self.panel = None;
            }
            Action::TransparentCommand => {
                self.appearance.background = None;
                self.styled = true;
            }
            Action::PopupCommand => {
                self.appearance.popup = !self.appearance.popup;
                self.styled = true;
            }
        }
        Message::FrameEvent {
            frame: self.clone(),
            panel: self.panel,
            restore,
        }
    }
}

fn render(model: &Snapshot, send: Callback<Message>) -> Element {
    let mut frame = use_signal(|| model.initial.clone());
    let mut handled = use_signal(|| 0);
    let snapshot = use_context::<Signal<Snapshot>>();
    use_effect(move || {
        if let Some(request) = &snapshot.read().request
            && request.sequence != *handled.peek()
        {
            handled.set(request.sequence);
            let message = frame.write().update(&request.action);
            send.call(message);
        }
    });
    let state = frame.read();
    rsx! {
        div {
            class: "text-entry-tools",
            role: "group",
            aria_label: "Text tools",
            button {
                r#type: "button",
                aria_pressed: "{model.mode == Mode::View}",
                onclick: move |_| send.call(Message::ViewCommand),
                "View"
            }
            button {
                r#type: "button",
                aria_pressed: "{model.mode == Mode::Edit}",
                onclick: move |_| send.call(Message::EditCommand),
                "Edit"
            }
            if model.mode == Mode::Edit {
                {templates(model.available, send)}
            } else {
                button {
                    r#type: "button",
                    "data-command-id": "TDCopyBtn",
                    disabled: !model.can_copy,
                    title: if model.can_copy {"Copy the complete memo source"} else {"Copy requires the system clipboard service and an idle text entry."},
                    onclick: move |_| send.call(Message::CopyAllCommand),
                    "Copy to Clipboard"
                }
            }
        }
        div { "data-rsx-slot": "memo" }
        p { class: "dialog-hint",
            "Insert text at {model.at.x}, {model.at.y}. The text tools insert editable templates. View shows the drawing. "
            if state.wrap { " Wrap lines adds line breaks when you click OK." }
            if state.appearance.popup { " Hover over the note on the sheet to read its full text." }
        }
    }
}

fn templates(available: bool, send: Callback<Message>) -> Element {
    let tools = [
        ("Fraction", "FracBtn", Template::Fraction),
        ("Exponent", "ExpBtn", Template::Exponent),
        ("Special character", "SpecBtn", Template::SpecialCharacter),
        ("Index", "IndxBtn", Template::Index),
        ("Symbol", "SymbolBtn", Template::Symbol),
        ("Anchor", "AnchorBtn", Template::Anchor),
    ];
    rsx! {
        for (label, id, action) in tools {
            button {
                r#type: "button",
                disabled: !available,
                "data-command-id": id,
                title: "Insert {label.to_lowercase()} template at the caret",
                onclick: move |_| send.call(Message::InsertCommand(action)),
                "{label}"
            }
        }
        button {
            r#type: "button",
            disabled: true,
            title: "Action link is not supported yet.",
            "Action link"
        }
    }
}

fn footer(model: &Footer, send: Callback<Message>) -> Element {
    let disabled = model.busy || !model.editable;
    rsx! {
        fieldset {
            class: "text-entry-popup",
            disabled: model.busy,
            aria_label: "Text popup commands",
            div { "data-rsx-slot": "menu" }
        }
        button {
            r#type: "button",
            disabled,
            onclick: move |_| send.call(Message::FontCommand),
            "Font"
        }
        button {
            r#type: "button",
            disabled,
            aria_label: "Text properties",
            onclick: move |_| send.call(Message::SettingsCommand),
            "…"
        }
    }
}
