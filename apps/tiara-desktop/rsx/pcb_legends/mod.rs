//! Board text controls and the corresponding board-space SVG layer.
use std::collections::BTreeMap;

use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsCast;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
enum Layer {
    FrontSilk,
    BackSilk,
    FrontAssembly,
    BackAssembly,
}

impl Layer {
    const fn value(self) -> &'static str {
        match self {
            Self::FrontSilk => "frontSilk",
            Self::BackSilk => "backSilk",
            Self::FrontAssembly => "frontAssembly",
            Self::BackAssembly => "backAssembly",
        }
    }

    const fn back(self) -> bool {
        matches!(self, Self::BackSilk | Self::BackAssembly)
    }
}

type Labels = BTreeMap<Layer, String>;

#[derive(Deserialize, Serialize, Clone, PartialEq)]
struct Legend {
    text: String,
    layer: Layer,
    at: [f64; 2],
    height: f64,
    rotation: f64,
    mirrored: bool,
}

impl Legend {
    fn coordinates(&self) -> String {
        format!("{:.3}, {:.3} mm", self.at[0], self.at[1])
    }

    fn details(&self) -> String {
        let mirror = if self.mirrored { " · Mirrored" } else { "" };
        format!("{} mm · {}°{mirror}", self.height, self.rotation)
    }
}

#[derive(Deserialize)]
struct Editor {
    index: Option<usize>,
    legend: Legend,
    labels: Labels,
    width: f64,
    height: f64,
    busy: bool,
    error: String,
    request: u32,
}

#[derive(Clone, PartialEq, Serialize)]
struct Status {
    disabled: bool,
    label: &'static str,
    error: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum EditorCommand {
    Status(Status),
    Save(Legend),
    Place(Legend),
}

struct Draft {
    text: String,
    layer: Layer,
    height: String,
    angle: String,
    mirrored: bool,
    exact: bool,
    x: String,
    y: String,
    submitted: bool,
}

impl Draft {
    fn new(view: &Editor) -> Self {
        let legend = &view.legend;
        Self {
            text: legend.text.clone(),
            layer: legend.layer,
            height: legend.height.to_string(),
            angle: legend.rotation.to_string(),
            mirrored: legend.mirrored,
            exact: view.index.is_some(),
            x: legend.at[0].to_string(),
            y: legend.at[1].to_string(),
            submitted: false,
        }
    }

    fn change_layer(&mut self, value: &str) {
        let layer = match value {
            "frontSilk" => Layer::FrontSilk,
            "backSilk" => Layer::BackSilk,
            "frontAssembly" => Layer::FrontAssembly,
            "backAssembly" => Layer::BackAssembly,
            _ => return,
        };
        if layer.back() != self.layer.back() {
            self.mirrored = layer.back();
        }
        self.layer = layer;
    }

    fn validate(&self, view: &Editor) -> Result<(), &'static str> {
        if self.text.chars().count() > 128
            || self
                .text
                .chars()
                .any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
        {
            return Err("Use a single line of up to 128 printable characters.");
        }
        if !self
            .height
            .parse::<f64>()
            .is_ok_and(|h| (0.1..=100.0).contains(&h))
        {
            return Err("Text height must be between 0.1 and 100 mm.");
        }
        if !self
            .angle
            .parse::<f64>()
            .is_ok_and(|a| a.fract() == 0.0 && (0.0..=359.0).contains(&a))
        {
            return Err("Use a whole angle from 0 to 359 degrees.");
        }
        if self.exact
            && (!self
                .x
                .parse::<f64>()
                .is_ok_and(|x| (0.0..=view.width).contains(&x))
                || !self
                    .y
                    .parse::<f64>()
                    .is_ok_and(|y| (0.0..=view.height).contains(&y)))
        {
            return Err("The center of the text must be on the board.");
        }
        Ok(())
    }

    fn status(&self, view: &Editor) -> Status {
        let problem = self.validate(view).err();
        let label = if !self.exact {
            "Place on board"
        } else if view.index.is_none() {
            "Add"
        } else {
            "Apply"
        };
        Status {
            disabled: problem.is_some() || self.text.trim().is_empty(),
            label,
            error: problem
                .unwrap_or(if self.submitted { &view.error } else { "" })
                .into(),
        }
    }

    fn submit(&mut self) -> EditorCommand {
        let legend = Legend {
            text: self.text.clone(),
            layer: self.layer,
            at: [
                self.x.parse().unwrap_or_default(),
                self.y.parse().unwrap_or_default(),
            ],
            height: self.height.parse().unwrap_or_default(),
            rotation: self.angle.parse().unwrap_or_default(),
            mirrored: self.mirrored,
        };
        if self.exact {
            self.submitted = true;
            EditorCommand::Save(legend)
        } else {
            EditorCommand::Place(legend)
        }
    }
}

crate::instrument_view!(PcbLegendEditor, Editor, EditorCommand, editor);

fn editor(view: &Editor, send: Callback<EditorCommand>) -> Element {
    let mut draft = use_signal(|| Draft::new(view));
    let snapshot = use_context::<Signal<Editor>>();
    let status = draft.read().status(view);
    use_effect(use_reactive((&status,), move |(status,)| {
        send.call(EditorCommand::Status(status));
    }));
    use_effect(use_reactive((&view.request,), move |(request,)| {
        let model = snapshot.peek();
        if request != 0 && !model.busy && !draft.peek().status(&model).disabled {
            let command = draft.write().submit();
            send.call(command);
        }
    }));
    let state = draft.read();
    rsx! {
        label {
            "Text"
            input {
                aria_label: "Text",
                value: "{state.text}",
                placeholder: "Board name, revision or label",
                spellcheck: "false",
                onmounted: move |event| {
                    if let Ok(input) = event.as_web_event().dyn_into::<web_sys::HtmlInputElement>() {
                        let _ = input.focus();
                    }
                },
                oninput: move |event| draft.write().text = event.value(),
            }
        }
        label {
            "Layer"
            select {
                value: state.layer.value(),
                onchange: move |event| draft.write().change_layer(&event.value()),
                for (&layer, name) in &view.labels {
                    option {
                        value: layer.value(),
                        selected: state.layer == layer,
                        "{name}"
                    }
                }
            }
        }
        div {
            class: "pcb-row",
            label {
                "Height (mm)"
                input {
                    r#type: "number",
                    step: "any",
                    min: "0.1",
                    max: "100",
                    value: "{state.height}",
                    oninput: move |event| draft.write().height = event.value(),
                }
            }
            label {
                "Rotation (°)"
                input {
                    r#type: "number",
                    min: "0",
                    max: "359",
                    value: "{state.angle}",
                    oninput: move |event| draft.write().angle = event.value(),
                }
            }
        }
        label {
            class: "pcb-text-check",
            input {
                r#type: "checkbox",
                checked: state.mirrored,
                onchange: move |event| draft.write().mirrored = event.checked(),
            }
            "Mirror text"
        }
        {position(view, draft)}
    }
}

fn position(view: &Editor, mut draft: Signal<Draft>) -> Element {
    let state = draft.read();
    rsx! {
        fieldset {
            legend { "Position" }
            div {
                class: "pcb-row",
                for (exact, label) in [(false, "Place with cursor"), (true, "Enter coordinates")] {
                    label {
                        class: "pcb-text-check",
                        input {
                            r#type: "radio",
                            name: "location",
                            checked: state.exact == exact,
                            onchange: move |_| draft.write().exact = exact,
                        }
                        "{label}"
                    }
                }
            }
            if state.exact {
                div {
                    class: "pcb-row",
                    label {
                        "Center X (mm)"
                        input {
                            r#type: "number",
                            min: "0",
                            max: "{view.width}",
                            step: "any",
                            value: "{state.x}",
                            oninput: move |event| draft.write().x = event.value(),
                        }
                    }
                    label {
                        "Center Y (mm)"
                        input {
                            r#type: "number",
                            min: "0",
                            max: "{view.height}",
                            step: "any",
                            value: "{state.y}",
                            oninput: move |event| draft.write().y = event.value(),
                        }
                    }
                }
            } else {
                small { "Click the board to place the center on the grid. Esc cancels placement." }
            }
        }
    }
}

#[derive(Deserialize)]
struct Board {
    legends: Vec<Legend>,
    labels: Labels,
    visible: BTreeMap<Layer, bool>,
    current: Option<usize>,
    placing: Option<usize>,
    #[serde(default)]
    enabled: bool,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum LegendCommand {
    Select { index: Option<usize> },
    Edit { index: usize },
    Move { index: usize },
    Remove { index: usize },
    Show { layer: Layer, checked: bool },
    Scroll,
}

crate::instrument_view!(PcbLegendInspector, Board, LegendCommand, inspector);
crate::instrument_view!(PcbLegendObjects, Board, LegendCommand, objects);

fn inspector(view: &Board, send: Callback<LegendCommand>) -> Element {
    let count = view.legends.len();
    let selected = view.current.and_then(|index| view.legends.get(index));
    use_effect(use_reactive(
        (&view.current, &selected.cloned()),
        move |(_, selected)| {
            if selected.is_some() {
                send.call(LegendCommand::Scroll);
            }
        },
    ));
    rsx! {
        section {
            class: "pcb-text-inspector",
            h3 {
                if count == 0 {
                    "Board layers"
                } else {
                    "Board text "
                    span { "{count}" }
                }
            }
            div {
                class: "pcb-text-layers",
                role: "group",
                aria_label: "Visible text layers",
                for (&layer, name) in &view.labels {
                    label {
                        input {
                            r#type: "checkbox",
                            checked: view.visible[&layer],
                            onchange: move |event| send.call(LegendCommand::Show {
                                layer,
                                checked: event.checked(),
                            }),
                        }
                        "{name}"
                    }
                }
            }
            if count > 0 {
                select {
                    aria_label: "Select board text",
                    value: view.current.map_or_else(String::new, |index| index.to_string()),
                    onchange: move |event| send.call(LegendCommand::Select {
                        index: event.value().parse().ok(),
                    }),
                    option {
                        value: "",
                        selected: selected.is_none(),
                        "Select board text…"
                    }
                    for (index, item) in view.legends.iter().enumerate() {
                        option {
                            value: "{index}",
                            selected: view.current == Some(index),
                            "{item.text} · {view.labels[&item.layer]} · #{index + 1}"
                        }
                    }
                }
            }
            if let (Some(index), Some(item)) = (view.current, selected) {
                small { "{item.coordinates()} · {item.details()}" }
                div {
                    class: "pcb-row",
                    button {
                        onclick: move |_| send.call(LegendCommand::Edit { index }),
                        "Edit text…"
                    }
                    button {
                        onclick: move |_| send.call(LegendCommand::Move { index }),
                        "Move text"
                    }
                    button {
                        onclick: move |_| send.call(LegendCommand::Remove { index }),
                        "Delete"
                    }
                }
            }
        }
    }
}

#[derive(Deserialize)]
struct Placement {
    legend: Legend,
    labels: Labels,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum PlacementCommand {
    Edit,
    Cancel,
}

crate::instrument_view!(PcbLegendPlacement, Placement, PlacementCommand, placement);

fn placement(view: &Placement, send: Callback<PlacementCommand>) -> Element {
    let item = &view.legend;
    let layer = &view.labels[&item.layer];
    rsx! {
        section {
            class: "pcb-text-placement",
            h3 { "Place board text" }
            p { "{item.text}" }
            small { "{layer} · {item.details()}" }
            small { "Move the pointer over the board, then click to place the center on the grid." }
            div {
                class: "pcb-row",
                button {
                    onclick: move |_| send.call(PlacementCommand::Edit),
                    "Edit text…"
                }
                button {
                    onclick: move |_| send.call(PlacementCommand::Cancel),
                    "Cancel placement"
                }
            }
        }
    }
}

fn objects(view: &Board, send: Callback<LegendCommand>) -> Element {
    rsx! {
        g {
            class: "pcb-legend-list",
            "pointer-events": if view.enabled { "auto" } else { "none" },
            for (index, item) in view.legends.iter().enumerate() {
                if view.visible[&item.layer] && view.placing != Some(index) {
                    g {
                        key: "{index}",
                        "data-legend": "{index}",
                        "data-text-layer": item.layer.value(),
                        "data-active": (view.current == Some(index)).to_string(),
                        onclick: move |event| {
                            event.stop_propagation();
                            event.as_web_event().stop_propagation();
                            send.call(LegendCommand::Select { index: Some(index) });
                        },
                        ondoubleclick: move |event| {
                            event.stop_propagation();
                            event.as_web_event().stop_propagation();
                            send.call(LegendCommand::Edit { index });
                        },
                        title { "{item.text} · {view.labels[&item.layer]} · {item.coordinates()}" }
                        {graphic(item)}
                    }
                }
            }
        }
    }
}

fn graphic(item: &Legend) -> Element {
    let [x, y] = item.at;
    let mirror = if item.mirrored { -1 } else { 1 };
    rsx! {
        g {
            "data-legend-layer": item.layer.value(),
            transform: "translate({x} {y}) rotate({item.rotation}) scale({mirror} 1)",
            text {
                fill: "currentColor",
                stroke: "none",
                text_anchor: "middle",
                dominant_baseline: "central",
                font_family: "Arial, sans-serif",
                font_size: "{item.height}",
                style: "white-space: pre",
                "{item.text}"
            }
        }
    }
}
