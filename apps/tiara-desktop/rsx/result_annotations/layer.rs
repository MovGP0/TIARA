use super::{
    Point,
    figure::{self, Figure},
};
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use js_sys::{Function, Reflect};
use serde::{Deserialize, Serialize};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::Element as DomElement;

crate::instrument_view!(ResultTextLayer, Layer, Message, render);

#[derive(Deserialize)]
struct Layer {
    width: f64,
    height: f64,
    items: Vec<Item>,
    mode: Mode,
    pending: Option<Figure>,
}

#[derive(Deserialize, PartialEq)]
enum Mode {
    Static,
    Edit,
    Choose,
    Attach,
}

#[derive(Deserialize)]
struct Item {
    id: i64,
    position: Point,
    end: Option<Point>,
    body: String,
    figure: Figure,
}

#[derive(Serialize)]
enum Message {
    FocusEvent(i64),
    ChooseCommand(i64),
    EditCommand(i64),
    RemoveCommand(i64),
    PlaceCommand(Point),
    MoveCommand { id: i64, point: Point },
    MenuCommand { id: i64, point: Option<Point> },
}

#[derive(Clone, Copy)]
struct Drag {
    pointer: i32,
    id: i64,
    start: Point,
    original: Point,
    current: Point,
}

#[derive(Clone, Copy)]
struct Actions {
    model: Signal<Layer>,
    send: Callback<Message>,
    drag: Signal<Option<Drag>>,
    preview: Signal<Option<Point>>,
}

fn property(object: &JsValue, key: &str) -> Option<JsValue> {
    Reflect::get(object, &key.into()).ok()
}

fn call(object: &JsValue, key: &str) -> Option<JsValue> {
    property(object, key)?
        .dyn_into::<Function>()
        .ok()?
        .call0(object)
        .ok()
}

fn target(event: &web_sys::Event) -> Option<DomElement> {
    event.target()?.dyn_into().ok()
}

fn matrix(event: &web_sys::Event) -> Option<JsValue> {
    let svg = target(event)?.closest("svg").ok()??;
    call(&svg, "getScreenCTM")
}

fn number(value: &JsValue, key: &str) -> Option<f64> {
    property(value, key)?.as_f64()
}

const fn clamp(value: f64) -> f64 {
    value.clamp(0., 1.)
}

impl Layer {
    fn point(&self, event: &web_sys::PointerEvent) -> Option<Point> {
        let inverse = call(&matrix(event)?, "inverse")?;
        let left = number(event, "clientX")?;
        let top = number(event, "clientY")?;
        let project = |horizontal, vertical, offset| {
            Some(number(&inverse, horizontal)?.mul_add(
                left,
                number(&inverse, vertical)?.mul_add(top, number(&inverse, offset)?),
            ))
        };
        let point = [
            project("a", "c", "e")? / self.width,
            project("b", "d", "f")? / self.height,
        ];
        point.into_iter().all(f64::is_finite).then_some(point)
    }

    fn transform(&self, [left, top]: Point) -> String {
        format!("translate({} {})", left * self.width, top * self.height)
    }
}

impl Actions {
    fn start(mut self, event: &PointerEvent, id: i64, original: Point) {
        let model = self.model.peek();
        let pointer = event.as_web_event();
        if model.mode == Mode::Static
            || model.pending.is_some()
            || pointer.button() != 0
            || self.drag.peek().is_some()
        {
            return;
        }
        event.stop_propagation();
        if model.mode != Mode::Edit {
            if model.mode == Mode::Choose {
                self.send.call(Message::ChooseCommand(id));
            }
            return;
        }
        let Some(start) = model.point(&pointer) else {
            return;
        };
        let Some(group) =
            target(&pointer).and_then(|el| el.closest("[data-text-id]").ok().flatten())
        else {
            return;
        };
        self.send.call(Message::FocusEvent(id));
        let _ = group.set_pointer_capture(pointer.pointer_id());
        self.drag.set(Some(Drag {
            pointer: pointer.pointer_id(),
            id,
            start,
            original,
            current: original,
        }));
    }

    fn update(mut self, event: &PointerEvent, commit: bool) {
        let Some(mut drag) = *self.drag.peek() else {
            return;
        };
        let pointer = event.as_web_event();
        if pointer.pointer_id() != drag.pointer {
            return;
        }
        event.stop_propagation();
        if let Some(point) = self.model.peek().point(&pointer) {
            drag.current =
                std::array::from_fn(|i| clamp(drag.original[i] + point[i] - drag.start[i]));
        }
        if commit {
            if drag.current.partial_cmp(&drag.original) != Some(std::cmp::Ordering::Equal) {
                self.send.call(Message::MoveCommand {
                    id: drag.id,
                    point: drag.current,
                });
            }
            self.drag.set(None);
        } else {
            self.drag.set(Some(drag));
        }
    }

    fn key(self, event: &KeyboardEvent, id: i64, original: Point) {
        let model = self.model.peek();
        if model.pending.is_some() || model.mode == Mode::Static {
            return;
        }
        if model.mode != Mode::Edit {
            if model.mode == Mode::Choose && event.key() == Key::Enter {
                event.prevent_default();
                self.send.call(Message::ChooseCommand(id));
            }
            return;
        }
        let menu = Message::MenuCommand { id, point: None };
        let message = match event.key() {
            Key::Enter => Message::EditCommand(id),
            Key::Delete => Message::RemoveCommand(id),
            Key::ContextMenu => menu,
            Key::F10 if event.as_web_event().shift_key() => menu,
            key => {
                let direction = match key {
                    Key::ArrowUp => [0., -1.],
                    Key::ArrowDown => [0., 1.],
                    Key::ArrowLeft => [-1., 0.],
                    Key::ArrowRight => [1., 0.],
                    _ => return,
                };
                let transform = matrix(&event.as_web_event());
                let scale = |key| {
                    transform
                        .as_ref()
                        .and_then(|value| number(value, key))
                        .filter(|value| *value != 0.)
                        .map_or(1., f64::abs)
                };
                let point = [
                    clamp(original[0] + direction[0] / (model.width * scale("a"))),
                    clamp(original[1] + direction[1] / (model.height * scale("d"))),
                ];
                Message::MoveCommand { id, point }
            }
        };
        event.prevent_default();
        self.send.call(message);
    }
}

fn render(model: &Layer, send: Callback<Message>) -> Element {
    let mut actions = Actions {
        model: use_context::<Signal<Layer>>(),
        send,
        drag: use_signal(|| None),
        preview: use_signal(|| None),
    };
    use_effect(move || {
        if actions.model.read().pending.is_none() {
            actions.preview.set(None);
        }
    });
    let enabled = model.mode != Mode::Static;
    let edit = model.mode == Mode::Edit;
    rsx! {
        g { class: "result-text-layer",
            for item in &model.items {
                {annotation(model, item, actions, enabled, edit)}
            }
            if let Some(pending) = &model.pending {
                if let Some(point) = *actions.preview.read() {
                    g {
                        "aria-hidden": "true",
                        "data-result-text-preview": "true",
                        transform: model.transform(point),
                        {figure::draw(pending, "preview", None)}
                    }
                }
                rect {
                    "data-result-text-placement": "true",
                    class: "result-text-overlay",
                    width: "{model.width}",
                    height: "{model.height}",
                    onpointermove: move |event| {
                        if let Some(point) = actions.model.peek().point(&event.as_web_event()) {
                            actions.preview.set(Some(point));
                        }
                    },
                    onpointerleave: move |_| actions.preview.set(None),
                    onpointerdown: move |event| {
                        event.stop_propagation();
                        let native = event.as_web_event();
                        // The React plot's picker clears placement errors on pointer-down.
                        // Stop the DOM event as well as propagation within this virtual DOM.
                        native.stop_propagation();
                        if native.button() == 0 && !native.shift_key()
                            && let Some(point) = actions.model.peek().point(&native) {
                            send.call(Message::PlaceCommand(point.map(clamp)));
                            actions.preview.set(None);
                        }
                    },
                    oncontextmenu: move |event| {
                        event.stop_propagation();
                        event.prevent_default();
                    },
                }
            }
        }
    }
}

fn annotation(
    model: &Layer,
    item: &Item,
    mut actions: Actions,
    enabled: bool,
    edit: bool,
) -> Element {
    let id = item.id;
    let original = item.position;
    let origin = actions
        .drag
        .read()
        .as_ref()
        .filter(|drag| drag.id == id)
        .map_or(original, |drag| drag.current);
    let endpoint = item.end.map(|end| {
        [
            (end[0] - origin[0]) * model.width,
            (end[1] - origin[1]) * model.height,
        ]
    });
    rsx! {
        g {
            key: "{id}",
            "data-text-id": "{id}",
            "role": "group",
            "aria-label": "Text annotation",
            "tabindex": enabled.then_some("0"),
            class: if enabled { "result-text-object" } else { "result-text-static" },
            transform: model.transform(origin),
            onpointerdown: move |event| actions.start(&event, id, original),
            onpointermove: move |event| actions.update(&event, false),
            onpointerup: move |event| actions.update(&event, true),
            onlostpointercapture: move |_| actions.drag.set(None),
            onkeydown: move |event| actions.key(&event, id, original),
            ondoubleclick: move |event| {
                if edit {
                    event.stop_propagation();
                    actions.send.call(Message::EditCommand(id));
                }
            },
            oncontextmenu: move |event| {
                if edit {
                    event.prevent_default();
                    event.stop_propagation();
                    let native = event.as_web_event();
                    actions.send.call(Message::MenuCommand {
                        id,
                        point: Some([f64::from(native.client_x()), f64::from(native.client_y())]),
                    });
                }
            },
            title { "{item.body}" }
            {figure::draw(&item.figure, &id.to_string(), endpoint)}
        }
    }
}
