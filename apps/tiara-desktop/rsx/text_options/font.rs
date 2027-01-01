use super::{Properties, color_ref, css};
use dioxus::prelude::*;
use serde::Serialize;

crate::instrument_view!(TextFontDialog, Properties, Message, render);

#[derive(Serialize)]
enum Message {
    FontEvent {
        preview: Properties,
        accepted: Option<Properties>,
    },
}

const FAMILIES: [&str; 7] = [
    "Arial",
    "Calibri",
    "Cambria Math",
    "Consolas",
    "Georgia",
    "Times New Roman",
    "Verdana",
];

fn render(initial: &Properties, send: Callback<Message>) -> Element {
    let mut draft = use_signal(|| initial.clone());
    let mut size = use_signal(|| initial.font_size.to_string());
    use_effect(move || {
        let preview = draft.read().clone();
        let family = preview.font_family.trim();
        let accepted =
            (!family.is_empty() && (1..=512).contains(&preview.font_size)).then(|| Properties {
                font_family: family.to_owned(),
                ..preview.clone()
            });
        send.call(Message::FontEvent { preview, accepted });
    });
    let font = draft.read();
    let color = css(font.font_color);
    rsx! {
        div { class: "equation-font-inputs",
            label {
                "Font family"
                input {
                    required: true,
                    maxlength: 254,
                    list: "equation-fonts",
                    value: "{font.font_family}",
                    onmounted: move |event| async move { let _ = event.set_focus(true).await; },
                    oninput: move |event| draft.write().font_family = event.value(),
                }
            }
            datalist { id: "equation-fonts",
                for family in FAMILIES { option { "{family}" } }
            }
            label {
                "Size (pt)"
                input {
                    required: true,
                    r#type: "number",
                    min: 1,
                    max: 512,
                    value: "{size}",
                    oninput: move |event| {
                        draft.write().font_size = event.value().parse().unwrap_or_default();
                        size.set(event.value());
                    },
                }
            }
            label {
                "Color"
                input {
                    r#type: "color",
                    value: color,
                    oninput: move |event| {
                        if let Some(value) = color_ref(&event.value()) {
                            draft.write().font_color = value;
                        }
                    },
                }
            }
        }
        div { class: "equation-font-styles",
            for (index, label) in ["Bold", "Italic", "Underline", "Strikeout"].into_iter().enumerate() {
                label {
                    input {
                        r#type: "checkbox",
                        checked: font.font_style & (1 << index) != 0,
                        onchange: move |_| draft.write().font_style ^= 1 << index,
                    }
                    "{label}"
                }
            }
        }
        div { class: "equation-sample",
            div { "data-rsx-slot": "sample" }
        }
    }
}
