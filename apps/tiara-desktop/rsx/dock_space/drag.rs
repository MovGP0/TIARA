use super::{closest, strip::TabCommand};
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::Serialize;
use wasm_bindgen::{JsCast, closure::Closure};

#[derive(Serialize)]
pub(super) struct Preview {
    id: String,
    x: i32,
    y: i32,
    outside: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    target: Option<Target>,
}

#[derive(Serialize)]
struct Target {
    group: String,
    zone: super::Zone,
    #[serde(skip_serializing_if = "Option::is_none")]
    before: Option<String>,
}

fn before(pane: &web_sys::Element, x: f64) -> Option<String> {
    let tabs = pane.query_selector_all("[data-dock-tab]").ok()?;
    (0..tabs.length()).find_map(|i| {
        let tab = tabs.get(i)?.dyn_into::<web_sys::Element>().ok()?;
        let rect = tab.get_bounding_client_rect();
        if x < rect.left() + rect.width() / 2.0 {
            tab.get_attribute("data-dock-tab")
        } else {
            None
        }
    })
}

#[allow(
    clippy::cast_precision_loss,
    reason = "elementFromPoint takes CSS pixel coordinates as f32"
)]
fn destination(space: &web_sys::Element, x: i32, y: i32) -> Option<Target> {
    let hit = space
        .owner_document()?
        .element_from_point(x as f32, y as f32)?;
    if !space.contains(Some(&hit)) {
        return None;
    }
    let pane = hit.closest("[data-dock-group]").ok()??;
    let group = pane.get_attribute("data-dock-group")?;
    let x = f64::from(x);
    if hit.closest(".dock-strip").ok()?.is_some() {
        return Some(Target {
            group,
            zone: super::Zone::Center,
            before: before(&pane, x),
        });
    }
    let rect = pane.get_bounding_client_rect();
    let zone = super::zone_at(
        (x - rect.left()) / rect.width(),
        (f64::from(y) - rect.top()) / rect.height(),
    );
    Some(Target {
        group,
        zone,
        before: None,
    })
}

fn outside(x: i32, y: i32) -> bool {
    let Some(window) = web_sys::window() else {
        return false;
    };
    x < 0
        || y < 0
        || window
            .inner_width()
            .ok()
            .and_then(|v| v.as_f64())
            .is_some_and(|w| f64::from(x) >= w)
        || window
            .inner_height()
            .ok()
            .and_then(|v| v.as_f64())
            .is_some_and(|h| f64::from(y) >= h)
}

struct Start {
    id: String,
    pointer: i32,
    space: web_sys::Element,
    x: i32,
    y: i32,
}

#[derive(Default)]
pub(super) struct Gesture {
    start: Option<Start>,
    moved: bool,
}

impl Gesture {
    pub fn begin(&mut self, event: &PointerEvent, id: &str) {
        let e = event.as_web_event();
        if !e.is_primary() || e.button() != 0 {
            return;
        }
        let Some(tab) = closest(&e, ".editor-tab") else {
            return;
        };
        let Ok(Some(space)) = tab.closest(".dock-space") else {
            return;
        };
        let pointer = e.pointer_id();
        let _ = tab.set_pointer_capture(pointer);
        self.moved = false;
        self.start = Some(Start {
            id: id.to_owned(),
            pointer,
            space,
            x: e.client_x(),
            y: e.client_y(),
        });
    }

    pub const fn click(&mut self, detail: i32) -> bool {
        let select = detail == 0 || !self.moved;
        self.moved = false;
        select
    }

    pub fn cancel(&mut self, send: Callback<TabCommand>) {
        if self.start.take().is_some() {
            self.moved = true;
            send.call(TabCommand::CancelCommand);
        }
    }

    pub fn drag(
        &mut self,
        event: &PointerEvent,
        finish: bool,
        desktop: bool,
        send: Callback<TabCommand>,
    ) {
        let e = event.as_web_event();
        let Some(start) = self.start.as_ref().filter(|s| s.pointer == e.pointer_id()) else {
            return;
        };
        let (x, y) = (e.client_x(), e.client_y());
        if !self.moved && f64::from(x - start.x).hypot(f64::from(y - start.y)) < 6.0 {
            if finish {
                self.start = None;
            }
            return;
        }
        self.moved = true;
        let preview = Preview {
            id: start.id.clone(),
            x,
            y,
            outside: desktop && outside(x, y),
            target: destination(&start.space, x, y),
        };
        if finish {
            self.start = None;
            send.call(TabCommand::DropCommand(preview));
        } else {
            send.call(TabCommand::PreviewEvent(preview));
        }
    }
}

pub(super) struct Escape(Closure<dyn FnMut(web_sys::KeyboardEvent)>);
impl Escape {
    pub fn listen(mut gesture: Signal<Gesture>, send: Callback<TabCommand>) -> Self {
        let handler = Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(
            move |event: web_sys::KeyboardEvent| {
                if event.key() == "Escape" && gesture.peek().start.is_some() {
                    event.prevent_default();
                    event.stop_propagation();
                    gesture.write().cancel(send);
                }
            },
        );
        if let Some(window) = web_sys::window() {
            let _ = window.add_event_listener_with_callback_and_bool(
                "keydown",
                handler.as_ref().unchecked_ref(),
                true,
            );
        }
        Self(handler)
    }
}
impl Drop for Escape {
    fn drop(&mut self) {
        if let Some(window) = web_sys::window() {
            let _ = window.remove_event_listener_with_callback_and_bool(
                "keydown",
                self.0.as_ref().unchecked_ref(),
                true,
            );
        }
    }
}
