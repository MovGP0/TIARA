//! Component Explorer geometry. A constrained viewport can temporarily float a
//! docked tree without changing the saved side or displacing its selection.
mod navigation;
mod pointer;

use super::Dock;
use dioxus::prelude::*;
use serde::Serialize;
use serde_json::Value;
use std::rc::Rc;
use wasm_bindgen::{JsCast, closure::Closure};

const KEY: &str = "tiara.component-explorer-layout.v1";
pub(super) const MINIMUM: f64 = 240.0;

impl Dock {
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
            Self::Floating => "floating",
        }
    }
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
struct Layout {
    dock: Dock,
    width: f64,
    x: f64,
    y: f64,
    floating_width: f64,
    floating_height: f64,
}

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

impl Layout {
    fn load() -> Self {
        let saved: Value = storage()
            .and_then(|store| store.get_item(KEY).ok().flatten())
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        let size = |key: &str, fallback| {
            saved[key]
                .as_f64()
                .filter(|n| n.is_finite())
                .unwrap_or(fallback)
        };
        Self {
            dock: match saved["dock"].as_str() {
                Some("left") => Dock::Left,
                Some("right") => Dock::Right,
                _ => Dock::Floating,
            },
            width: size("width", 300.0),
            x: size("x", 20.0),
            y: size("y", 90.0),
            floating_width: size("floatingWidth", 340.0),
            floating_height: size("floatingHeight", 440.0),
        }
    }

    fn save(&self) {
        if let Some(store) = storage()
            && let Ok(text) = serde_json::to_string(self)
        {
            let _ = store.set_item(KEY, &text);
        }
    }
}

#[derive(Clone, Copy)]
struct Viewport {
    width: f64,
    height: f64,
}

impl Viewport {
    fn current() -> Self {
        let window = web_sys::window();
        Self {
            width: window
                .as_ref()
                .and_then(|w| w.inner_width().ok()?.as_f64())
                .unwrap_or(1024.0),
            height: window
                .as_ref()
                .and_then(|w| w.inner_height().ok()?.as_f64())
                .unwrap_or(768.0),
        }
    }
}

struct ResizeListener(Closure<dyn FnMut()>);

impl ResizeListener {
    fn listen(mut viewport: Signal<Viewport>) -> Self {
        let handler = Closure::<dyn FnMut()>::new(move || viewport.set(Viewport::current()));
        if let Some(window) = web_sys::window() {
            let _ =
                window.add_event_listener_with_callback("resize", handler.as_ref().unchecked_ref());
        }
        Self(handler)
    }
}

impl Drop for ResizeListener {
    fn drop(&mut self) {
        if let Some(window) = web_sys::window() {
            let _ = window
                .remove_event_listener_with_callback("resize", self.0.as_ref().unchecked_ref());
        }
    }
}

const fn clamp(value: f64, min: f64, max: f64) -> f64 {
    value.max(min).min(max).max(0.0)
}

#[derive(Clone, Copy)]
pub(super) struct Frame {
    saved: Signal<Layout>,
    drag: Signal<Option<pointer::Drag>>,
    preview: Signal<Dock>,
    viewport: Viewport,
    pub(super) dock: Dock,
    pub(super) can_dock: bool,
    pub(super) width: f64,
    pub(super) maximum: f64,
    height: f64,
}

pub(super) fn use_frame() -> Frame {
    let saved = use_signal(Layout::load);
    let viewport = use_signal(Viewport::current);
    let _listener = use_hook(move || Rc::new(ResizeListener::listen(viewport)));
    use_effect(move || saved.read().save());
    let bounds = viewport();
    let limit = (bounds.width - 540.0).min(520.0);
    let can_dock = limit >= MINIMUM;
    let layout = saved();
    let dock = if can_dock {
        layout.dock
    } else {
        Dock::Floating
    };
    let (width, maximum) = if dock == Dock::Floating {
        (layout.floating_width, bounds.width - 12.0)
    } else {
        (layout.width, limit)
    };
    Frame {
        saved,
        viewport: bounds,
        drag: use_signal(|| None),
        preview: use_signal(|| Dock::Floating),
        dock,
        can_dock,
        width: clamp(width, MINIMUM, maximum),
        maximum,
        height: clamp(layout.floating_height, 220.0, bounds.height - 12.0),
    }
}

impl Frame {
    pub(super) fn preview(self) -> &'static str {
        (self.preview)().name()
    }

    pub(super) fn style(self) -> String {
        let width = self.width;
        if self.dock != Dock::Floating {
            return format!("width:{width}px;left:auto;top:auto;height:auto");
        }
        let height = self.height;
        let saved = (self.saved)();
        let x = clamp(saved.x, 0.0, self.viewport.width - width);
        let y = clamp(saved.y, 0.0, self.viewport.height - height);
        format!("width:{width}px;height:{height}px;left:{x}px;top:{y}px")
    }

    pub(super) fn choose(mut self, side: Dock) {
        self.saved.write().dock = side;
    }

    fn resize(mut self, width: f64, height: f64) {
        let width = clamp(width, MINIMUM, self.maximum);
        let mut saved = self.saved.write();
        if self.dock == Dock::Floating {
            saved.floating_width = width;
            saved.floating_height = clamp(height, 220.0, self.viewport.height - 12.0);
        } else {
            saved.width = width;
        }
    }
}
