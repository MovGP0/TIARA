use super::{Actions, DrawingCommand, Motion, Plane, Point, translated};
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use js_sys::{Function, Reflect};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::Element as DomElement;

fn property(value: &JsValue, key: &str) -> Option<JsValue> {
    Reflect::get(value, &key.into()).ok()
}

fn call(value: &JsValue, key: &str) -> Option<JsValue> {
    property(value, key)?
        .dyn_into::<Function>()
        .ok()?
        .call0(value)
        .ok()
}

pub(super) fn target(pointer: &web_sys::PointerEvent) -> Option<DomElement> {
    pointer.target()?.dyn_into().ok()
}

impl Plane {
    pub(super) fn position(self, pointer: &web_sys::PointerEvent) -> Option<Point> {
        let svg = target(pointer)?.closest("svg").ok()??;
        let matrix = call(&svg, "getScreenCTM")?;
        let inverse = call(&matrix, "inverse")?;
        let x = property(pointer, "clientX")?.as_f64()?;
        let y = property(pointer, "clientY")?.as_f64()?;
        let axis = |a, b, c| {
            Some(
                property(&inverse, a)?.as_f64()?.mul_add(
                    x,
                    property(&inverse, b)?
                        .as_f64()?
                        .mul_add(y, property(&inverse, c)?.as_f64()?),
                ),
            )
        };
        let point = self.inverse([axis("a", "c", "e")?, axis("b", "d", "f")?]);
        point.iter().all(|v| v.is_finite()).then_some(point)
    }

    const fn step(self, key: &Key) -> Option<Point> {
        let (right, down) = match self {
            Self::Curve { .. } => (1., 1.),
            Self::Phasor { step, .. } => (step, -step),
        };
        Some(match key {
            Key::ArrowUp => [0., -down],
            Key::ArrowDown => [0., down],
            Key::ArrowLeft => [-right, 0.],
            Key::ArrowRight => [right, 0.],
            _ => return None,
        })
    }
}

impl Actions {
    pub(super) fn start(mut self, event: &PointerEvent, id: usize) {
        let model = self.model.peek();
        let pointer = event.as_web_event();
        if model.plane.curve() {
            pointer.stop_propagation();
        }
        if !model.editable() || pointer.button() != 0 {
            return;
        }
        let Some(start) = model.plane.position(&pointer) else {
            return;
        };
        let Some(element) = target(&pointer) else {
            return;
        };
        let Some(group) = element.closest("[data-drawing-id]").ok().flatten() else {
            return;
        };
        if model.plane.curve() {
            event.prevent_default();
        }
        let vertex = element
            .get_attribute("data-vertex")
            .and_then(|v| v.parse().ok());
        self.focus.set(Some(id));
        self.send.call(DrawingCommand::Focus { id });
        let _ = group.set_pointer_capture(pointer.pointer_id());
        self.motion.set(Some(Motion {
            id,
            pointer: pointer.pointer_id(),
            vertex,
            start,
            delta: [0.; 2],
        }));
    }

    pub(super) fn drag(mut self, event: &PointerEvent, commit: bool) {
        let Some(mut motion) = *self.motion.peek() else {
            return;
        };
        let pointer = event.as_web_event();
        if pointer.pointer_id() != motion.pointer {
            return;
        }
        let model = self.model.peek();
        if let Some([x, y]) = model.plane.position(&pointer) {
            motion.delta = [x - motion.start[0], y - motion.start[1]];
        }
        if !commit {
            self.motion.set(Some(motion));
            return;
        }
        self.motion.set(None);
        if motion.delta.iter().any(|value| *value != 0.) {
            self.shift(motion.id, motion.delta, motion.vertex);
        }
    }

    fn shift(self, id: usize, delta: Point, vertex: Option<usize>) {
        let Some(points) = self
            .model
            .peek()
            .item(id)
            .map(|item| translated(&item.points, delta, vertex))
        else {
            return;
        };
        self.send.call(DrawingCommand::Move { id, points, vertex });
    }

    pub(super) fn key(mut self, event: &KeyboardEvent, id: usize) {
        let model = self.model.peek();
        if !model.editable() {
            return;
        }
        let command = match event.key() {
            Key::Enter => DrawingCommand::Edit { id },
            Key::Delete => DrawingCommand::Delete { id },
            Key::ContextMenu => DrawingCommand::Menu { id, point: None },
            Key::F10 if event.as_web_event().shift_key() => {
                DrawingCommand::Menu { id, point: None }
            }
            Key::Escape if model.plane.curve() => {
                self.motion.set(None);
                DrawingCommand::Blur { id }
            }
            key => {
                let Some(step) = model.plane.step(&key) else {
                    return;
                };
                let Some(item) = model.item(id) else { return };
                DrawingCommand::Move {
                    id,
                    points: translated(&item.points, step, None),
                    vertex: None,
                }
            }
        };
        event.prevent_default();
        event.as_web_event().stop_propagation();
        self.send.call(command);
    }
}
