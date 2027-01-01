//! Virtualized text and line numbers. Highlighting reuses the workbench lexer.
use super::{Draft, EditorCommand, SendCommand, Snapshot};
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsCast;

const BLOCK: usize = 16;
const MAX_INK: usize = 64 * 1024;

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Language {
    Gerber,
    Excellon,
    Json,
}

impl Language {
    pub(super) const fn title(self) -> &'static str {
        match self {
            Self::Gerber => "Gerber",
            Self::Excellon => "Excellon",
            Self::Json => "Gerber job · JSON",
        }
    }

    const fn tag(self) -> &'static str {
        match self {
            Self::Gerber => "gerber",
            Self::Excellon => "excellon",
            Self::Json => "json",
        }
    }
}

#[derive(Deserialize)]
pub(super) struct Font {
    family: String,
    size: f64,
    bold: bool,
    italic: bool,
}

#[derive(Deserialize)]
pub(super) struct Viewport {
    top: f64,
    left: f64,
    width: usize,
    height: usize,
    caret: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct WindowKey {
    generation: usize,
    first: usize,
    end: usize,
}

#[derive(Serialize)]
pub(super) struct InkQuery {
    key: WindowKey,
    text: String,
}

#[derive(Deserialize)]
pub(super) struct Highlight {
    key: WindowKey,
    spans: Option<Vec<Span>>,
}

#[derive(Deserialize)]
struct Span {
    kind: Option<String>,
    value: String,
}

struct Offset {
    byte: usize,
    units: usize,
}

pub(super) struct Buffer {
    pub(super) value: String,
    starts: Vec<Offset>,
    units: usize,
}

impl Buffer {
    pub(super) fn new(value: String) -> Self {
        let mut starts = vec![Offset { byte: 0, units: 0 }];
        let mut units = 0;
        for (byte, ch) in value.char_indices() {
            units += ch.len_utf16();
            if ch == '\n' {
                starts.push(Offset {
                    byte: byte + 1,
                    units,
                });
            }
        }
        Self {
            value,
            starts,
            units,
        }
    }

    fn ink(&self, key: WindowKey) -> Option<InkQuery> {
        let first = self.starts.get(key.first)?;
        let last = self.starts.get(key.end);
        let units = last.map_or(self.units, |line| line.units);
        let end = last.map_or(self.value.len(), |line| line.byte);
        (units - first.units <= MAX_INK).then(|| InkQuery {
            key,
            text: self.value[first.byte..end].to_owned(),
        })
    }
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Browser scroll dimensions and the validated line height fit in a viewport"
)]
const fn pixels(value: f64) -> usize {
    value.max(0.0) as usize
}

pub(super) fn render(
    view: &Snapshot,
    mut draft: Signal<Draft>,
    state: &Draft,
    send: SendCommand,
) -> Element {
    let font = &view.font;
    let viewport = &view.viewport;
    let buffer = &state.buffer;
    let height = pixels((font.size * 1.5).round()).max(1);
    let lines = buffer.starts.len();
    let caret = viewport.caret.min(buffer.units);
    let row = buffer.starts.partition_point(|line| line.units <= caret) - 1;
    let col = caret - buffer.starts[row].units + 1;
    let first = ((pixels(viewport.top) / height / BLOCK) * BLOCK)
        .saturating_sub(1)
        .min(lines - 1);
    let end = lines.min(first + viewport.height.div_ceil(height) + BLOCK + 2);
    let offset = f64::from(u32::try_from(first * height).unwrap_or(u32::MAX)) - viewport.top;
    let key = WindowKey {
        generation: state.generation,
        first,
        end,
    };
    use_effect(use_reactive((&key,), move |(key,)| {
        let current = draft.peek();
        if key.generation == current.generation
            && let Some(query) = current.buffer.ink(key)
        {
            send.call(EditorCommand::Highlight(query));
        }
    }));
    let spans = view
        .ink
        .as_ref()
        .filter(|ink| ink.key == key)
        .and_then(|ink| ink.spans.as_deref());
    let gutter = lines.ilog10() + 3;
    let read_only = state.manifest || state.status().busy;
    rsx! {
        div {
            class: "fabrication-source",
            div {
                class: "fabrication-code",
                font_family: "{font.family}, monospace",
                font_size: "{font.size}px",
                line_height: "{height}px",
                font_weight: if font.bold { "bold" } else { "normal" },
                font_style: if font.italic { "italic" } else { "normal" },
                div {
                    class: "fabrication-lines",
                    aria_hidden: "true",
                    width: "{gutter}ch",
                    div {
                        transform: "translateY({offset}px)",
                        for i in first..end {
                            div {
                                key: "{i}",
                                "data-current": (i == row).then_some("true"),
                                "{i + 1}"
                            }
                        }
                    }
                }
                div {
                    class: "fabrication-body",
                    textarea {
                        id: "{view.field_id}",
                        aria_label: "Source of {view.name}",
                        // Selection and ink refreshes can run before a bubbling input event.
                        // Only an explicit revert should replace the live DOM value.
                        initial_value: "{state.saved}",
                        readonly: read_only,
                        wrap: "off",
                        "autocorrect": "off",
                        "autocapitalize": "off",
                        autocomplete: "off",
                        spellcheck: "false",
                        onmounted: move |event| {
                            draft.write().field = event.as_web_event().dyn_into().ok();
                            send.call(EditorCommand::Mounted);
                        },
                        oninput: move |event| {
                            let next = event.value();
                            draft.write().change(next, false, send);
                        },
                    }
                    if let Some(tokens) = spans {
                        {overlay(view.language, viewport, offset, tokens)}
                    }
                }
            }
            div {
                class: "fabrication-position",
                "Line {row + 1} · Col {col}"
            }
        }
    }
}

fn overlay(language: Language, viewport: &Viewport, offset: f64, tokens: &[Span]) -> Element {
    let left = -viewport.left;
    rsx! {
        div {
            class: "fabrication-ink",
            aria_hidden: "true",
            width: "{viewport.width}px",
            height: "{viewport.height}px",
            pre {
                "data-language": language.tag(),
                transform: "translate({left}px, {offset}px)",
                for token in tokens {
                    if let Some(kind) = &token.kind {
                        span {
                            "data-token": "{kind}",
                            "{token.value}"
                        }
                    } else {
                        "{token.value}"
                    }
                }
            }
        }
    }
}
