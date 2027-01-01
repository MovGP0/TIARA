use super::encode;
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, prelude::*};

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

impl Side {
    const fn name(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
            Self::Top => "top",
            Self::Bottom => "bottom",
        }
    }
    const fn horizontal(self) -> bool {
        matches!(self, Self::Top | Self::Bottom)
    }
    const fn initial(self) -> f64 {
        match self {
            Self::Left => 224.0,
            Self::Right => 236.0,
            Self::Top | Self::Bottom => 170.0,
        }
    }
    const fn limits(self, exam: bool) -> (f64, f64) {
        match self {
            Self::Right if exam => (300.0, 360.0),
            Self::Left | Self::Right => (180.0, 360.0),
            Self::Top | Self::Bottom => (100.0, 400.0),
        }
    }
    fn position(self, event: &web_sys::PointerEvent) -> f64 {
        let axis = if self.horizontal() {
            event.client_y()
        } else {
            event.client_x()
        };
        let value = f64::from(axis);
        if matches!(self, Self::Right | Self::Bottom) {
            -value
        } else {
            value
        }
    }
    fn restore(self, sizes: &Value) -> f64 {
        let (min, max) = self.limits(false);
        sizes[self.name()]
            .as_f64()
            .unwrap_or_else(|| self.initial())
            .clamp(min, max)
    }
}

#[wasm_bindgen]
pub fn restore_workbench_layout(input: &str) -> Result<String, JsError> {
    let saved: Value = serde_json::from_str(input).unwrap_or_default();
    let flag = |name: &str, default: bool| saved[name].as_bool().unwrap_or(default);
    let sizes = &saved["sizes"];
    encode(&json!({
        "library":flag("library",true),
        "templates":flag("templates",false),
        "groups":flag("groups",false),
        "properties":flag("properties",true),
        "results":flag("results",true),
        "showToolbar":flag("showToolbar",true),
        "sizes":{
            "left":Side::Left.restore(sizes),
            "right":Side::Right.restore(sizes),
            "top":Side::Top.restore(sizes),
            "bottom":Side::Bottom.restore(sizes),
        }
    }))
}

#[derive(Deserialize, Clone, Copy)]
struct Separator {
    side: Side,
    exam: bool,
    current: f64,
}
#[derive(Serialize)]
struct ResizeCommand {
    size: f64,
}

crate::instrument_view!(WorkbenchSeparator, Separator, ResizeCommand, separator);

fn separator(snapshot: &Separator, send: Callback<ResizeCommand>) -> Element {
    let Separator {
        side,
        exam,
        current,
    } = *snapshot;
    let (min, max) = side.limits(exam);
    let resize = move |value: f64| {
        send.call(ResizeCommand {
            size: value.clamp(min, max),
        });
    };
    let name = side.name();
    let orientation = if side.horizontal() {
        "horizontal"
    } else {
        "vertical"
    };
    let mut drag = use_signal(|| None::<(i32, f64)>);
    let dragging = if drag().is_some() { " dragging" } else { "" };
    rsx! {
        div {
            class:"resize {name}{dragging}",
            role:"separator",
            tabindex:"0",
            "aria-label":"Resize {name} panel",
            "aria-orientation":orientation,
            "aria-valuenow":"{current}",
            "aria-valuemin":"{min}",
            "aria-valuemax":"{max}",
            onpointerdown:move |event| {
                event.prevent_default();
                let pointer=event.as_web_event();
                if let Some(target)=pointer.target().and_then(|t|t.dyn_into::<web_sys::Element>().ok())
                    && target.set_pointer_capture(pointer.pointer_id()).is_ok() {
                    drag.set(Some((pointer.pointer_id(),current-side.position(&pointer))));
                }
            },
            onpointermove:move |event| {
                let pointer=event.as_web_event();
                if let Some((id,offset))=drag() && id==pointer.pointer_id(){
                    resize(offset+side.position(&pointer));
                }
            },
            onpointerup:move |_|drag.set(None),
            onpointercancel:move |_|drag.set(None),
            onkeydown:move |event| {
                let delta=match event.key(){
                    Key::ArrowRight|Key::ArrowUp=>10.0,
                    Key::ArrowLeft|Key::ArrowDown=>-10.0,
                    _=>return,
                };
                event.prevent_default();
                resize(if matches!(side,Side::Top){current-delta}else{current+delta});
            },
        }
    }
}
