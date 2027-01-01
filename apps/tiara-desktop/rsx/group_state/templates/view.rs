use super::{Draft, Item, Operation, PAGE, TemplateEvent, View, counts};
use crate::group_state::{dialog::Confirmation, icon};
use dioxus::prelude::*;
use serde::Deserialize;

#[derive(Deserialize)]
struct Snapshot {
    view: View,
    search: String,
    save: String,
}

type SendEvent = Callback<TemplateEvent>;
crate::instrument_view!(SchematicTemplateList, Snapshot, TemplateEvent, render);

fn render(snapshot: &Snapshot, send: SendEvent) -> Element {
    let view = &snapshot.view;
    rsx! {
        div {
            class:"search-field",
            {icon(&snapshot.search)}
            input {
                r#type:"search",
                "aria-label":"Find templates",
                placeholder:"Find by name or format…",
                value:"{view.search}",
                oninput:move |event|send.call(TemplateEvent::Search{query:event.value()}),
            }
        }
        if let Some(item)=&view.editing {
            div {
                class:"template-editing",
                strong {"Editing · {item.name}"}
                if view.stale {
                    p {role:"alert","This template changed or was deleted. Save your selection as a new template to keep your work."}
                } else {
                    p {"Whole sheet · {view.whole}"}
                }
                button {
                    r#type:"button",
                    disabled:!view.access.can_save_edits,
                    onclick:begin(send,item,Operation::SaveChanges),
                    {icon(&snapshot.save)}
                    "Save edits"
                }
            }
        }
        div {
            class:"template-capture",
            button {
                r#type:"button",
                disabled:!view.access.can_save,
                onclick:move |_|send.call(TemplateEvent::Begin{operation:Operation::Create,id:String::new()}),
                "Save selection…"
            }
            p {"{view.capture}"}
        }
        if !view.error.is_empty() && view.dialog.is_none() {
            div {
                role:"alert",
                class:"template-error",
                "{view.error}"
                button {
                    r#type:"button",
                    disabled:view.busy,
                    onclick:move |_|send.call(TemplateEvent::Retry),
                    "Retry"
                }
            }
        }
        {list(view,send)}
        if let Some(draft)=&view.dialog {
            {confirmation(view,draft,send)}
        }
    }
}

fn list(view: &View, send: SendEvent) -> Element {
    let page = view.start / PAGE;
    let first = view.start + 1;
    let last = (view.start + PAGE).min(view.matches);
    let empty = if view.search.trim().is_empty() {
        "No local templates yet."
    } else {
        "No matching templates."
    };
    let identity = format!("{}:{}", page, view.search.trim().to_lowercase());
    rsx! {
        for key in [identity] {
            div {
                key:"{key}",
                class:"template-list",
                "aria-label":"Saved templates",
                role:"list",
                "aria-busy":"{view.busy}",
                for item in &view.items {
                    section {
                        key:"{item.id}",
                        role:"listitem",
                        "aria-label":"{item.name}",
                        "data-editing":view.editing.as_ref().is_some_and(|entry|entry.id==item.id).to_string(),
                        strong {"{item.name}"}
                        p {"{item.format.to_uppercase()} · {counts(item.parts,item.wires)}"}
                        div {"data-rsx-slot":"preview-{item.id}"}
                        {buttons(view,item,send)}
                    }
                }
                if view.matches==0 && !view.busy && view.error.is_empty() {
                    p {"{empty}"}
                }
            }
        }
        if view.loaded && view.matches>PAGE {
            div {
                class:"template-pages",
                button {
                    r#type:"button",
                    "aria-label":"Previous templates",
                    disabled:page==0,
                    onclick:move |_|send.call(TemplateEvent::Page{page:page.saturating_sub(1)}),
                    "‹"
                }
                span {"{first}–{last} of {view.matches}"}
                button {
                    r#type:"button",
                    "aria-label":"Next templates",
                    disabled:last>=view.matches,
                    onclick:move |_|send.call(TemplateEvent::Page{page:page+1}),
                    "›"
                }
            }
        }
    }
}

fn begin(send: SendEvent, item: &Item, operation: Operation) -> impl FnMut(MouseEvent) + use<> {
    let id = item.id.clone();
    move |_| {
        send.call(TemplateEvent::Begin {
            operation,
            id: id.clone(),
        });
    }
}

fn buttons(view: &View, item: &Item, send: SendEvent) -> Element {
    let place = item.id.clone();
    let edit = item.id.clone();
    let mismatch = item.format != view.format;
    let title = mismatch.then(|| {
        format!(
            "Open a {} sheet to place this template",
            item.format.to_uppercase()
        )
    });
    rsx! {
        div {
            class:"template-actions",
            button {
                r#type:"button",
                class:"place-template",
                disabled:!view.access.can_edit || mismatch,
                title,
                onclick:move |_|send.call(TemplateEvent::Place{id:place.clone()}),
                "Place"
            }
            button {
                r#type:"button",
                disabled:!view.access.can_edit,
                title:"Open in a separate editor tab",
                onclick:move |_|send.call(TemplateEvent::Edit{id:edit.clone()}),
                "Edit"
            }
            button {
                r#type:"button",
                disabled:view.busy,
                onclick:begin(send,item,Operation::Rename),
                "Rename"
            }
            button {
                r#type:"button",
                disabled:!view.access.can_save,
                title:"Replace with the current selection",
                onclick:begin(send,item,Operation::Replace),
                "Replace"
            }
            button {
                r#type:"button",
                disabled:view.busy,
                onclick:begin(send,item,Operation::Remove),
                "Delete"
            }
        }
    }
}

fn confirmation(view: &View, draft: &Draft, send: SendEvent) -> Element {
    let (title, submit) = match draft.operation {
        Operation::Create => ("Save selection as template", "Save template"),
        Operation::Rename => ("Rename template", "Rename"),
        Operation::Replace => ("Replace template", "Replace"),
        Operation::Remove => ("Delete template", "Delete"),
        Operation::SaveChanges => ("Save template edits", "Save edits"),
    };
    let selection = matches!(draft.operation, Operation::Create | Operation::Replace);
    let saving = matches!(draft.operation, Operation::SaveChanges);
    let disabled = draft.name.trim().is_empty()
        || (selection && !view.access.can_save)
        || (saving && !view.access.can_save_edits);
    let format = if view.format == "tsc" {
        "native TSC"
    } else {
        "TIARA draft"
    };
    rsx! {
        Confirmation {
            class:"template-dialog",
            title,
            submit,
            busy:view.busy,
            disabled,
            error:view.error.clone(),
            onchoice:move |confirm|send.call(if confirm {TemplateEvent::Submit} else {TemplateEvent::Cancel}),
            if matches!(draft.operation,Operation::Create|Operation::Rename) {
                label {
                    "Template name"
                    input {
                        maxlength:80,
                        value:"{draft.name}",
                        oninput:move |event|send.call(TemplateEvent::Name{name:event.value()}),
                    }
                }
            } else if saving {
                p {"Save the entire sheet to " strong {"{draft.name}"} "? {view.whole}. Placed copies stay unchanged."}
            } else {
                p {
                    "{submit} " strong {"{draft.name}"}
                    if selection {" with the current selection"} else {" from this computer"}
                    "? Placed copies stay unchanged."
                }
            }
            if selection {
                p {"{view.selection} selected. Internal wiring is included. Use this template on another {format} sheet."}
            }
        }
    }
}
