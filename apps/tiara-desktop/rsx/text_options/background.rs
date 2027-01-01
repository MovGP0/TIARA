use super::{color_ref, css};
use dioxus::prelude::*;
use serde::Serialize;

crate::instrument_view!(BackgroundDialog, u32, Message, render);

const SWATCHES: [&str; 24] = [
    "#ffffff", "#fef3c7", "#ffedd5", "#ffe4e6", "#f3e8ff", "#dbeafe", "#cffafe", "#dcfce7",
    "#e2e8f0", "#fde047", "#fb923c", "#fb7185", "#c084fc", "#60a5fa", "#2dd4bf", "#4ade80",
    "#1e293b", "#854d0e", "#9a3412", "#9f1239", "#6b21a8", "#1e40af", "#115e59", "#166534",
];

#[derive(Serialize)]
enum Message {
    ColorEvent(Option<u32>),
}

#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "The shared mount borrows each view snapshot"
)]
fn render(initial: &u32, send: Callback<Message>) -> Element {
    let mut hex = use_signal(|| css(*initial));
    use_effect(move || send.call(Message::ColorEvent(color_ref(&hex.peek()))));
    let input = hex.read();
    let color = css(color_ref(&input).unwrap_or(*initial));
    let mut edit = move |value: String| {
        send.call(Message::ColorEvent(color_ref(&value)));
        hex.set(value);
    };
    rsx! {
        div { class: "text-swatches",
            for swatch in SWATCHES {
                button {
                    r#type: "button",
                    aria_label: swatch,
                    aria_pressed: "{input.eq_ignore_ascii_case(swatch)}",
                    onclick: move |_| edit(swatch.to_owned()),
                    background_color: swatch,
                }
            }
        }
        div { class: "text-color-entry",
            label {
                "Custom color"
                input {
                    r#type: "color",
                    value: color,
                    oninput: move |event| edit(event.value()),
                }
            }
            label {
                "Hex color"
                input {
                    r#type: "text",
                    maxlength: 7,
                    spellcheck: "false",
                    value: "{input}",
                    onmounted: move |event| async move { let _ = event.set_focus(true).await; },
                    oninput: move |event| edit(event.value()),
                }
            }
        }
    }
}
