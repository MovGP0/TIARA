//! File reads are scoped to the mounted Dioxus view. Closing the panel cancels the task.
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::Serialize;
use wasm_bindgen::JsCast;

#[derive(Clone, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
pub enum FileCommand {
    Reading,
    Loaded(String),
    Failed(String),
}

pub struct Picker {
    pub name: &'static str,
    pub accept: &'static str,
    pub class: &'static str,
    pub disabled: bool,
    pub max_mib: u64,
    pub limit_error: String,
}

pub fn file_picker<C: 'static>(
    picker: Picker,
    send: Callback<C>,
    action: impl Fn(FileCommand) -> C + Copy + 'static,
) -> Element {
    let Picker {
        name,
        accept,
        class,
        disabled,
        max_mib,
        limit_error,
    } = picker;
    rsx! {
        label { class,
            "Load {name}"
            input {
                r#type: "file",
                accept,
                disabled,
                aria_label: "Load {name}",
                onchange: move |event| {
                    let limit_error = limit_error.clone();
                    async move {
                        let Some(file) = event.files().into_iter().next() else { return };
                        if let Some(input) = event
                            .as_web_event()
                            .target()
                            .and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok())
                        {
                            input.set_value("");
                        }
                        if file.size() > max_mib * 1024 * 1024 {
                            send.call(action(FileCommand::Failed(limit_error)));
                            return;
                        }
                        send.call(action(FileCommand::Reading));
                        let result = match file.read_string().await {
                            Ok(text) => FileCommand::Loaded(text),
                            Err(error) => FileCommand::Failed(error.to_string()),
                        };
                        send.call(action(result));
                    }
                },
            }
        }
    }
}
