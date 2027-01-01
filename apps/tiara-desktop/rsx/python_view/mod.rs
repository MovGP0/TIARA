//! Python workspace and terminal. The shell session owns scripts, files and execution.
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsCast;
use web_sys::HtmlTextAreaElement;

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
enum Mode {
    Normal,
    NodalSolver,
    NodalResistance,
}

impl Mode {
    const fn value(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::NodalSolver => "nodalSolver",
            Self::NodalResistance => "nodalResistance",
        }
    }

    const fn notice(self) -> &'static str {
        match self {
            Self::Normal => "Run only trusted code. Scripts have access to your files.",
            Self::NodalSolver => "CSV input requires the configured nodal solver.",
            Self::NodalResistance => "CSV input requires the configured nodal resistance tool.",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Pending {
    File,
    Running,
    Stopping,
    Placing,
}

#[derive(Deserialize)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent session and window properties."
)]
struct View {
    active: bool,
    floating: bool,
    inline: bool,
    mode: Mode,
    source: String,
    expanded: bool,
    pending: Option<Pending>,
    oversized: bool,
    editable: bool,
    updating: bool,
    interpreter: String,
    version: String,
    error: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum FileAction {
    New,
    Open,
    Save,
    SaveAs,
    Terminal,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum ShellCommand {
    Run,
    Stop,
    Place,
    Help,
    Close,
    Settings,
    Clear,
    Copy {
        value: String,
    },
    Enlarge,
    Command,
    Input {
        value: String,
    },
    Expanded {
        value: bool,
    },
    File {
        action: FileAction,
        #[serde(skip_serializing_if = "Option::is_none")]
        target: Option<Mode>,
        #[serde(skip_serializing_if = "Option::is_none")]
        example: Option<bool>,
    },
    Menus {
        value: Vec<Menu>,
    },
}

const fn file(action: FileAction) -> ShellCommand {
    ShellCommand::File {
        action,
        target: None,
        example: None,
    }
}

#[derive(Serialize)]
struct Menu {
    label: &'static str,
    items: Vec<Item>,
}

#[derive(Serialize)]
struct Item {
    label: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    shortcut: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    checked: Option<bool>,
    disabled: bool,
    command: ShellCommand,
}

const fn item(
    label: &'static str,
    shortcut: Option<&'static str>,
    disabled: bool,
    command: ShellCommand,
) -> Item {
    Item {
        label,
        shortcut,
        checked: None,
        disabled,
        command,
    }
}

#[derive(Clone, Copy, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent menu enablement and display flags."
)]
struct MenuState {
    pending: Option<Pending>,
    oversized: bool,
    empty: bool,
    expanded: bool,
    floating: bool,
}

impl MenuState {
    const fn cannot_run(self) -> bool {
        self.pending.is_some() || self.oversized || self.empty
    }

    fn menus(self) -> Vec<Menu> {
        let busy = self.pending.is_some();
        let save_disabled = busy || self.oversized;
        let close = if self.floating {
            "Dock in main window"
        } else {
            "Close tab"
        };
        vec![
            Menu {
                label: "File",
                items: vec![
                    item("New script", Some("Ctrl+N"), busy, file(FileAction::New)),
                    item("Open…", Some("Ctrl+O"), busy, file(FileAction::Open)),
                    item(
                        "Save",
                        Some("Ctrl+S"),
                        save_disabled,
                        file(FileAction::Save),
                    ),
                    item(
                        "Save as…",
                        Some("Ctrl+Shift+S"),
                        save_disabled,
                        file(FileAction::SaveAs),
                    ),
                    item(close, Some("Ctrl+W"), false, ShellCommand::Close),
                ],
            },
            Menu {
                label: "View",
                items: vec![
                    Item {
                        checked: Some(self.expanded),
                        ..item(
                            "Terminal",
                            None,
                            false,
                            ShellCommand::Expanded {
                                value: !self.expanded,
                            },
                        )
                    },
                    item(
                        "Editor settings…",
                        Some("Ctrl+,"),
                        false,
                        ShellCommand::Settings,
                    ),
                ],
            },
            Menu {
                label: "Run",
                items: vec![
                    item(
                        "Run script",
                        Some("F5"),
                        self.cannot_run(),
                        ShellCommand::Run,
                    ),
                    item(
                        "Stop",
                        None,
                        self.pending != Some(Pending::Running),
                        ShellCommand::Stop,
                    ),
                ],
            },
            Menu {
                label: "Help",
                items: vec![item("Python Shell", Some("F1"), false, ShellCommand::Help)],
            },
        ]
    }
}

crate::instrument_view!(PythonView, View, ShellCommand, render);

fn render(view: &View, send: Callback<ShellCommand>) -> Element {
    let menu = MenuState {
        pending: view.pending,
        oversized: view.oversized,
        expanded: view.expanded,
        floating: view.floating,
        empty: view.source.trim().is_empty(),
    };
    use_effect(use_reactive((&menu,), move |(menu,)| {
        send.call(ShellCommand::Menus {
            value: menu.menus(),
        });
    }));
    let error = if view.oversized {
        "The source exceeds 1 MiB."
    } else {
        &view.error
    };
    rsx! {
        section {
            class: "python-shell",
            role: "tabpanel",
            aria_label: "Python Shell",
            id: "python-editor",
            hidden: !view.active,
            {toolbar(view, menu, send)}
            div { "data-rsx-slot": "split" }
            div {
                class: "py-notice",
                span {
                    class: "py-version",
                    title: "{view.interpreter}",
                    "{view.version}"
                }
                span { {view.mode.notice()} }
                if view.floating {
                    span { "Dock to place on the schematic." }
                } else if !view.editable {
                    span { "Activate the original editable sheet to place this script." }
                }
            }
            if !error.is_empty() {
                p {
                    class: "dialog-error",
                    role: "alert",
                    "{error}"
                }
            }
            div { "data-rsx-slot": "dialogs" }
        }
    }
}

fn toolbar(view: &View, menu: MenuState, send: Callback<ShellCommand>) -> Element {
    let busy = view.pending.is_some();
    let python = view.mode == Mode::Normal;
    let mode = view.mode;
    rsx! {
        div {
            class: "py-controls py-files",
            if view.inline { div { "data-rsx-slot": "menu" } }
            if matches!(view.pending, Some(Pending::Running | Pending::Stopping)) {
                button {
                    class: "primary",
                    r#type: "button",
                    disabled: view.pending == Some(Pending::Stopping),
                    onclick: move |_| send.call(ShellCommand::Stop),
                    "Stop"
                }
            } else {
                button {
                    class: "primary",
                    r#type: "button",
                    disabled: menu.cannot_run(),
                    onclick: move |_| send.call(ShellCommand::Run),
                    span { aria_hidden: "true", "▶ " }
                    "Run "
                    kbd { "F5" }
                }
            }
            select {
                disabled: busy,
                aria_label: "Mode",
                value: mode.value(),
                onchange: move |event| {
                    let target = match event.value().as_str() {
                        "normal" => Mode::Normal,
                        "nodalSolver" => Mode::NodalSolver,
                        "nodalResistance" => Mode::NodalResistance,
                        _ => return,
                    };
                    // A dirty script can cancel this switch before the session accepts it.
                    if let Some(select) = event.as_web_event().target()
                        .and_then(|el| el.dyn_into::<web_sys::HtmlSelectElement>().ok())
                    {
                        select.set_value(mode.value());
                    }
                    send.call(ShellCommand::File {
                        action: FileAction::New,
                        target: Some(target),
                        example: None,
                    });
                },
                for (kind, label) in [(Mode::Normal, "Python"), (Mode::NodalSolver, "Nodal solver"), (Mode::NodalResistance, "Nodal resistance")] {
                    option {
                        value: kind.value(),
                        selected: kind == mode,
                        "{label}"
                    }
                }
            }
            button {
                r#type: "button",
                disabled: busy || view.oversized,
                title: "Ctrl+S",
                onclick: move |_| send.call(file(FileAction::Save)),
                "Save"
            }
            if python && !view.floating {
                button {
                    r#type: "button",
                    disabled: menu.cannot_run() || !view.editable,
                    onclick: move |_| send.call(ShellCommand::Place),
                    if view.updating { "Update schematic" } else { "Place on schematic" }
                }
            }
            span { class: "toolbar-spacer" }
            if python {
                button {
                    disabled: busy,
                    class: "py-example",
                    r#type: "button",
                    onclick: move |_| send.call(ShellCommand::File {
                        action: FileAction::New,
                        target: Some(mode),
                        example: Some(true),
                    }),
                    "Voltage divider example"
                }
            }
            button {
                r#type: "button",
                title: "Editor settings (Ctrl+,)",
                onclick: move |_| send.call(ShellCommand::Settings),
                "Settings"
            }
        }
    }
}

#[derive(Deserialize)]
struct Font {
    family: String,
    size: f64,
}

#[derive(Deserialize)]
struct Terminal {
    active: bool,
    expanded: bool,
    font: Font,
    history: String,
    input: String,
    image: String,
    pending: Option<Pending>,
}

crate::instrument_view!(PythonTerminal, Terminal, ShellCommand, terminal);

type Field = Signal<Option<HtmlTextAreaElement>>;

fn terminal(view: &Terminal, send: Callback<ShellCommand>) -> Element {
    let mut field: Field = use_signal(|| None);
    let snapshot = use_context::<Signal<Terminal>>();
    let running = matches!(view.pending, Some(Pending::Running | Pending::Stopping));
    let busy = view.pending.is_some();
    let boundary = u32::try_from(view.history.encode_utf16().count()).unwrap_or(u32::MAX);
    use_effect(use_reactive(
        (&view.history, &running, &view.expanded, &view.active),
        move |_| {
            if let Some(area) = field.read().as_ref() {
                let end = area.text_length();
                let _ = area.set_selection_range(end, end);
                area.set_scroll_top(area.scroll_height());
            }
        },
    ));
    rsx! {
        {terminal_toolbar(view, field, send)}
        div {
            class: "py-terminal",
            hidden: !view.expanded,
            textarea {
                aria_label: "Terminal",
                spellcheck: "false",
                readonly: busy,
                font_family: "{view.font.family}, monospace",
                font_size: "{view.font.size}px",
                value: "{view.history}{view.input}",
                onmounted: move |event| {
                    field.set(event.as_web_event().dyn_into::<HtmlTextAreaElement>().ok());
                },
                oninput: move |event| {
                    let text = event.value();
                    let view = snapshot.read();
                    if let Some(input) = text.strip_prefix(&view.history) {
                        send.call(ShellCommand::Input { value: input.into() });
                    } else if let Some(area) = field.peek().as_ref() {
                        area.set_value(&format!("{}{}", view.history, view.input));
                    }
                },
                onkeydown: move |event| {
                    if !busy {
                        terminal_key(&event, boundary, field, send);
                    }
                },
            }
            if !view.image.is_empty() {
                button {
                    class: "py-thumbnail",
                    r#type: "button",
                    onclick: move |_| send.call(ShellCommand::Enlarge),
                    title: "Enlarge PyImage.png",
                    img {
                        src: "{view.image}",
                        alt: "Python result",
                    }
                }
            }
        }
    }
}

fn terminal_key(event: &KeyboardEvent, boundary: u32, field: Field, send: Callback<ShellCommand>) {
    let native = event.as_web_event();
    if native.is_composing() || native.shift_key() {
        return;
    }
    let area = field.peek();
    let Some(area) = area.as_ref() else { return };
    let Ok(Some(start)) = area.selection_start() else {
        return;
    };
    match event.key() {
        Key::Backspace | Key::ArrowLeft
            if start == boundary && area.selection_end().ok().flatten() == Some(boundary) =>
        {
            event.prevent_default();
        }
        Key::Enter => {
            event.prevent_default();
            if start >= boundary && !native.repeat() {
                send.call(ShellCommand::Command);
            }
        }
        _ => {}
    }
}

fn select_all(field: Field) {
    if let Some(area) = field.peek().as_ref() {
        let _ = area.focus();
        area.select();
    }
}

fn terminal_toolbar(view: &Terminal, field: Field, send: Callback<ShellCommand>) -> Element {
    let busy = view.pending.is_some();
    let status = match view.pending {
        Some(Pending::Running) => "Running · 60 s limit",
        Some(Pending::Stopping) => "Stopping…",
        _ => "Each command runs in a new process.",
    };
    let expanded = view.expanded;
    rsx! {
        div {
            class: "py-controls py-output",
            h3 { "Terminal" }
            span { role: "status", "{status}" }
            if expanded {
                button {
                    r#type: "button",
                    disabled: busy,
                    onclick: move |_| {
                        send.call(ShellCommand::Clear);
                        if let Some(area) = field.peek().as_ref() {
                            let _ = area.focus();
                        }
                    },
                    "Clear"
                }
                button {
                    r#type: "button",
                    onclick: move |_| select_all(field),
                    "Select all"
                }
                button {
                    r#type: "button",
                    onclick: move |_| {
                        select_all(field);
                        if let Some(area) = field.peek().as_ref() {
                            send.call(ShellCommand::Copy { value: area.value() });
                        }
                    },
                    "Copy all"
                }
                button {
                    r#type: "button",
                    disabled: busy,
                    onclick: move |_| send.call(file(FileAction::Terminal)),
                    "Save output…"
                }
            }
            button {
                r#type: "button",
                onclick: move |_| send.call(ShellCommand::Expanded { value: !expanded }),
                aria_expanded: expanded,
                aria_label: if expanded { "Collapse terminal" } else { "Expand terminal" },
                if expanded { "⌄" } else { "⌃" }
            }
        }
    }
}

fn shortcut(event: &web_sys::KeyboardEvent, pending: bool) -> Option<ShellCommand> {
    if event.default_prevented() || event.is_composing() || event.alt_key() {
        return None;
    }
    let key = event.key();
    let command = match key.as_str() {
        "F1" => ShellCommand::Help,
        "F5" => ShellCommand::Run,
        _ if event.ctrl_key() || event.meta_key() => {
            let action = match key.to_ascii_lowercase().as_str() {
                "w" => ShellCommand::Close,
                "," => ShellCommand::Settings,
                "s" if event.shift_key() => file(FileAction::SaveAs),
                "s" => file(FileAction::Save),
                "n" => file(FileAction::New),
                "o" => file(FileAction::Open),
                _ => return None,
            };
            event.prevent_default();
            return (!(pending || event.repeat())).then_some(action);
        }
        _ => return None,
    };
    event.prevent_default();
    (!event.repeat()).then_some(command)
}

#[wasm_bindgen::prelude::wasm_bindgen]
pub fn python_shortcut(
    event: &web_sys::KeyboardEvent,
    pending: bool,
) -> Result<Option<String>, wasm_bindgen::JsError> {
    Ok(shortcut(event, pending)
        .as_ref()
        .map(serde_json::to_string)
        .transpose()?)
}
