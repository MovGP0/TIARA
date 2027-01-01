//! Keep a single textarea mounted through Edit, View and line wrapping.
//! Its live UTF-16 value is shared with the memo adapter so composing text
//! never has to pass through JSON or get rewritten after every keystroke.
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsCast;
use web_sys::{HtmlElement, HtmlTextAreaElement};

crate::instrument_view!(TextMemoEditor, Editor, EditorEvent, render);

#[derive(Deserialize)]
struct Editor {
    wrap: bool,
    preview: bool,
    readonly: bool,
    restore: Option<Restore>,
}

#[derive(Deserialize)]
struct Restore {
    sequence: u32,
    range: Range,
}

#[derive(Deserialize)]
struct Range {
    start: u32,
    end: u32,
    direction: String,
}

#[derive(Serialize)]
enum EditorEvent {
    MountedEvent,
    InputEvent,
    SelectionEvent,
    CopyCommand,
    CutCommand,
    PasteCommand,
}

fn render(editor: &Editor, send: Callback<EditorEvent>) -> Element {
    let mut textarea = use_signal(|| None::<HtmlTextAreaElement>);
    let mut preview = use_signal(|| None::<HtmlElement>);
    let mut handled = use_signal(|| 0);
    let state = use_context::<Signal<Editor>>();
    use_effect(move || {
        let model = state.read();
        let area = textarea.read();
        let drawing = preview.read();
        let (Some(restore), Some(area)) = (&model.restore, area.as_ref()) else {
            return;
        };
        if *handled.peek() == restore.sequence {
            return;
        }
        if model.preview {
            let Some(drawing) = drawing.as_ref().filter(|node| node.is_connected()) else {
                return;
            };
            let _ = drawing.focus();
        } else {
            let _ = area.focus();
        }
        let range = &restore.range;
        let _ = area.set_selection_range_with_direction(range.start, range.end, &range.direction);
        handled.set(restore.sequence);
    });
    rsx! {
        label {
            class: "text-entry-body",
            display: if editor.preview { "none" } else { "" },
            "Text"
            textarea {
                aria_label: "Text body",
                readonly: editor.readonly,
                wrap: if editor.wrap { "soft" } else { "off" },
                white_space: if editor.wrap { "pre-wrap" } else { "pre" },
                overflow_x: if editor.wrap { "hidden" } else { "auto" },
                overflow_y: "auto",
                onmounted: move |event| {
                    let area: HtmlTextAreaElement = event.as_web_event().unchecked_into();
                    send.call(EditorEvent::MountedEvent);
                    let _ = area.focus();
                    textarea.set(Some(area));
                },
                oninput: move |_| send.call(EditorEvent::InputEvent),
                onselect: move |_| send.call(EditorEvent::SelectionEvent),
                oncopy: move |event| {
                    event.prevent_default();
                    send.call(EditorEvent::CopyCommand);
                },
                oncut: move |event| {
                    event.prevent_default();
                    send.call(EditorEvent::CutCommand);
                },
                onpaste: move |event| {
                    event.prevent_default();
                    send.call(EditorEvent::PasteCommand);
                },
            }
        }
        if editor.preview {
            div {
                class: "text-entry-preview",
                tabindex: "0",
                role: "region",
                aria_label: "Text preview",
                "data-rsx-slot": "drawing",
                onmounted: move |event| preview.set(Some(event.as_web_event().unchecked_into())),
            }
        }
    }
}
