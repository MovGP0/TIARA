use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use wasm_bindgen::JsCast;
use web_sys::HtmlTextAreaElement;

crate::instrument_view!(ResultTextDialog, Snapshot, Message, render);

#[derive(Deserialize)]
struct Snapshot {
    initial: Draft,
    font: Value,
    linked: bool,
    preview: bool,
    submit: u32,
}

#[derive(Clone, Copy, PartialEq, Deserialize, Serialize)]
enum Format {
    Tina,
    Plain,
}

#[derive(Clone, Deserialize, Serialize)]
struct Draft {
    body: String,
    format: Format,
    font: Value,
    background: Option<String>,
    border: bool,
}

#[derive(Serialize)]
enum Message {
    EditCommand,
    PrepareQuery {
        draft: Draft,
        accept: bool,
    },
    ErrorEvent(&'static str),
    ChangeEvent {
        empty: bool,
        background: Option<String>,
        border: bool,
    },
}

const TEMPLATES: [(&str, &str); 5] = [
    ("Fraction", r"\f(n,d)"),
    ("Exponent", r"\e(x,2)"),
    ("Special character", r"\o(U,^)"),
    ("Index", r"\i(a,i)"),
    ("Symbol", r"\s(b)"),
];

#[derive(Clone, Copy)]
struct Editor {
    draft: Signal<Draft>,
    snapshot: Signal<Snapshot>,
    field: Signal<Option<HtmlTextAreaElement>>,
    caret: Signal<Option<u32>>,
    send: Callback<Message>,
}

impl Editor {
    fn edit(mut self, change: impl FnOnce(&mut Draft)) {
        let mut draft = self.draft.write();
        change(&mut draft);
        self.send.call(Message::ChangeEvent {
            empty: draft.body.is_empty(),
            background: draft.background.clone(),
            border: draft.border,
        });
    }

    fn prepare(self, accept: bool) {
        let mut draft = self.draft.peek().clone();
        if draft.body.len() > 65_536 {
            self.send.call(Message::ErrorEvent(
                "Text must contain at most 65,536 UTF-8 bytes.",
            ));
        } else if draft
            .body
            .chars()
            .any(|character| character.is_control() && !matches!(character, '\t' | '\r' | '\n'))
        {
            self.send.call(Message::ErrorEvent(
                "Text contains an unsupported control character.",
            ));
        } else if !draft.body.is_empty() {
            draft.font.clone_from(&self.snapshot.peek().font);
            self.send.call(Message::PrepareQuery { draft, accept });
        }
    }

    fn insert(mut self, template: &str) {
        let field = self.field.peek();
        let Some(area) = field.as_ref() else {
            return;
        };
        let Ok(Some(start)) = area.selection_start() else {
            return;
        };
        let mut source: Vec<_> = area.value().encode_utf16().collect();
        let index = (start as usize).min(source.len());
        source.splice(index..index, template.encode_utf16());
        self.edit(|draft| {
            draft.body = String::from_utf16_lossy(&source);
            draft.format = Format::Tina;
        });
        self.caret.set(Some(
            start + u32::try_from(template.encode_utf16().count()).unwrap_or_default(),
        ));
    }
}

fn render(model: &Snapshot, send: Callback<Message>) -> Element {
    let mut editor = Editor {
        draft: use_signal(|| model.initial.clone()),
        snapshot: use_context::<Signal<Snapshot>>(),
        field: use_signal(|| None),
        caret: use_signal(|| None),
        send,
    };
    let mut handled = use_signal(|| 0);
    use_effect(move || {
        let submit = editor.snapshot.read().submit;
        if submit != *handled.peek() {
            handled.set(submit);
            editor.prepare(true);
        }
    });
    use_effect(move || {
        let caret = *editor.caret.read();
        if let Some(position) = caret {
            if let Some(area) = editor.field.peek().as_ref() {
                let _ = area.focus();
                let _ = area.set_selection_range(position, position);
            }
            editor.caret.set(None);
        }
    });
    let draft = editor.draft.read();
    rsx! {
        div {
            role: "toolbar",
            aria_label: "Diagram text tools",
            class: "result-text-tools",
            if model.preview {
                button {
                    r#type: "button",
                    onclick: move |_| send.call(Message::EditCommand),
                    "Edit"
                }
            } else {
                button {
                    r#type: "button",
                    disabled: draft.body.is_empty(),
                    onclick: move |_| editor.prepare(false),
                    "Preview"
                }
                for (label, template) in TEMPLATES {
                    button {
                        r#type: "button",
                        onclick: move |_| editor.insert(template),
                        "{label}"
                    }
                }
            }
        }
        if model.preview {
            div {
                class: "result-text-preview",
                role: "region",
                aria_label: "Text preview",
                div { "data-rsx-slot": "preview" }
            }
        } else {
            label { class: "dialog-field result-text-source", "Text"
                textarea {
                    rows: 5,
                    value: "{draft.body}",
                    onmounted: move |event| {
                        if let Ok(area) = event.as_web_event().dyn_into::<HtmlTextAreaElement>() {
                            let _ = area.focus();
                            editor.field.set(Some(area));
                        }
                    },
                    oninput: move |event| editor.edit(|d| d.body = event.value()),
                }
            }
        }
        label { class: "dialog-check",
            input {
                r#type: "checkbox",
                checked: draft.format == Format::Tina,
                onchange: move |event| {
                    send.call(Message::EditCommand);
                    editor.edit(|d| d.format = if event.checked() { Format::Tina } else { Format::Plain });
                },
            }
            "TINA formatting"
        }
        {style(editor, model.linked)}
    }
}

fn style(editor: Editor, linked: bool) -> Element {
    let draft = editor.draft.read();
    rsx! {
        div { class: "result-text-style",
            div { "data-rsx-slot": "font" }
            fieldset { class: "dialog-options", legend { "Background and border" }
                label { class: "dialog-check",
                    input {
                        r#type: "checkbox",
                        checked: draft.background.is_some(),
                        onchange: move |event| editor.edit(|d| d.background = event.checked().then(|| "#ffffff".to_owned())),
                    }
                    "Background"
                }
                label { class: "dialog-field", "Background color"
                    input {
                        r#type: "color",
                        value: draft.background.as_deref().unwrap_or("#ffffff"),
                        disabled: draft.background.is_none(),
                        oninput: move |event| editor.edit(|d| d.background = Some(event.value())),
                    }
                }
                label { class: "dialog-check",
                    input {
                        r#type: "checkbox",
                        checked: draft.border,
                        disabled: linked,
                        title: linked.then_some("Linked labels require a frame."),
                        onchange: move |event| editor.edit(|d| d.border = event.checked()),
                    }
                    "Border"
                }
            }
        }
    }
}
