use std::collections::BTreeMap;

use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

const MAX_MODELS: usize = 32;
const PADS: i32 = -1;

#[derive(Deserialize)]
struct Preview {}

crate::instrument_view!(AssemblyPreview, Preview, (), preview);

fn preview(_: &Preview, _: Callback<()>) -> Element {
    let mut open = use_signal(|| false);
    rsx! {
        div {
            class: "assembly-preview",
            button {
                r#type: "button",
                aria_expanded: open(),
                onclick: move |_| open.toggle(),
                if open() { "Close assembly" } else { "Preview assembly" }
            }
            if open() {
                div { "data-rsx-slot": "assembly" }
            } else {
                div { "data-rsx-slot": "children" }
            }
        }
    }
}

#[derive(Deserialize)]
struct Model {
    path: String,
    visible: bool,
}

#[derive(Deserialize)]
struct Group {
    index: i32,
    count: usize,
}

#[derive(Deserialize)]
struct ModelResponse {
    sequence: u32,
    index: i32,
    error: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Scene {
    models: Vec<Model>,
    layers: Vec<String>,
    surface_layers: Vec<Vec<String>>,
    has_holes: bool,
    warnings: Vec<String>,
    groups: Vec<Group>,
    response: Option<ModelResponse>,
    failure: String,
}

#[derive(Clone, Copy, Serialize)]
struct ModelQuery {
    sequence: u32,
    index: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum AssemblyCommand {
    Hidden(Vec<usize>),
    Load(ModelQuery),
}

struct Selection {
    visible: Vec<i32>,
    layer: String,
    errors: BTreeMap<i32, String>,
    pending: Option<ModelQuery>,
    sequence: u32,
}

impl Selection {
    fn new(scene: &Scene) -> Self {
        let mut visible = vec![PADS];
        visible.extend(models(scene).filter_map(|(index, model)| model.visible.then_some(index)));
        Self {
            visible,
            layer: "all".into(),
            errors: BTreeMap::new(),
            pending: None,
            sequence: 0,
        }
    }

    fn toggle(&mut self, index: i32) {
        if let Some(position) = self.visible.iter().position(|&i| i == index) {
            self.visible.remove(position);
        } else {
            self.visible.push(index);
        }
    }

    fn next(&self, scene: &Scene) -> Option<i32> {
        self.pending.map(|query| query.index).or_else(|| {
            self.visible.iter().copied().find(|&index| {
                index != PADS
                    && !self.errors.contains_key(&index)
                    && !scene.groups.iter().any(|group| group.index == index)
            })
        })
    }

    fn hidden(&self, scene: &Scene) -> Vec<usize> {
        let mut hidden = Vec::new();
        let mut base = 0;
        for group in &scene.groups {
            if !self.visible.contains(&group.index) {
                hidden.extend(base..base + group.count);
            } else if group.index == PADS && self.layer != "all" {
                for (i, layers) in scene.surface_layers.iter().enumerate() {
                    if !layers.is_empty() && !belongs(layers, &self.layer) {
                        hidden.push(base + i);
                    }
                }
            }
            base += group.count;
        }
        hidden
    }
}

fn models(scene: &Scene) -> impl Iterator<Item = (i32, &Model)> {
    (0..).zip(&scene.models).take(MAX_MODELS)
}

fn belongs(layers: &[String], layer: &str) -> bool {
    let wildcard = layer.split_once('.').map(|(_, suffix)| suffix);
    layers.iter().any(|name| {
        name == layer
            || wildcard.is_some_and(|suffix| name.strip_prefix("*.") == Some(suffix))
            || (name == "F&B.Cu" && matches!(layer, "F.Cu" | "B.Cu"))
    })
}

// A queued native decode owns its slot until the matching response arrives,
// including when the user temporarily unchecks its model.
fn use_load_queue(mut selection: Signal<Selection>, send: Callback<AssemblyCommand>) {
    let snapshot = use_context::<Signal<Scene>>();
    use_effect(move || {
        let scene = snapshot.read();
        if !scene.failure.is_empty() {
            return;
        }
        let pending = selection.read().pending;
        if let Some(query) = pending {
            let Some(response) = scene.response.as_ref().filter(|response| {
                response.sequence == query.sequence && response.index == query.index
            }) else {
                return;
            };
            let mut state = selection.write();
            state.pending = None;
            if let Some(error) = &response.error {
                state.errors.insert(response.index, error.clone());
            }
        }
        let next = selection.read().next(&scene);
        if let Some(index) = next {
            let query = ModelQuery {
                sequence: selection.peek().sequence.wrapping_add(1),
                index,
            };
            {
                let mut state = selection.write();
                state.sequence = query.sequence;
                state.pending = Some(query);
            }
            send.call(AssemblyCommand::Load(query));
        }
    });
}

crate::instrument_view!(AssemblyScene, Scene, AssemblyCommand, assembly);

fn assembly(scene: &Scene, send: Callback<AssemblyCommand>) -> Element {
    let selection = use_signal(|| Selection::new(scene));
    use_load_queue(selection, send);
    let state = selection.read();
    let hidden = state.hidden(scene);
    let count: usize = scene.groups.iter().map(|group| group.count).sum();
    let next = state.next(scene);
    use_effect(use_reactive((&hidden,), move |(hidden,)| {
        send.call(AssemblyCommand::Hidden(hidden));
    }));
    rsx! {
        div {
            class: "assembly",
            role: "group",
            aria_label: "Footprint assembly",
            if !scene.failure.is_empty() {
                p { role: "alert", "{scene.failure}" }
            } else if count > 0 {
                div { "data-rsx-slot": "viewport" }
            }
            if scene.failure.is_empty() && next.is_none() && hidden.len() == count {
                p {
                    role: "status",
                    "No visible geometry. Select pads"
                    if !scene.layers.is_empty() { ", another copper layer" }
                    " or a model below."
                }
            }
            div {
                class: "assembly-layers",
                {pads(scene, selection)}
                for (index, model) in models(scene) {
                    {reference(model, index, selection, next == Some(index) && scene.failure.is_empty())}
                }
            }
            if scene.models.len() > MAX_MODELS {
                p {
                    role: "alert",
                    "Only the first {MAX_MODELS} model references are included."
                }
            }
            for warning in &scene.warnings {
                p { role: "alert", "{warning}" }
            }
            if !scene.surface_layers.is_empty() {
                small {
                    "All copper layers share the mounting plane at Z = 0 mm."
                    if scene.has_holes { " Blue outlines mark drills without displayed copper." }
                }
            }
        }
    }
}

fn pads(scene: &Scene, mut selection: Signal<Selection>) -> Element {
    let state = selection.read();
    let visible = state.visible.contains(&PADS);
    rsx! {
        if !scene.surface_layers.is_empty() {
            label {
                input {
                    r#type: "checkbox",
                    checked: visible,
                    onchange: move |_| selection.write().toggle(PADS),
                }
                span {
                    "Pads "
                    if scene.has_holes { "and drill guides" }
                }
            }
        }
        if !scene.layers.is_empty() {
            label {
                "Copper layer"
                select {
                    value: "{state.layer}",
                    onchange: move |event| selection.write().layer = event.value(),
                    disabled: !visible,
                    option {
                        value: "all",
                        selected: state.layer == "all",
                        "All copper"
                    }
                    for layer in &scene.layers {
                        option {
                            value: "{layer}",
                            selected: *layer == state.layer,
                            "{layer}"
                        }
                    }
                }
            }
        }
    }
}

fn reference(
    model: &Model,
    index: i32,
    mut selection: Signal<Selection>,
    loading: bool,
) -> Element {
    let state = selection.read();
    let visible = state.visible.contains(&index);
    let name = model
        .path
        .rsplit(['/', '\\'])
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or(&model.path);
    rsx! {
        div {
            label {
                title: "{model.path}",
                input {
                    r#type: "checkbox",
                    checked: visible,
                    onchange: move |_| selection.write().toggle(index),
                }
                span { "{index + 1} · {name}" }
                if !model.visible { small { "Hidden by default" } }
                if loading { small { role: "status", "Loading…" } }
            }
            if let Some(error) = state.errors.get(&index).filter(|_| visible) {
                p {
                    role: "alert",
                    "{error} "
                    button {
                        r#type: "button",
                        aria_label: "Retry model {index + 1}",
                        onclick: move |_| { selection.write().errors.remove(&index); },
                        "Retry"
                    }
                }
            }
        }
    }
}
