//! Component finder. Query drafts stay visible until the matching native reply.
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Position {
    Start,
    Anywhere,
    End,
}

impl Position {
    const fn value(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Anywhere => "anywhere",
            Self::End => "end",
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    component_id: u32,
    name: String,
    category: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Info {
    query: String,
    position: Option<Position>,
    history: Vec<String>,
    entries: Vec<Entry>,
    total: usize,
    offset: usize,
    limit: usize,
    selected: Option<u32>,
    selected_index: Option<usize>,
    searched: bool,
    can_insert: bool,
    help_available: bool,
    reason: Option<String>,
}

#[derive(Deserialize)]
struct Snapshot {
    title: String,
    info: Info,
    version: u32,
    busy: bool,
    pending: usize,
    error: String,
    saved: String,
    preview: bool,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Selection {
    Select { id: u32 },
    Step { delta: i8 },
    First,
    Last,
    Page { offset: usize },
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum FinderCommand {
    Input {
        query: String,
        position: Option<Position>,
        version: u32,
    },
    Select {
        action: Selection,
    },
    Key {
        key: String,
    },
    Insert {
        id: Option<u32>,
    },
    Search,
    Save,
    Help,
    Close,
    Focus,
}

crate::instrument_view!(FindComponentDialog, Snapshot, FinderCommand, render);
type SendCommand = Callback<FinderCommand>;

struct Draft {
    query: String,
    position: Option<Position>,
    version: u32,
}

enum Edit {
    Query(String),
    Position(Option<Position>),
}

fn fields(view: &Snapshot, mut draft: Signal<Draft>, send: SendCommand) -> Element {
    let history = format!("{}-history", view.title);
    let version = view.version;
    let query = view.info.query.clone();
    let position = view.info.position;
    let change = use_callback(move |edit: Edit| {
        let mut next = draft.write();
        if next.version <= version {
            next.query.clone_from(&query);
            next.position = position;
            next.version = version;
        }
        match edit {
            Edit::Query(value) => next.query = value,
            Edit::Position(value) => next.position = value,
        }
        next.version += 1;
        send.call(FinderCommand::Input {
            query: next.query.clone(),
            position: next.position,
            version: next.version,
        });
    });
    let local = draft.read();
    let (text, selected) = if local.version > view.version {
        (&local.query, local.position)
    } else {
        (&view.info.query, view.info.position)
    };
    let value = selected.map_or("", Position::value);
    rsx! {
        fieldset {
            disabled: view.busy,
            class: "dialog-fields finder-query",
            label {
                class: "dialog-field",
                "Component to find"
                input {
                    "data-finder-query": "true",
                    list: "{history}",
                    value: "{text}",
                    maxlength: 1024,
                    onmounted: move |event| {
                        spawn(async move { let _ = event.set_focus(true).await; });
                    },
                    oninput: move |event| change.call(Edit::Query(event.value())),
                }
            }
            datalist {
                id: "{history}",
                for item in &view.info.history {
                    option { value: "{item}" }
                }
            }
            label {
                class: "dialog-field",
                "Match at"
                select {
                    value,
                    onchange: move |event| change.call(Edit::Position(match event.value().as_str() {
                        "start" => Some(Position::Start),
                        "anywhere" => Some(Position::Anywhere),
                        "end" => Some(Position::End),
                        _ => None,
                    })),
                    option {
                        value: "",
                        selected: selected.is_none(),
                        "Choose a position"
                    }
                    for name in ["start","anywhere","end"] {
                        option {
                            value: name,
                            selected: name == value,
                            "{name}"
                        }
                    }
                }
            }
        }
    }
}

fn keyboard(event: &KeyboardEvent, busy: bool, can_insert: bool, send: SendCommand) {
    if busy {
        event.prevent_default();
        return;
    }
    let typing = !event
        .modifiers()
        .intersects(Modifiers::CONTROL | Modifiers::META | Modifiers::ALT);
    let action = match event.key() {
        Key::ArrowUp => Selection::Step { delta: -1 },
        Key::ArrowDown => Selection::Step { delta: 1 },
        Key::PageUp => Selection::Step { delta: -8 },
        Key::PageDown => Selection::Step { delta: 8 },
        Key::Home => Selection::First,
        Key::End => Selection::Last,
        Key::Enter => {
            event.prevent_default();
            if can_insert {
                send.call(FinderCommand::Insert { id: None });
            }
            return;
        }
        key if typing => {
            let key = match key {
                Key::Backspace => String::from("\u{8}"),
                Key::Character(text) if text.encode_utf16().count() == 1 => text,
                _ => return,
            };
            event.prevent_default();
            send.call(FinderCommand::Key { key });
            return;
        }
        _ => return,
    };
    event.prevent_default();
    send.call(FinderCommand::Select { action });
}

fn results(view: &Snapshot, current: bool, send: SendCommand) -> Element {
    let info = &view.info;
    let total = if current { info.total } else { 0 };
    let selected = info.selected.filter(|_| current);
    let active = selected.map(|id| format!("{}-result-{id}", view.title));
    let busy = view.busy;
    let loading = busy || view.pending > 0;
    let can_insert = current && info.can_insert;
    rsx! {
        section {
            aria_label: "Search results",
            div {
                role: "listbox",
                tabindex: 0,
                aria_label: "Matching components",
                aria_busy: "{loading}",
                "aria-activedescendant": active,
                class: "finder-results",
                onkeydown: move |event| keyboard(&event,busy,can_insert,send),
                if current {
                    for (index,entry) in info.entries.iter().enumerate() {
                        {option_button(view,entry,index,send)}
                    }
                }
            }
            if total > 8 {
                p {
                    class: "finder-position",
                    aria_live: "polite",
                    "{info.selected_index.map_or(0, |i| i + 1)}/{total}"
                }
            }
            if total > info.limit {
                {pages(info,loading,send)}
            }
            if total == 0 {
                p {
                    class: "finder-message",
                    role: "status",
                    if current && info.searched {
                        "No component matches '{info.query}'."
                    } else {
                        "Enter a component name and choose a match position."
                    }
                }
            }
        }
    }
}

fn option_button(view: &Snapshot, entry: &Entry, index: usize, send: SendCommand) -> Element {
    let id = entry.component_id;
    let selected = view.info.selected == Some(id);
    rsx! {
        button {
            key: "{id}",
            id: "{view.title}-result-{id}",
            r#type: "button",
            role: "option",
            tabindex: -1,
            aria_selected: "{selected}",
            "aria-posinset": "{view.info.offset + index + 1}",
            "aria-setsize": "{view.info.total}",
            disabled: view.busy,
            onmousedown: move |event| {
                event.prevent_default();
                send.call(FinderCommand::Focus);
            },
            onclick: move |_| send.call(FinderCommand::Select { action: Selection::Select { id } }),
            ondoubleclick: move |_| send.call(FinderCommand::Insert { id: Some(id) }),
            span { "{entry.name}" }
            small { "{entry.category}" }
        }
    }
}

fn pages(info: &Info, loading: bool, send: SendCommand) -> Element {
    let previous = info.offset.saturating_sub(info.limit);
    let next = info.offset.saturating_add(info.limit);
    let end = next.min(info.total);
    rsx! {
        nav {
            class: "finder-pages",
            aria_label: "Component result pages",
            button {
                r#type: "button",
                disabled: loading || info.offset==0,
                onclick: move |_| send.call(FinderCommand::Select { action: Selection::Page { offset: previous } }),
                "Previous"
            }
            span { "{info.offset + 1}–{end} of {info.total}" }
            button {
                r#type: "button",
                disabled: loading || next>=info.total,
                onclick: move |_| send.call(FinderCommand::Select { action: Selection::Page { offset: next } }),
                "Next"
            }
        }
    }
}

fn render(view: &Snapshot, send: SendCommand) -> Element {
    let draft = use_signal(|| Draft {
        query: view.info.query.clone(),
        position: view.info.position,
        version: view.version,
    });
    let local = draft.read();
    let current = local.version <= view.version;
    let position = if current {
        view.info.position
    } else {
        local.position
    };
    let insert = current && view.info.can_insert && !view.busy && view.pending == 0;
    rsx! {
        form {
            onsubmit: move |event| {
                event.prevent_default();
                send.call(FinderCommand::Search);
            },
            header {
                h2 {
                    id: "{view.title}",
                    "Find Component"
                }
                button {
                    r#type: "button",
                    aria_label: "Close Find Component",
                    disabled: view.busy,
                    onclick: move |_| send.call(FinderCommand::Close),
                    "×"
                }
            }
            {fields(view,draft,send)}
            div {
                class: "finder-layout",
                {results(view,current,send)}
                aside {
                    class: "finder-preview",
                    aria_label: "Selected component preview",
                    if current && view.preview {
                        div { "data-rsx-slot": "preview" }
                    } else {
                        p { "Select a component to preview it." }
                    }
                    if view.pending > 0 {
                        p {
                            role: "status",
                            "Loading selection…"
                        }
                    }
                    if let Some(reason) = view.info.reason.as_ref().filter(|s| current && !s.is_empty()) {
                        p {
                            class: "dialog-error",
                            role: "status",
                            "{reason}"
                        }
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
            if !view.saved.is_empty() {
                p {
                    class: "finder-message",
                    role: "status",
                    "Saved component inventory: {view.saved}"
                }
            }
            {actions(view,position,insert,send)}
        }
    }
}

fn actions(
    view: &Snapshot,
    position: Option<Position>,
    insert: bool,
    send: SendCommand,
) -> Element {
    rsx! {
        footer {
            button {
                r#type: "submit",
                class: "primary",
                disabled: view.busy || position.is_none(),
                "Search..."
            }
            button {
                r#type: "button",
                disabled: !insert,
                onclick: move |_| send.call(FinderCommand::Insert { id: None }),
                "Insert..."
            }
            button {
                r#type: "button",
                disabled: view.busy,
                onclick: move |_| send.call(FinderCommand::Save),
                "Save List..."
            }
            span { class: "toolbar-spacer" }
            button {
                r#type: "button",
                disabled: view.busy || !view.info.help_available,
                onclick: move |_| send.call(FinderCommand::Help),
                "Help"
            }
            button {
                r#type: "button",
                disabled: view.busy,
                onclick: move |_| send.call(FinderCommand::Close),
                "Close"
            }
        }
    }
}
