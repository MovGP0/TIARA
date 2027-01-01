use super::{Dock, Frame, Layout};
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use wasm_bindgen::JsCast;
use web_sys::HtmlElement;

#[derive(Clone, Copy)]
enum Operation {
    Move {
        grab_x: f64,
        grab_y: f64,
        moved: bool,
    },
    Resize {
        width: f64,
        height: f64,
    },
}

#[derive(Clone, Copy)]
pub(super) struct Drag {
    pointer: i32,
    start_x: f64,
    start_y: f64,
    operation: Operation,
    origin: Layout,
}

fn handle(target: Option<web_sys::EventTarget>) -> Option<HtmlElement> {
    let element = target?.dyn_into::<web_sys::Element>().ok()?;
    if element.closest("button").ok()?.is_some() {
        return None;
    }
    element
        .closest("header,.component-explorer-resize")
        .ok()??
        .dyn_into()
        .ok()
}

impl Frame {
    pub(in super::super) fn toggle(self, event: &MouseEvent) {
        if self.can_dock && handle(event.as_web_event().target()).is_some() {
            self.choose(if self.dock == Dock::Floating {
                Dock::Left
            } else {
                Dock::Floating
            });
        }
    }

    pub(in super::super) fn start(mut self, event: &PointerEvent) {
        let pointer = event.as_web_event();
        if pointer.button() != 0 || !pointer.is_primary() {
            return;
        }
        let Some(element) = handle(pointer.target()) else {
            return;
        };
        event.prevent_default();
        let _ = element.focus();
        let rect = element.get_bounding_client_rect();
        let start_x = f64::from(pointer.client_x());
        let start_y = f64::from(pointer.client_y());
        let operation = if element.tag_name() == "HEADER" {
            Operation::Move {
                grab_x: start_x - rect.left(),
                grab_y: start_y - rect.top(),
                moved: false,
            }
        } else {
            Operation::Resize {
                width: self.width,
                height: self.height,
            }
        };
        let id = pointer.pointer_id();
        if element.set_pointer_capture(id).is_ok() {
            self.drag.set(Some(Drag {
                pointer: id,
                start_x,
                start_y,
                operation,
                origin: *self.saved.peek(),
            }));
        }
    }

    fn edge(self, x: f64) -> Dock {
        if self.can_dock && x <= 30.0 {
            Dock::Left
        } else if self.can_dock && x >= self.viewport.width - 30.0 {
            Dock::Right
        } else {
            Dock::Floating
        }
    }

    fn delta(self, dx: f64) -> f64 {
        if self.dock == Dock::Right { -dx } else { dx }
    }

    pub(in super::super) fn movement(mut self, event: &PointerEvent) {
        let pointer = event.as_web_event();
        let Some(mut drag) = *self.drag.peek() else {
            return;
        };
        if drag.pointer != pointer.pointer_id() {
            return;
        }
        let x = f64::from(pointer.client_x());
        let y = f64::from(pointer.client_y());
        let dx = x - drag.start_x;
        let dy = y - drag.start_y;
        match &mut drag.operation {
            Operation::Resize { width, height } => {
                self.resize(*width + self.delta(dx), *height + dy);
            }
            Operation::Move {
                grab_x,
                grab_y,
                moved,
            } => {
                if !*moved && dx.abs() + dy.abs() < 5.0 {
                    return;
                }
                *moved = true;
                self.preview.set(self.edge(x));
                let mut saved = self.saved.write();
                saved.dock = Dock::Floating;
                saved.x = x - grab_x.min(saved.floating_width - 16.0);
                saved.y = y - *grab_y;
                self.drag.set(Some(drag));
            }
        }
    }

    pub(in super::super) fn finish(mut self, event: &PointerEvent, cancel: bool) {
        let pointer = event.as_web_event();
        let Some(drag) = *self.drag.peek() else {
            return;
        };
        if drag.pointer != pointer.pointer_id() {
            return;
        }
        self.drag.set(None);
        self.preview.set(Dock::Floating);
        if cancel {
            self.saved.set(drag.origin);
        } else if matches!(drag.operation, Operation::Move { moved: true, .. }) {
            self.choose(self.edge(f64::from(pointer.client_x())));
        }
    }

    pub(in super::super) fn resize_key(self, event: &KeyboardEvent) {
        let step = if event.as_web_event().shift_key() {
            40.0
        } else {
            10.0
        };
        let (dx, dy) = match event.key() {
            Key::ArrowRight => (step, 0.0),
            Key::ArrowLeft => (-step, 0.0),
            Key::ArrowDown if self.dock == Dock::Floating => (0.0, step),
            Key::ArrowUp if self.dock == Dock::Floating => (0.0, -step),
            _ => return,
        };
        event.prevent_default();
        self.resize(self.width + self.delta(dx), self.height + dy);
    }
}
