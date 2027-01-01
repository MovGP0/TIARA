use wasm_bindgen::prelude::*;
use web_sys::{HtmlElement, KeyboardEvent, PointerEvent};

struct Drag {
    pointer: i32,
    offset: Point,
}

struct Point {
    x: f64,
    y: f64,
}

pub(super) struct Placement {
    floating: Point,
    drag: Option<Drag>,
}

impl Default for Placement {
    fn default() -> Self {
        Self {
            floating: Point { x: 60.0, y: 90.0 },
            drag: None,
        }
    }
}

impl Placement {
    pub(super) fn fit(&mut self, panel: &HtmlElement, docked: bool) -> Result<(), JsValue> {
        let style = panel.style();
        if docked {
            self.drag = None;
            style.remove_property("left")?;
            style.remove_property("top")?;
            return Ok(());
        }
        let window = web_sys::window().ok_or_else(|| JsError::new("Missing editor window"))?;
        let bounds = panel.get_bounding_client_rect();
        let limit_x = window.inner_width()?.as_f64().unwrap_or_default() - bounds.width();
        let limit_y = window.inner_height()?.as_f64().unwrap_or_default() - bounds.height();
        self.floating.x = self.floating.x.min(limit_x).max(0.0);
        self.floating.y = self.floating.y.min(limit_y).max(0.0);
        style.set_property("left", &format!("{}px", self.floating.x))?;
        style.set_property("top", &format!("{}px", self.floating.y))
    }

    pub(super) fn start(
        &mut self,
        heading: &HtmlElement,
        event: &PointerEvent,
    ) -> Result<(), JsValue> {
        if event.button() != 0 || !event.is_primary() {
            return Ok(());
        }
        if let Some(target) = event
            .target()
            .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
            && target.closest("button")?.is_some()
        {
            return Ok(());
        }
        event.prevent_default();
        heading.focus()?;
        heading.set_pointer_capture(event.pointer_id())?;
        self.drag = Some(Drag {
            pointer: event.pointer_id(),
            offset: Point {
                x: f64::from(event.client_x()) - self.floating.x,
                y: f64::from(event.client_y()) - self.floating.y,
            },
        });
        Ok(())
    }

    pub(super) fn update(
        &mut self,
        panel: &HtmlElement,
        event: &PointerEvent,
    ) -> Result<(), JsValue> {
        if let Some(drag) = &self.drag
            && drag.pointer == event.pointer_id()
        {
            self.floating.x = f64::from(event.client_x()) - drag.offset.x;
            self.floating.y = f64::from(event.client_y()) - drag.offset.y;
            self.fit(panel, false)?;
        }
        Ok(())
    }

    pub(super) const fn finish(&mut self) {
        self.drag = None;
    }

    pub(super) fn nudge(
        &mut self,
        panel: &HtmlElement,
        event: &KeyboardEvent,
    ) -> Result<(), JsValue> {
        let step = if event.shift_key() { 32.0 } else { 8.0 };
        match event.key().as_str() {
            "ArrowRight" => self.floating.x += step,
            "ArrowLeft" => self.floating.x -= step,
            "ArrowDown" => self.floating.y += step,
            "ArrowUp" => self.floating.y -= step,
            _ => return Ok(()),
        }
        event.prevent_default();
        self.fit(panel, false)
    }
}
