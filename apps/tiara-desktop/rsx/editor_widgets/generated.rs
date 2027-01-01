use super::Font;
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsCast;

crate::instrument_view!(FlowGeneratedCode, Snapshot, Format, render);

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Format {
    Asm,
    Lst,
    Hex,
}

impl Format {
    const fn label(self) -> &'static str {
        match self {
            Self::Asm => "ASM",
            Self::Lst => "LST",
            Self::Hex => "HEX",
        }
    }
}

#[derive(Deserialize)]
struct Outputs {
    asm: String,
    lst: String,
    hex: String,
}

#[derive(Deserialize)]
struct Snapshot {
    font: Font,
    block: Option<u64>,
    disabled: bool,
    generated: Option<Outputs>,
    problem: String,
}

fn reveal(pane: &web_sys::Element) {
    if let Ok(Some(row)) = pane.query_selector("[data-current]")
        && let Ok(label) = row.dyn_into::<web_sys::HtmlElement>()
    {
        let y = label.offset_top();
        if y < pane.scroll_top()
            || y + label.offset_height() > pane.scroll_top() + pane.client_height()
        {
            pane.set_scroll_top(y - pane.client_height() / 5);
        }
    }
}

fn render(view: &Snapshot, send: Callback<Format>) -> Element {
    let source = use_context::<Signal<Snapshot>>();
    let mut format = use_signal(|| Format::Asm);
    let mut pane = use_signal(|| None::<web_sys::Element>);
    use_effect(move || {
        let _block = source.read().block;
        let _format = format();
        if let Some(node) = pane.read().as_ref() {
            reveal(node);
        }
    });
    let selected = format();
    let label = selected.label();
    let language = label.to_ascii_lowercase();
    let code = view.generated.as_ref().map(|outputs| match selected {
        Format::Asm => &outputs.asm,
        Format::Lst => &outputs.lst,
        Format::Hex => &outputs.hex,
    });
    let font = &view.font;
    rsx! {
        section {
            class: "fc-code",
            aria_label: "Generated code",
            div {
                class: "fc-code-tools",
                div {
                    class: "fc-segment",
                    role: "group",
                    aria_label: "Output format",
                    for item in [Format::Asm, Format::Lst, Format::Hex] {
                        button {
                            r#type: "button",
                            aria_pressed: (selected == item).to_string(),
                            onclick: move |_| format.set(item),
                            {item.label()}
                        }
                    }
                }
                button {
                    r#type: "button",
                    class: "fc-primary",
                    onclick: move |_| send.call(selected),
                    disabled: view.disabled || code.is_none_or(String::is_empty),
                    "Export {label}…"
                }
            }
            if let Some(text) = code {
                for key in [&language] {
                    pre {
                        key: "{key}",
                        tabindex: "0",
                        "data-language": "{language}",
                        aria_label: "{label} output",
                        font_family: "{font.family}",
                        font_size: "{font.size}px",
                        font_weight: font.weight(),
                        font_style: font.style(),
                        onmounted: move |event| pane.set(Some(event.as_web_event())),
                        {listing(text, selected, view.block)}
                    }
                }
            } else {
                p {
                    class: "fc-no-code",
                    if view.problem.is_empty() { "No generated code is available for this chart." }
                    else { "{view.problem}" }
                }
            }
        }
    }
}

fn block_id(line: &str) -> Option<u64> {
    let start = if line
        .get(..4)
        .is_some_and(|s| s.bytes().all(|b| b.is_ascii_hexdigit()))
        && line.get(4..)?.starts_with(char::is_whitespace)
    {
        line.get(4..)?.trim_start()
    } else {
        line
    };
    let (label, _) = start.split_once(':')?;
    if !label.get(..3)?.eq_ignore_ascii_case("fc_") {
        return None;
    }
    label.get(3..)?.parse().ok()
}

fn listing(text: &str, format: Format, block: Option<u64>) -> Element {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let lines = normalized.split('\n').collect::<Vec<_>>();
    rsx! {
        for (index, line) in lines.iter().enumerate() {
            span {
                class: "fc-line",
                "data-current": block.is_some_and(|id| block_id(line) == Some(id)).then_some("true"),
                {tokens(line, format)}
                if index + 1 < lines.len() { "\n" }
            }
        }
    }
}

fn classify(word: &str, format: Format, start: usize) -> Option<&'static str> {
    if word.starts_with(';') {
        return Some("comment");
    }
    let lower = word.to_ascii_lowercase();
    if let Some((prefix, suffix)) = lower.trim_end_matches(':').split_once('_')
        && matches!(prefix, "wait" | "fc")
        && !suffix.is_empty()
        && suffix.bytes().all(|c| c.is_ascii_digit())
    {
        return Some(if word.starts_with("fc_") || word.starts_with("wait_") {
            "type"
        } else {
            "keyword"
        });
    }
    let hex = word.len() == 4 && word.bytes().all(|b| b.is_ascii_hexdigit());
    let numeric = word.bytes().all(|b| b.is_ascii_digit())
        || lower
            .strip_prefix("0x")
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_hexdigit()));
    if numeric
        || hex
            && (word.starts_with(|c: char| c.is_ascii_digit())
                || (format == Format::Lst && start < 10))
    {
        return Some("number");
    }
    (hex || lower == "__config" || word.bytes().all(|b| b.is_ascii_alphabetic()))
        .then_some("keyword")
}

fn tokens(line: &str, format: Format) -> Element {
    if format == Format::Hex
        && line.len() >= 11
        && line.starts_with(':')
        && line[1..].bytes().all(|b| b.is_ascii_hexdigit())
    {
        let end = line.len() - 2;
        return rsx! {
            span { "data-token": "keyword", {&line[..3]} }
            span { "data-token": "type", {&line[3..7]} }
            span { "data-token": "operator", {&line[7..9]} }
            {&line[9..end]}
            span { "data-token": "number", {&line[end..]} }
        };
    }
    let mut spans = Vec::new();
    let mut start = 0;
    let mut cursor = 0;
    while let Some(&byte) = line.as_bytes().get(cursor) {
        let word_start = cursor;
        if byte == b';' {
            cursor = line.len();
        } else if byte.is_ascii_alphanumeric() || byte == b'_' {
            while line
                .as_bytes()
                .get(cursor)
                .is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_')
            {
                cursor += 1;
            }
            if line.as_bytes().get(cursor) == Some(&b':')
                && classify(&line[word_start..cursor], format, word_start) == Some("type")
            {
                cursor += 1;
            }
        } else {
            cursor += 1;
            continue;
        }
        let word = &line[word_start..cursor];
        if let Some(kind) = classify(word, format, word_start) {
            spans.push((&line[start..word_start], kind, word));
            start = cursor;
        }
    }
    rsx! {
        for (prefix, kind, word) in spans {
            "{prefix}"
            span { "data-token": kind, "{word}" }
        }
        {&line[start..]}
    }
}
