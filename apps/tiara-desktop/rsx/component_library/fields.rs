use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    item: Value,
    read_only: bool,
    templates: Vec<Template>,
    categories: Vec<String>,
    caption: Option<String>,
    icon: Option<String>,
    file_macro: Value,
}

#[derive(Deserialize)]
struct Template {
    label: String,
    item: Value,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum FieldEvent {
    Change { item: Value },
    Browse,
}

crate::instrument_view!(ItemFields, Snapshot, FieldEvent, render);

#[derive(Clone, Copy)]
struct Editor {
    state: Signal<Snapshot>,
    send: Callback<FieldEvent>,
}

impl Editor {
    fn set(self, field: &str, value: Value) {
        let mut item = self.state.peek().item.clone();
        item[field] = value;
        self.send.call(FieldEvent::Change { item });
    }

    fn template(self, key: &str) {
        let state = self.state.peek();
        let item = if key == "macro" {
            state.file_macro.clone()
        } else if let Some(index) = key.strip_prefix("category:") {
            let Some(name) = index
                .parse::<usize>()
                .ok()
                .and_then(|i| state.categories.get(i))
            else {
                return;
            };
            let name = name.strip_prefix('[').unwrap_or(name);
            let name = name.strip_suffix(']').unwrap_or(name);
            json!({
                "kind": "component", "name": name, "code": -1100,
                "handler": "TSpiceMacroCompHandler", "source": format!("[{name}]"),
                "icon": 0, "path": ""
            })
        } else {
            let Some(entry) = key
                .parse::<usize>()
                .ok()
                .and_then(|i| state.templates.get(i))
            else {
                return;
            };
            entry.item.clone()
        };
        drop(state);
        self.send.call(FieldEvent::Change { item });
    }

    fn text(self, item: &Value, label: &str, field: &'static str) -> Element {
        rsx! {
            label {
                "{label}"
                input {
                    value: item[field].as_str().unwrap_or_default(),
                    oninput: move |event| self.set(field, Value::String(event.value())),
                }
            }
        }
    }

    fn number(self, item: &Value, label: &str, field: &'static str) -> Element {
        let number = item[field]
            .as_f64()
            .map_or_else(String::new, |n| n.to_string());
        rsx! {
            label {
                "{label}"
                input {
                    r#type: "number",
                    step: "1",
                    min: (field == "icon").then_some("0"),
                    value: number,
                    oninput: move |event| self.set(field, json!(event.value().parse::<f64>().ok())),
                }
            }
        }
    }
}

fn templates(view: &Snapshot, editor: Editor) -> Element {
    rsx! {
        label {
            "Template"
            select {
                value: "",
                onchange: move |event| {
                    let key = event.value();
                    if let Some(target) = event.as_web_event().target() {
                        let _ = js_sys::Reflect::set(&target, &"value".into(), &"".into());
                    }
                    editor.template(&key);
                },
                option {
                    value: "",
                    disabled: true,
                    selected: true,
                    "Choose a template…"
                }
                option { value: "macro", "File macro" }
                if !view.templates.is_empty() {
                    optgroup {
                        label: "Components",
                        for (index, template) in view.templates.iter().enumerate() {
                            option { value: "{index}", "{template.label}" }
                        }
                    }
                }
                if !view.categories.is_empty() {
                    optgroup {
                        label: "Model categories",
                        for (index, category) in view.categories.iter().enumerate() {
                            option { value: "category:{index}", "{category}" }
                        }
                    }
                }
            }
        }
    }
}

fn render(view: &Snapshot, send: Callback<FieldEvent>) -> Element {
    let editor = Editor {
        state: use_context::<Signal<Snapshot>>(),
        send,
    };
    let item = &view.item;
    let name = item["name"].as_str().unwrap_or_default();
    if item["kind"] == "include" {
        return rsx! {
            h3 { "Included file" }
            p { "{name}" }
            p { class: "bar-note", "Includes are protected. Select a group to add components." }
        };
    }
    if item["kind"] == "group" {
        return rsx! {
            fieldset {
                disabled: view.read_only,
                class: "bar-fields",
                {editor.text(item, "Group name", "name")}
                {editor.text(item, "Group icon", "icon")}
                label {
                    class: "dialog-check",
                    input {
                        r#type: "checkbox",
                        checked: item["visible"] == true,
                        onchange: move |event| editor.set("visible", Value::Bool(event.checked())),
                    }
                    "Visible on component bar"
                }
            }
        };
    }
    let source = if item["handler"] == "TMacroHandler" {
        "Macro file"
    } else {
        "Source"
    };
    let caption = view
        .caption
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("Untitled");
    rsx! {
        fieldset {
            disabled: view.read_only,
            class: "bar-fields",
            div {
                class: "bar-preview",
                aria_label: "Component caption preview",
                if let Some(icon) = &view.icon {
                    img {
                        alt: "",
                        src: "{icon}",
                    }
                }
                strong { "{caption}" }
            }
            if !view.read_only { {templates(view, editor)} }
            {editor.text(item, "Component ID", "name")}
            if !view.read_only && name.starts_with("id_component_") {
                p { class: "bar-note", "Changing a stock ID can disable automatic placement." }
            }
            div {
                class: "bar-source",
                {editor.text(item, source, "source")}
                if !view.read_only {
                    button {
                        r#type: "button",
                        onclick: move |_| send.call(FieldEvent::Browse),
                        title: "Select a macro from the installed MACROLIB folder",
                        "Browse macro…"
                    }
                }
            }
            div {
                class: "bar-field-pair",
                {editor.text(item, "Handler", "handler")}
                {editor.number(item, "Code", "code")}
            }
            div {
                class: "bar-field-pair",
                {editor.text(item, "Icon path", "path")}
                {editor.number(item, "Icon index", "icon")}
            }
            p {
                class: "bar-note",
                "The last part of the icon path supplies the caption. Leave it empty to use the component ID."
            }
        }
    }
}
