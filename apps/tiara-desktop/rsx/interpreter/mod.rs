//! Interpreter editing session and modeless program window.
mod controller;
mod source;
mod window;
use controller::{Controller, Decision, HostCommand, SearchMode};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;
use wasm_bindgen::prelude::{JsError, wasm_bindgen};

crate::instrument_view!(InterpreterWindow, View, InterpreterCommand, render);

#[derive(Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Direction {
    #[default]
    None,
    Forward,
    Backward,
}

// Textareas report UTF-16 offsets. Interpreter columns count Unicode scalars.
#[derive(Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
struct Range {
    start: usize,
    end: usize,
    direction: Direction,
}

impl Range {
    const fn at(start: usize, length: usize) -> Self {
        Self {
            start,
            end: start + length,
            direction: Direction::None,
        }
    }
}

fn display_position(text: &[u16]) -> (usize, usize) {
    let mut lines = text.split(|&unit| unit == 10);
    let column =
        char::decode_utf16(lines.next_back().unwrap_or_default().iter().copied()).count() + 1;
    (lines.count() + 1, column)
}

fn diagnostic_offset(text: &[u16], line: usize, column: usize) -> usize {
    let mut start = 0;
    for _ in 1..line {
        let Some(next) = text[start..].iter().position(|&unit| unit == 10) else {
            break;
        };
        start += next + 1;
    }
    let row = text[start..].iter().copied().take_while(|&unit| unit != 10);
    start
        + char::decode_utf16(row)
            .take(column.saturating_sub(1))
            .map(|symbol| symbol.map_or(1, char::len_utf16))
            .sum::<usize>()
}

#[derive(Default)]
struct Draft {
    text: Vec<u16>,
    range: Range,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent options from the shared search dialog"
)]
struct Search {
    term: String,
    replacement: String,
    backward: bool,
    match_case: bool,
    words: bool,
    caret: bool,
    selected: bool,
}

struct Scan {
    remaining: std::vec::IntoIter<usize>,
    shift: isize,
}

#[derive(Deserialize)]
struct Diagnostic {
    line: usize,
    column: usize,
    message: String,
}

#[derive(Deserialize)]
#[serde(tag = "type")]
enum EditorEvent {
    InputEvent {
        source: String,
        range: Range,
    },
    SelectionEvent {
        range: Range,
    },
    InsertCommand {
        text: String,
    },
    ActionCommand {
        action: Action,
    },
    GeneratedEvent {
        source: String,
        modal: bool,
    },
    ReadyEvent,
    DecisionCommand {
        choice: Decision,
    },
    PreparedEvent,
    CompletedEvent,
    StopFailedEvent {
        message: String,
    },
    CancelSearchCommand,
    InstallEvent {
        source: String,
        path: String,
    },
    SavedEvent {
        path: String,
    },
    DrawingEvent,
    NumericalEvent,
    AppliedEvent,
    RunResponse {
        output: String,
        diagnostic: Option<Diagnostic>,
    },
    ErrorEvent {
        message: String,
    },
    MatchEvent {
        search: Option<Search>,
        positions: Vec<usize>,
    },
    ReplaceCommand {
        answer: Answer,
    },
}

#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
enum Answer {
    Yes,
    No,
    All,
    Cancel,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent availability and selection flags for the host"
)]
struct EditorResponse<'a> {
    operation: &'static str,
    can_stop: bool,
    prompt: Option<&'static str>,
    searching: Option<SearchMode>,
    menu: MenuState,
    source: String,
    range: Range,
    caret: usize,
    path: &'a str,
    filename: &'a str,
    dirty: bool,
    show_symbols: bool,
    status: &'a str,
    error: &'a str,
    result: &'a str,
    scanning: bool,
    search: &'a Search,
    terms: &'a [String],
    replacements: &'a [String],
    row: usize,
    column: usize,
    lines: usize,
}

#[derive(Default)]
#[wasm_bindgen]
pub struct InterpreterSession {
    controller: Controller,
    draft: Draft,
    undo: Vec<Draft>,
    redo: Vec<Draft>,
    caret: usize,
    saved: Vec<u16>,
    path: String,
    preferences_changed: bool,
    show_symbols: bool,
    status: &'static str,
    error: String,
    result: String,
    scan: Option<Scan>,
    search: Search,
    terms: Vec<String>,
    replacements: Vec<String>,
}

fn remember(items: &mut Vec<String>, value: &str) {
    if !value.is_empty() {
        items.retain(|item| item != value);
        items.insert(0, value.to_owned());
        items.truncate(10);
    }
}

impl InterpreterSession {
    fn response(&self) -> EditorResponse<'_> {
        let Draft { text, range } = &self.draft;
        let offset = if range.direction == Direction::Backward {
            range.start
        } else {
            range.end
        };
        let (row, column) = display_position(&text[..offset]);
        EditorResponse {
            operation: self.controller.operation(),
            can_stop: self.controller.can_stop(),
            prompt: self.controller.prompt(),
            searching: self.controller.search_mode(),
            menu: MenuState {
                busy: !self.controller.operation().is_empty(),
                can_stop: self.controller.can_stop(),
                can_undo: !self.undo.is_empty(),
                can_redo: !self.redo.is_empty(),
                selected: range.start != range.end,
                symbols: self.show_symbols,
                again: !self.search.term.is_empty(),
            },
            source: String::from_utf16_lossy(text),
            range: *range,
            caret: self.caret,
            path: &self.path,
            filename: self
                .path
                .rsplit(['/', '\\'])
                .next()
                .filter(|name| !name.is_empty())
                .unwrap_or("noname.ipr"),
            dirty: self.preferences_changed || self.saved != *text,
            show_symbols: self.show_symbols,
            status: self.status,
            error: &self.error,
            result: &self.result,
            scanning: self.scan.is_some(),
            search: &self.search,
            terms: &self.terms,
            replacements: &self.replacements,
            row,
            column,
            lines: text.split(|&unit| unit == 10).count(),
        }
    }

    fn edited(&mut self) {
        self.status = "Editing commands";
        self.result.clear();
        self.error.clear();
    }

    const fn select(&mut self, range: Range) {
        self.draft.range = range;
        self.caret += 1;
    }

    fn input(&mut self, text: Vec<u16>, range: Range) {
        if text == self.draft.text {
            self.draft.range = range;
        } else {
            self.undo
                .push(std::mem::replace(&mut self.draft, Draft { text, range }));
            self.redo.clear();
        }
        self.edited();
    }

    fn insert(&mut self, value: &[u16]) {
        let Draft { text, range } = &self.draft;
        let mut next = text[..range.start].to_vec();
        next.extend_from_slice(value);
        let after = Range::at(next.len(), 0);
        next.extend_from_slice(&text[range.end..]);
        self.input(next, after);
        self.select(after);
    }

    fn history(&mut self, redo: bool) {
        let (from, to) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        if let Some(previous) = from.pop() {
            to.push(std::mem::replace(&mut self.draft, previous));
            self.edited();
            self.caret += 1;
        }
    }

    fn find(&mut self, search: Option<Search>, positions: Vec<usize>, replace: bool) {
        let backward = search.as_ref().is_some_and(|s| s.backward);
        if let Some(parameters) = search {
            self.search = parameters;
        }
        remember(&mut self.terms, &self.search.term);
        if replace {
            remember(&mut self.replacements, &self.search.replacement);
        }
        let mut remaining = positions.into_iter();
        if let Some(start) = remaining.next() {
            self.select(Range::at(start, self.search.term.encode_utf16().count()));
            self.status = "Match found";
            if replace {
                self.scan = Some(Scan {
                    remaining,
                    shift: 0,
                });
            }
        } else {
            let range = self.draft.range;
            self.select(Range::at(if backward { range.start } else { range.end }, 0));
            self.status = "No match";
        }
    }

    fn replace_all(&mut self, scan: &Scan, length: usize, replacement: &[u16]) {
        let count = scan.remaining.len() + 1;
        let source = &self.draft.text;
        let size = source
            .len()
            .saturating_sub(count.saturating_mul(length))
            .saturating_add(count.saturating_mul(replacement.len()));
        if size > 4 * 1024 * 1024 {
            self.error = "Replacing all matches would exceed the 4 MiB program limit.".into();
            return;
        }
        let mut positions = std::iter::once(self.draft.range.start)
            .chain(
                scan.remaining
                    .as_slice()
                    .iter()
                    .map(|pos| pos.saturating_add_signed(scan.shift)),
            )
            .collect::<Vec<_>>();
        if self.search.backward {
            positions.reverse();
        }
        let mut after = 0;
        let mut cursor = 0;
        let mut result = Vec::with_capacity(size);
        for at in positions {
            result.extend_from_slice(&source[cursor..at]);
            result.extend_from_slice(replacement);
            if !self.search.backward || cursor == 0 {
                after = result.len();
            }
            cursor = at + length;
        }
        result.extend_from_slice(&source[cursor..]);
        self.input(result, Range::at(after, 0));
        self.caret += 1;
    }

    fn confirm(&mut self, answer: Answer) {
        let Some(mut scan) = self.scan.take() else {
            return;
        };
        let length = self.search.term.encode_utf16().count();
        let replacement: Vec<_> = self.search.replacement.encode_utf16().collect();
        match answer {
            Answer::Cancel => return,
            Answer::All => return self.replace_all(&scan, length, &replacement),
            Answer::Yes => {
                self.insert(&replacement);
                if !self.search.backward {
                    scan.shift = scan
                        .shift
                        .saturating_add_unsigned(replacement.len())
                        .saturating_sub_unsigned(length);
                }
            }
            Answer::No => {}
        }
        if let Some(next) = scan.remaining.next() {
            self.select(Range::at(next.saturating_add_signed(scan.shift), length));
            self.scan = Some(scan);
        }
    }

    fn diagnostic(&mut self, issue: &Diagnostic, partial: bool) {
        let Draft { text, range } = &self.draft;
        let selection = if partial {
            range.start..range.end
        } else {
            0..text.len()
        };
        let offset =
            selection.start + diagnostic_offset(&text[selection], issue.line, issue.column);
        let (line, column) = display_position(&text[..offset]);
        self.error = format!("Line {line}, column {column} · {}", issue.message);
        self.select(Range::at(offset, 0));
    }

    fn apply(&mut self, event: EditorEvent) -> Option<HostCommand> {
        match event {
            EditorEvent::InputEvent { source, range } => {
                self.input(source.encode_utf16().collect(), range);
            }
            EditorEvent::SelectionEvent { range } => {
                if range.start <= range.end && range.end <= self.draft.text.len() {
                    self.draft.range = range;
                }
            }
            EditorEvent::InsertCommand { text } => {
                self.insert(&normalize(&text).encode_utf16().collect::<Vec<_>>());
            }
            EditorEvent::ActionCommand { action } => return self.action(action),
            EditorEvent::GeneratedEvent { source, modal } => return self.generated(source, modal),
            EditorEvent::ReadyEvent => self.resume_translation(),
            EditorEvent::DecisionCommand { choice } => return self.decide(choice),
            EditorEvent::PreparedEvent => self.prepared(),
            EditorEvent::CompletedEvent => self.controller.completed(),
            EditorEvent::StopFailedEvent { message } => {
                self.error = message;
                self.controller.stop_failed();
            }
            EditorEvent::CancelSearchCommand => {
                self.controller.end_search();
            }
            EditorEvent::InstallEvent { source, path } => {
                self.draft = Draft {
                    text: normalize(&source).encode_utf16().collect(),
                    range: Range::default(),
                };
                self.undo.clear();
                self.redo.clear();
                self.path = path;
                self.saved.clear();
                if !self.path.is_empty() {
                    self.saved.clone_from(&self.draft.text);
                }
                self.preferences_changed = false;
                self.caret += 1;
                self.edited();
            }
            EditorEvent::SavedEvent { path } => {
                self.saved.clone_from(&self.draft.text);
                self.path = path;
                self.preferences_changed = false;
                self.status = "Saved";
            }
            EditorEvent::DrawingEvent => {
                self.preferences_changed = true;
                self.status = "Drawing preferences updated";
            }
            EditorEvent::NumericalEvent => {
                self.preferences_changed = true;
                self.result.clear();
                self.status = "Numerical settings updated";
            }
            EditorEvent::AppliedEvent => self.status = "Component values applied",
            EditorEvent::RunResponse { output, diagnostic } => self.finish_run(output, diagnostic),
            EditorEvent::ErrorEvent { message } => self.error = message,
            EditorEvent::MatchEvent { search, positions } => {
                let replace = self.controller.end_search();
                self.find(search, positions, replace);
            }
            EditorEvent::ReplaceCommand { answer } => self.confirm(answer),
        }
        None
    }
}

fn normalize(source: &str) -> String {
    source.replace("\r\n", "\n").replace('\r', "\n")
}

#[derive(Serialize)]
struct DispatchResponse<'a> {
    editor: EditorResponse<'a>,
    command: Option<HostCommand>,
}

#[wasm_bindgen]
impl InterpreterSession {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            status: "Editing commands",
            ..Self::default()
        }
    }

    pub fn dispatch(&mut self, input: &str) -> Result<String, JsError> {
        let command =
            serde_json::from_str::<Option<EditorEvent>>(input)?.and_then(|event| self.apply(event));
        Ok(serde_json::to_string(&DispatchResponse {
            editor: self.response(),
            command,
        })?)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Editor {
    source: String,
    caret: usize,
    range: Range,
    path: String,
    filename: String,
    dirty: bool,
    show_symbols: bool,
    status: String,
    error: String,
    result: String,
    row: usize,
    column: usize,
    lines: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct View {
    visible: bool,
    activation: usize,
    editor: Editor,
    menu: MenuState,
    operation: String,
    #[serde(default)]
    help_available: bool,
    name: String,
    symbol_error: String,
    symbols_loaded: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent command availability flags"
)]
#[serde(rename_all = "camelCase")]
struct MenuState {
    busy: bool,
    can_stop: bool,
    can_undo: bool,
    can_redo: bool,
    selected: bool,
    symbols: bool,
    again: bool,
}

#[derive(Serialize)]
struct Menu {
    id: &'static str,
    label: &'static str,
    items: Vec<Item>,
}

#[derive(Serialize)]
struct Item {
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<&'static str>,
    label: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    shortcut: Option<&'static str>,
    disabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    checked: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    accelerator: Option<u8>,
    action: Action,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
enum Action {
    New,
    Open,
    Save,
    SaveAs,
    Close,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    Delete,
    SelectAll,
    Symbols,
    Find,
    Again,
    Replace,
    Run,
    RunMenu,
    Evaluate,
    Stop,
    Numerical,
    Drawing,
    Help,
    Refresh,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum InterpreterCommand {
    MountedEvent,
    InputEvent { source: String, range: Range },
    SelectionEvent { range: Range },
    ActionCommand { action: Action },
    MenusResponse { menus: Vec<Menu> },
}

impl MenuState {
    fn menus(self) -> Vec<Menu> {
        use self::Action::{
            Again, Close, Copy, Cut, Delete, Drawing, Evaluate, Find, New, Numerical, Open, Paste,
            Redo, Replace, RunMenu, Save, SaveAs, SelectAll, Stop, Symbols, Undo,
        };
        let item = |action, id, label, shortcut| Item {
            id,
            label,
            shortcut,
            disabled: match action {
                Stop => !self.can_stop,
                Undo => self.busy || !self.can_undo,
                Redo => self.busy || !self.can_redo,
                Cut | Copy | Delete => self.busy || !self.selected,
                Again => self.busy || !self.again,
                _ => self.busy,
            },
            checked: matches!(action, Symbols).then_some(self.symbols),
            accelerator: matches!(action, Drawing | Numerical).then_some(0),
            action,
        };
        vec![
            Menu {
                id: "mFile",
                label: "File",
                items: vec![
                    item(New, Some("miNew"), "New", Some("Ctrl+N")),
                    item(Open, Some("miOpen"), "Open…", Some("Ctrl+O")),
                    item(Save, Some("miSave"), "Save", Some("Ctrl+S")),
                    item(SaveAs, Some("miSaveAs"), "Save As…", Some("Ctrl+Shift+S")),
                    item(Close, Some("miClose"), "Close Interpreter", None),
                ],
            },
            Menu {
                id: "mEdit",
                label: "Edit",
                items: vec![
                    item(Undo, Some("miUndo"), "Undo", Some("Ctrl+Z")),
                    item(Redo, None, "Redo", Some("Ctrl+Y")),
                    item(Cut, Some("miCut"), "Cut", Some("Ctrl+X")),
                    item(Copy, Some("miCopy"), "Copy", Some("Ctrl+C")),
                    item(Paste, Some("miPaste"), "Paste", Some("Ctrl+V")),
                    item(Delete, Some("miDelete"), "Delete", Some("Ctrl+Delete")),
                    item(SelectAll, Some("miSelectAll"), "Select All", Some("Ctrl+A")),
                    item(Symbols, Some("miSymbols"), "Symbols", None),
                    item(Find, Some("miFind"), "Find…", Some("Ctrl+F")),
                    item(Again, Some("miSearchAgain"), "Search Again", Some("F3")),
                    item(Replace, Some("miReplace"), "Replace…", Some("Ctrl+R")),
                ],
            },
            Menu {
                id: "mRun",
                label: "Run",
                items: vec![
                    item(RunMenu, Some("miRun"), "Run", Some("F9")),
                    item(Evaluate, None, "Evaluate", None),
                    item(Stop, None, "Stop", None),
                ],
            },
            Menu {
                id: "miSettings",
                label: "Settings",
                items: vec![
                    item(
                        Numerical,
                        Some("miNumericalFormat"),
                        "Numerical format & Precisions…",
                        None,
                    ),
                    item(Drawing, Some("miDrawing"), "Drawing Preferences…", None),
                ],
            },
        ]
    }
}

fn toolbar(view: &View, send: Callback<InterpreterCommand>) -> Element {
    let busy = view.menu.busy;
    rsx! {
        div {
            class: "interpreter-tools",
            role: "toolbar",
            aria_label: "Interpreter tools",
            div { "data-rsx-slot": "menu" }
            span { class: "interpreter-divider" }
            for (action, id, label) in [
                (Action::New, Some("sbFileNew"), "New"),
                (Action::Open, Some("sbFileOpen"), "Open…"),
                (Action::Save, Some("sbFileSave"), "Save"),
                (Action::SaveAs, None, "Save As…"),
            ] {
                button {
                    r#type: "button",
                    "data-command-id": id,
                    disabled: busy,
                    onclick: move |_| send.call(InterpreterCommand::ActionCommand { action }),
                    "{label}"
                }
            }
            span { class: "toolbar-spacer" }
            button {
                r#type: "button",
                "data-command-id": "sbSymbols",
                title: "Show circuit variables and analysis functions",
                aria_expanded: "{view.editor.show_symbols}",
                disabled: busy,
                onclick: move |_| send.call(InterpreterCommand::ActionCommand { action: Action::Symbols }),
                "Symbols"
            }
            button {
                r#type: "button",
                "data-command-id": "sbRun",
                title: "Run the program (F9)",
                disabled: busy,
                onclick: move |_| send.call(InterpreterCommand::ActionCommand { action: Action::Run }),
                "Run"
            }
            button {
                r#type: "button",
                title: "Evaluate the selection or the whole expression",
                disabled: busy,
                onclick: move |_| send.call(InterpreterCommand::ActionCommand { action: Action::Evaluate }),
                "Evaluate"
            }
            button {
                r#type: "button",
                disabled: !view.menu.can_stop,
                onclick: move |_| send.call(InterpreterCommand::ActionCommand { action: Action::Stop }),
                "Stop"
            }
            button {
                r#type: "button",
                "data-command-id": "miHelp",
                disabled: busy || !view.help_available,
                title: if view.help_available { "Open the TIARA wiki (F1)" } else { "Help is unavailable." },
                onclick: move |_| send.call(InterpreterCommand::ActionCommand { action: Action::Help }),
                "Help"
            }
        }
    }
}

fn symbols(view: &View, send: Callback<InterpreterCommand>) -> Element {
    rsx! {
        aside {
            class: "interpreter-symbol-panel",
            aria_label: "Symbol table",
            div {
                h3 {
                    title: "{view.name}",
                    if view.name.is_empty() { "Active circuit" } else { "{view.name}" }
                }
                button {
                    r#type: "button",
                    disabled: view.menu.busy,
                    onclick: move |_| send.call(InterpreterCommand::ActionCommand { action: Action::Refresh }),
                    "Refresh"
                }
            }
            if !view.symbol_error.is_empty() {
                p { role: "alert", "{view.symbol_error}" }
            } else if view.symbols_loaded {
                div { "data-rsx-slot": "symbols" }
            } else {
                p { "Loading symbols…" }
            }
        }
    }
}

fn render(view: &View, send: Callback<InterpreterCommand>) -> Element {
    let editor = &view.editor;
    use_effect(use_reactive((&view.menu,), move |(menu,)| {
        send.call(InterpreterCommand::MenusResponse {
            menus: menu.menus(),
        });
    }));
    let drag = use_signal(|| [0, 0]);
    let busy = view.menu.busy;
    let help = view.help_available;
    let gutter = (2..=editor.lines).fold(String::from("1"), |mut lines, row| {
        let _ = write!(lines, "\n{row}");
        lines
    });
    let source = source::render(view, send, gutter);
    rsx! {
        section {
            onkeydown: move |event| window::shortcut(&event, busy, help, send),
            class: if editor.show_symbols { "interpreter-window island with-symbols" } else { "interpreter-window island" },
            hidden: !view.visible,
            role: "dialog",
            aria_modal: "false",
            aria_label: "Interpreter",
            aria_busy: "{view.menu.busy}",
        header {
            onpointerdown: move |event| window::down(&event, drag),
            onpointermove: move |event| window::moved(&event, drag),
            tabindex: "0",
            aria_label: "Move Interpreter",
            h2 { "Interpreter" }
            span {
                title: "{editor.path}",
                "{editor.filename}"
                if editor.dirty { " *" }
            }
            button {
                r#type: "button",
                aria_label: "Close Interpreter",
                disabled: view.menu.busy,
                onclick: move |_| send.call(InterpreterCommand::ActionCommand { action: Action::Close }),
                "×"
            }
        }
        {toolbar(view, send)}
        {source}
        section {
            class: "interpreter-output",
            aria_label: "Interpreter output",
            h3 { "Output" }
            pre { tabindex: "0", "{editor.result}" }
            if !editor.error.is_empty() {
                div { role: "alert", "{editor.error}" }
            }
        }
        if editor.show_symbols { {symbols(view, send)} }
        footer {
            span {
                role: "status",
                if view.operation.is_empty() { "{editor.status}" } else { "{view.operation}" }
            }
            span { class: "toolbar-spacer" }
            span { if editor.dirty { "Modified" } }
            span { "Line {editor.row}, column {editor.column}" }
        }
    }
    }
}
