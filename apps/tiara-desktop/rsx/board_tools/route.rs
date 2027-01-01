use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsCast;

use super::{Layout, Point, Side, xy};

crate::instrument_view!(RouteControls, Snapshot, RouteCommand, render);

#[derive(Deserialize)]
struct Snapshot {
    layout: Layout,
    layer: Side,
    net: String,
    draft: Vec<Point>,
    fields: Option<Fields>,
}

#[derive(Default, Clone, Deserialize, Serialize)]
struct Fields {
    id: String,
    x: String,
    y: String,
}

#[derive(Serialize)]
#[serde(rename_all = "lowercase")]
enum RouteCommand {
    Fields(Fields),
    Point(Point),
    End(Option<Point>),
    Pad([usize; 2]),
}

struct Target {
    key: String,
    index: [usize; 2],
    at: Point,
    label: String,
}

impl Snapshot {
    fn targets(&self) -> Vec<Target> {
        let mut options = Vec::new();
        for (i, part) in self.layout.parts.iter().enumerate() {
            let Some([x, y]) = part.at else { continue };
            for (j, pad) in part.pads.iter().enumerate() {
                let Some(net) = pad.net.as_ref().filter(|net| !net.is_empty()) else {
                    continue;
                };
                if (!self.net.is_empty() && *net != self.net)
                    || pad.kind == "np_thru_hole"
                    || (self.layer == Side::Back && pad.kind != "thru_hole")
                {
                    continue;
                }
                let [a, b] = pad.at;
                let [dx, dy] = match part.rotation.rem_euclid(360) {
                    90 => [-b, a],
                    180 => [-a, -b],
                    270 => [b, -a],
                    _ => [a, b],
                };
                let at = [x + dx, y + dy];
                if self.draft.first() == Some(&at) {
                    continue;
                }
                options.push(Target {
                    key: format!("{i}/{j}"),
                    index: [i, j],
                    at,
                    label: format!("{}.{} · {net} · {}", part.reference, pad.number, xy(at)),
                });
            }
        }
        options
    }
}

fn render(snapshot: &Snapshot, send: Callback<RouteCommand>) -> Element {
    let model = use_context::<Signal<Snapshot>>();
    let mut fields = use_signal(|| snapshot.fields.clone().unwrap_or_default());
    use_effect(move || {
        send.call(RouteCommand::Fields(fields.read().clone()));
    });
    let options = snapshot.targets();
    let selected = options.iter().find(|item| item.key == fields.read().id);
    let id = selected.map_or("", |item| item.key.as_str());
    let index = selected.map(|item| item.index);
    let started = !snapshot.draft.is_empty();
    rsx! {
        div { class: "pcb-manual-route",
            if let Some(&last) = snapshot.draft.last() {
                {bend(&snapshot.layout, last, fields, send)}
            }
            select {
                aria_label: if started { "End pad" } else { "Start pad" },
                value: "{id}",
                onchange: move |event| {
                    let key = event.value();
                    if started {
                        let at = model.peek().targets().into_iter().find(|target| target.key == key).map(|target| target.at);
                        send.call(RouteCommand::End(at));
                    }
                    fields.write().id = key;
                },
                option {
                    value: "",
                    selected: selected.is_none(),
                    if started { "Choose end pad" } else { "Choose start pad" }
                }
                for item in &options {
                    option {
                        value: "{item.key}",
                        selected: item.key == id,
                        "{item.label}"
                    }
                }
            }
            button {
                disabled: index.is_none(),
                onclick: move |_| if let Some(target) = index { send.call(RouteCommand::Pad(target)); },
                if started { "Finish track" } else { "Start track" }
            }
            if options.is_empty() {
                small {
                    "No eligible pad on this face"
                    if !snapshot.net.is_empty() { " for {snapshot.net}" }
                    "."
                }
            }
        }
    }
}

fn bend(
    layout: &Layout,
    last: Point,
    mut fields: Signal<Fields>,
    send: Callback<RouteCommand>,
) -> Element {
    let current = fields.read();
    rsx! {
        form {
            onsubmit: move |event| {
                event.prevent_default();
                let mut next = fields.write();
                if let (Ok(x), Ok(y)) = (next.x.parse(), next.y.parse()) {
                    send.call(RouteCommand::Point([x, y]));
                    next.x.clear();
                    next.y.clear();
                    if let Some(input) = event.as_web_event().target()
                        .and_then(|el| el.dyn_into::<web_sys::Element>().ok())
                        .and_then(|el| el.query_selector("input").ok().flatten())
                        .and_then(|el| el.dyn_into::<web_sys::HtmlElement>().ok()) {
                        let _ = input.focus();
                    }
                }
            },
            small { "Last point · {xy(last)}" }
            div { class: "pcb-size",
                label {
                    "Bend X (mm)"
                    input {
                        r#type: "number",
                        step: "any",
                        name: "x",
                        min: "0",
                        max: "{layout.width}",
                        required: true,
                        value: "{current.x}",
                        oninput: move |event| fields.write().x = event.value(),
                    }
                }
                label {
                    "Bend Y (mm)"
                    input {
                        r#type: "number",
                        step: "any",
                        name: "y",
                        min: "0",
                        max: "{layout.height}",
                        required: true,
                        value: "{current.y}",
                        oninput: move |event| fields.write().y = event.value(),
                    }
                }
            }
            button { r#type: "submit", "Add bend" }
        }
    }
}
