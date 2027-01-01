use super::{Actions, DrawingCommand, Kind, Placement, Plane, Point, gestures::target};
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use std::cell::Cell;

thread_local! {
    static NEXT_ID:Cell<usize>=const {Cell::new(1)};
}

fn same(a: Point, b: Point) -> bool {
    a.partial_cmp(&b) == Some(std::cmp::Ordering::Equal)
}

impl Actions {
    pub(super) fn place(mut self, event: &PointerEvent) {
        let model = self.model.peek();
        let pointer = event.as_web_event();
        if model.plane.curve() {
            pointer.stop_propagation();
        }
        if pointer.button() != 0 || pointer.shift_key() {
            return;
        }
        let Some(tool) = model.tool.as_ref() else {
            return;
        };
        let Some(point) = model.plane.position(&pointer) else {
            return;
        };
        if self.placement.peek().is_some() {
            if tool.kind == Kind::Line {
                self.extend(point, model.plane.curve());
            }
            return;
        }
        let (id, anchor) = match model.plane {
            Plane::Curve {
                anchor: None,
                free: false,
            } => {
                self.send.call(DrawingCommand::Reject);
                return;
            }
            Plane::Curve { anchor, .. } => {
                self.send.call(DrawingCommand::Start);
                (0, anchor)
            }
            Plane::Phasor { .. } => {
                let id = NEXT_ID.with(|next| {
                    let id = next.get().max(
                        model
                            .items
                            .iter()
                            .map(|item| item.id + 1)
                            .max()
                            .unwrap_or(1),
                    );
                    next.set(id + 1);
                    id
                });
                (id, None)
            }
        };
        let capture = (tool.kind == Kind::Circle).then(|| pointer.pointer_id());
        if let Some(pointer_id) = capture
            && let Some(element) = target(&pointer)
        {
            let _ = element.set_pointer_capture(pointer_id);
        }
        let points = if capture.is_some() {
            vec![point, point]
        } else {
            vec![point]
        };
        if !model.plane.curve() {
            self.send.call(DrawingCommand::Write {
                id,
                points: points.clone(),
            });
        }
        self.placement.set(Some(Placement {
            id,
            pointer: capture,
            points,
            preview: point,
            anchor,
        }));
    }

    fn extend(mut self, point: Point, curve: bool) {
        let mut slot = self.placement.write();
        let Some(current) = slot.as_mut() else { return };
        if (curve || current.points.len() >= 3)
            && current.points.last().is_some_and(|last| same(*last, point))
        {
            return;
        }
        current.points.push(point);
        current.preview = point;
        if !curve {
            let command = DrawingCommand::Write {
                id: current.id,
                points: current.points.clone(),
            };
            drop(slot);
            self.send.call(command);
        }
    }

    pub(super) fn preview(mut self, event: &PointerEvent, finish: bool) {
        let pointer = event.as_web_event();
        let Some(capture) = self.placement.peek().as_ref().map(|p| p.pointer) else {
            return;
        };
        if capture.is_some_and(|id| id != pointer.pointer_id()) || (finish && capture.is_none()) {
            return;
        }
        let plane = self.model.peek().plane;
        if let Some(point) = plane.position(&pointer) {
            let mut slot = self.placement.write();
            let Some(current) = slot.as_mut() else { return };
            current.preview = point;
            if capture.is_some() {
                current.points[1] = point;
                if !plane.curve() {
                    let command = DrawingCommand::Write {
                        id: current.id,
                        points: current.points.clone(),
                    };
                    drop(slot);
                    self.send.call(command);
                }
            }
        }
        if finish {
            self.finish();
        }
    }

    pub(super) fn finish(mut self) {
        let Some(current) = self.placement.write().take() else {
            return;
        };
        if self.model.peek().plane.curve()
            && current.points.len() >= 2
            && (current.pointer.is_none() || !same(current.points[0], current.points[1]))
        {
            self.send.call(DrawingCommand::Insert {
                anchor: current.anchor,
                points: current.points,
            });
        }
        self.send.call(DrawingCommand::Finish);
    }

    pub(super) fn lost(mut self, event: &PointerEvent) {
        let id = event.as_web_event().pointer_id();
        if self
            .placement
            .peek()
            .as_ref()
            .is_some_and(|p| p.pointer == Some(id))
        {
            self.placement.set(None);
            if !self.model.peek().plane.curve() {
                self.send.call(DrawingCommand::Finish);
            }
        }
    }

    pub(super) fn cancel(mut self) {
        self.motion.set(None);
        if self.model.peek().plane.curve() {
            self.placement.set(None);
            self.send.call(DrawingCommand::Finish);
        }
    }
}
