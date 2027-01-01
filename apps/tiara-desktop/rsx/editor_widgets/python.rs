use super::Font;
use dioxus::prelude::*;
use serde::Deserialize;

crate::instrument_view!(PythonFontControls, Settings, Font, controls);
crate::instrument_view!(PythonScriptEditor, Script, (), editor);

#[derive(Deserialize)]
struct Settings {
    value: Font,
    settings: bool,
}

enum Edit {
    Family(String),
    Size(f64),
    Bold,
    Italic,
}

fn controls(view: &Settings, send: Callback<Font>) -> Element {
    let source = use_context::<Signal<Settings>>();
    let edit = move |change| {
        let mut next = source.peek().value.clone();
        match change {
            Edit::Family(value) => next.family = value,
            Edit::Size(size) => next.size = size,
            Edit::Bold => next.bold = !next.bold,
            Edit::Italic => next.italic = !next.italic,
        }
        send.call(next);
    };
    let font = &view.value;
    let view_settings = view.settings;
    let mut families = vec![
        "monospace",
        "Consolas",
        "Courier New",
        "Menlo",
        "DejaVu Sans Mono",
    ];
    if !families.contains(&font.family.as_str()) {
        families.push(&font.family);
    }
    let mut sizes = vec![11.0, 12.0, 13.0, 14.0, 15.0, 16.0, 18.0, 20.0, 22.0, 24.0];
    if !sizes.contains(&font.size) {
        sizes.push(font.size);
        sizes.sort_by(f64::total_cmp);
    }
    rsx! {
        div {
            class: "py-controls",
            label {
                "Font"
                select {
                    aria_label: "Editor font",
                    value: "{font.family}",
                    onmounted: move |event| async move {
                        if view_settings { let _ = event.set_focus(true).await; }
                    },
                    onchange: move |event| edit(Edit::Family(event.value())),
                    for name in families {
                        option {
                            value: "{name}",
                            selected: name == font.family,
                            "{name}"
                        }
                    }
                }
            }
            label {
                "Size"
                select {
                    aria_label: "Editor size",
                    value: "{font.size}",
                    onchange: move |event| if let Ok(value) = event.value().parse() { edit(Edit::Size(value)); },
                    for size in sizes {
                        option {
                            value: "{size}",
                            selected: size.total_cmp(&font.size).is_eq(),
                            "{(size * 100.0).round() / 100.0} px"
                        }
                    }
                }
            }
            button {
                r#type: "button",
                aria_label: "Bold",
                aria_pressed: font.bold.to_string(),
                onclick: move |_| edit(Edit::Bold),
                strong { "B" }
            }
            button {
                r#type: "button",
                aria_label: "Italic",
                aria_pressed: font.italic.to_string(),
                onclick: move |_| edit(Edit::Italic),
                em { "I" }
            }
        }
        pre {
            font_family: "{font.family}, monospace",
            font_size: "{font.size}px",
            font_weight: font.weight(),
            font_style: font.style(),
            "voltage = current * r2"
        }
        if view.settings {
            p { "Applies to this editor, new component code sessions and new scripts. Existing notes keep their saved style until you update them." }
        }
    }
}

#[derive(Deserialize)]
struct Script {
    python: bool,
    filename: String,
    dirty: bool,
    busy: bool,
    font: Font,
    value: String,
    caret: usize,
    scroll: f64,
}

// DOM offsets count UTF-16 code units, but the displayed column counts characters.
fn position(text: &str, caret: usize) -> (usize, usize, usize) {
    let (mut offset, mut line, mut column, mut lines) = (0, 1, 1, 1);
    for ch in text.chars() {
        let newline = ch == '\n';
        lines += usize::from(newline);
        if offset < caret {
            offset += ch.len_utf16();
            if newline {
                line += 1;
                column = 1;
            } else {
                column += 1;
            }
        }
    }
    (line, column, lines)
}

fn editor(view: &Script, send: Callback<()>) -> Element {
    let font = &view.font;
    let (line, column, lines) = position(&view.value, view.caret);
    let height = font.size * 1.5;
    let first = (view.scroll / height).floor().max(0.0);
    let offset = first.mul_add(height, -view.scroll);
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "The non-negative integral row offset saturates before clamping to the document"
    )]
    let start = (first as usize).min(lines);
    rsx! {
        div {
            class: "py-controls py-style",
            div {
                class: "py-filename",
                title: "{view.filename}",
                "{view.filename}"
                if view.dirty { span { " · Modified" } }
            }
            if view.python {
                button {
                    r#type: "button",
                    disabled: view.busy,
                    title: "Insert # Hide from here above the current line",
                    onclick: move |_| send.call(()),
                    "Hide marker"
                }
            }
            span {
                class: "py-caret",
                "Line {line} · Col {column}"
            }
        }
        div {
            class: "py-code",
            font_family: "{font.family}, monospace",
            font_size: "{font.size}px",
            line_height: "1.5",
            font_weight: font.weight(),
            font_style: font.style(),
            div {
                aria_hidden: "true",
                class: "py-gutter",
                width: "{lines.ilog10()+3}ch",
                div {
                    style: "transform: translateY({offset}px)",
                    for number in (start+1)..=lines.min(start.saturating_add(120)) {
                        div {
                            key: "{number}",
                            color: (number == line).then_some("var(--accent-bright)"),
                            "{number}"
                        }
                    }
                }
            }
            div { "data-rsx-slot": "editor" }
        }
    }
}
