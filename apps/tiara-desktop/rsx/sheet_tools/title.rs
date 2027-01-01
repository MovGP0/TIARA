use super::{focus, use_submit};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Font {
    family: String,
    points: f64,
    color: String,
    bold: bool,
    italic: bool,
    underline: bool,
}

#[derive(Deserialize)]
struct Frame {
    weight: f64,
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

#[derive(Deserialize)]
struct Position {
    x: f64,
    y: f64,
    font: usize,
}

#[derive(Deserialize)]
struct Label {
    #[serde(flatten)]
    at: Position,
    text: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Text,
    Size,
    Revision,
    Date,
    Page,
    Pages,
}

#[derive(Deserialize)]
struct Field {
    #[serde(flatten)]
    at: Position,
    kind: Kind,
    limit: usize,
}

#[derive(Deserialize)]
struct Layout {
    fonts: Vec<Font>,
    frames: Vec<Frame>,
    labels: Vec<Label>,
    fields: Vec<Field>,
    width: f64,
    height: f64,
}

impl Layout {
    fn labels(&self) -> Vec<String> {
        let mut count = 0;
        self.fields
            .iter()
            .map(|field| match field.kind {
                Kind::Text => {
                    count += 1;
                    match count {
                        1 => "Title".into(),
                        2 => "Subtitle".into(),
                        3 => "Document No.".into(),
                        _ => format!("Text {count}"),
                    }
                }
                Kind::Size => "Size".into(),
                Kind::Revision => "Revision".into(),
                Kind::Date => "Date".into(),
                Kind::Page => "Sheet".into(),
                Kind::Pages => "Sheets".into(),
            })
            .collect()
    }
}

#[derive(Deserialize)]
struct Block {
    id: u64,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    layout: Layout,
    values: Vec<String>,
    alignment: i32,
    error: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Drawing {
    block: Block,
    grid: f64,
    dark: bool,
    selected: Option<bool>,
    print: bool,
    outside_group: Option<bool>,
    editable: bool,
}

#[derive(Serialize)]
enum DrawingCommand {
    Edit,
}

crate::instrument_view!(TitleBlockDrawing, Drawing, DrawingCommand, drawing);

fn drawing(view: &Drawing, send: Callback<DrawingCommand>) -> Element {
    let block = &view.block;
    let layout = &block.layout;
    let x = block.x * view.grid;
    let y = block.y * view.grid;
    let width = block.width * view.grid;
    let height = block.height * view.grid;
    let horizontal = if layout.width > 0.0 {
        width / layout.width
    } else {
        1.0
    };
    let vertical = if layout.height > 0.0 {
        height / layout.height
    } else {
        1.0
    };
    let selected = !view.print && view.selected.unwrap_or_default();
    let editable = view.editable;
    rsx! {
        g {
            transform: "translate({x} {y})",
            "data-title-block-id": (!view.print).then(|| block.id.to_string()),
            "data-outside-group": view.outside_group.unwrap_or_default().then_some("true"),
            "data-title-block-error": block.error.as_deref(),
            "data-title-block-selected": selected.then_some("true"),
            role: "img",
            "aria-label": "Title block",
            "pointer-events": "none",
            g {
                transform: "scale({horizontal} {vertical})",
                {content(layout, &block.values, view.dark)}
            }
            if selected {
                rect {
                    class: "selection-rectangle",
                    width: "{width}",
                    height: "{height}"
                }
            }
            if !view.print {
                rect {
                    width: "{width}",
                    height: "{height}",
                    fill: "transparent",
                    "pointer-events": "all",
                    ondoubleclick: move |event| {
                        if editable {
                            event.stop_propagation();
                            send.call(DrawingCommand::Edit);
                        }
                    }
                }
            }
        }
    }
}

fn content(layout: &Layout, values: &[String], dark: bool) -> Element {
    let stroke = layout
        .fonts
        .first()
        .map_or("#000000", |font| font.color.as_str());
    rsx! {
        if dark {
            rect {
                width: "{layout.width}",
                height: "{layout.height}",
                fill: "#101318"
            }
        }
        for frame in &layout.frames {
            rect {
                x: "{frame.left}",
                y: "{frame.top}",
                width: "{(frame.right - frame.left).max(0.0)}",
                height: "{(frame.bottom - frame.top).max(0.0)}",
                fill: "none",
                stroke,
                stroke_width: "{frame.weight / 6.0}"
            }
        }
        for label in &layout.labels {
            {caption(layout, &label.at, &label.text)}
        }
        for (index, field) in layout.fields.iter().enumerate() {
            {caption(layout, &field.at, values.get(index).map_or("", String::as_str))}
        }
    }
}

fn caption(layout: &Layout, position: &Position, value: &str) -> Element {
    let font = layout.fonts.get(position.font);
    let family = font
        .map(|f| f.family.as_str())
        .filter(|name| !name.is_empty())
        .unwrap_or("sans-serif");
    let ink = font.map_or("#000000", |f| f.color.as_str());
    // Template units are millimetres. The stored Y coordinate is the text top.
    let size = font.map_or(10.0, |f| f.points) * (25.4 / 72.0);
    let baseline = size.mul_add(0.8, position.y);
    rsx! {
        text {
            x: "{position.x}",
            y: "{baseline}",
            "font-size": "{size}",
            "font-family": family,
            fill: ink,
            "font-weight": if font.is_some_and(|f| f.bold) { "bold" } else { "normal" },
            "font-style": if font.is_some_and(|f| f.italic) { "italic" } else { "normal" },
            "text-decoration": font.is_some_and(|f| f.underline).then_some("underline"),
            "xml:space": "preserve",
            "{value}"
        }
    }
}

#[derive(Deserialize)]
struct Editor {
    block: Block,
    id: String,
    sequence: usize,
    dark: bool,
}

#[derive(Serialize)]
enum TitleCommand {
    Clear,
    Invalid(String),
    Commit { values: Vec<String>, alignment: i32 },
}

crate::instrument_view!(TitleBlockDialog, Editor, TitleCommand, editor);

const POSITIONS: [(i32, &str); 5] = [
    (0, "Free"),
    (1, "Top left"),
    (2, "Top right"),
    (3, "Bottom left"),
    (4, "Bottom right"),
];

fn too_long(block: &Block, index: usize, value: &str) -> bool {
    block
        .values
        .get(index)
        .is_none_or(|original| original != value)
        && value.encode_utf16().count() > block.layout.fields[index].limit
}

fn editor(view: &Editor, send: Callback<TitleCommand>) -> Element {
    let block = &view.block;
    let layout = &block.layout;
    let labels = use_hook(|| layout.labels());
    let mut values = use_signal(|| {
        let mut initial = block.values.clone();
        initial.resize(layout.fields.len(), String::new());
        initial
    });
    let mut alignment = use_signal(|| {
        if matches!(block.alignment, 0..=4) {
            block.alignment
        } else {
            0
        }
    });
    let snapshot = use_context::<Signal<Editor>>();
    use_submit(view.sequence, move || {
        let model = snapshot.peek();
        let draft = values.peek();
        if let Some(index) = draft
            .iter()
            .enumerate()
            .position(|(i, value)| too_long(&model.block, i, value))
        {
            let limit = model.block.layout.fields[index].limit;
            let name = &model.block.layout.labels()[index];
            send.call(TitleCommand::Invalid(format!(
                "{name} allows at most {limit} characters."
            )));
        } else {
            send.call(TitleCommand::Commit {
                values: draft.clone(),
                alignment: *alignment.peek(),
            });
        }
    });
    let draft = values.read();
    let theme = if view.dark { "dark" } else { "light" };
    rsx! {
        div {
            class: "title-block-fields",
            for (index, field) in layout.fields.iter().enumerate() {
                label {
                    class: "dialog-field",
                    "{labels[index]}"
                    input {
                        "aria-label": "{labels[index]}",
                        value: "{draft[index]}",
                        "aria-invalid": too_long(block, index, &draft[index]).then_some("true"),
                        "aria-describedby": "{view.id}-hint-{index}",
                        onmounted: move |event| { if index == 0 { focus(event); } },
                        oninput: move |event| {
                            values.write()[index] = event.value();
                            send.call(TitleCommand::Clear);
                        }
                    }
                    span {
                        id: "{view.id}-hint-{index}",
                        class: "title-block-count",
                        "aria-live": "polite",
                        "{draft[index].encode_utf16().count()}/{field.limit}"
                    }
                }
            }
        }
        fieldset {
            class: "title-block-alignment",
            legend { "Position" }
            for (value, label) in POSITIONS {
                label {
                    input {
                        r#type: "radio",
                        name: "{view.id}-alignment",
                        value: "{value}",
                        checked: alignment() == value,
                        onchange: move |_| alignment.set(value)
                    }
                    "{label}"
                }
            }
        }
        div {
            class: "title-block-preview title-block-preview-{theme}",
            role: "img",
            "aria-label": "Title block preview",
            svg {
                view_box: "0 0 {layout.width.max(1.0)} {layout.height.max(1.0)}",
                preserve_aspect_ratio: "xMidYMid meet",
                rect {
                    width: "{layout.width}",
                    height: "{layout.height}",
                    fill: if view.dark { "#000000" } else { "#ffffff" }
                }
                {content(layout, &draft, view.dark)}
            }
        }
    }
}
