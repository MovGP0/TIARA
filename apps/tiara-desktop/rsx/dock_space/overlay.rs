use super::{Navigation, Window, Zone, closest, consume, navigate};
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsCast;

crate::instrument_view!(DockOverlay, Snapshot, DockCommand, render);

#[derive(Deserialize, Clone, Copy)]
struct Rect {
    left: f64,
    top: f64,
    width: f64,
    height: f64,
}
impl Rect {
    fn style(self) -> String {
        let Self {
            left,
            top,
            width,
            height,
        } = self;
        format!("left:{left}px;top:{top}px;width:{width}px;height:{height}px")
    }
}

#[derive(Deserialize)]
struct Bar {
    id: String,
    bounds: Rect,
    rect: Rect,
    row: bool,
    ratio: f64,
}

#[derive(Deserialize)]
struct Preview {
    x: f64,
    y: f64,
    name: Option<String>,
    rect: Option<Rect>,
    zone: Option<String>,
}

#[derive(Deserialize)]
struct Snapshot {
    bars: Vec<Bar>,
    drag: Option<Preview>,
    menu: Option<Menu>,
}

#[derive(Deserialize)]
struct Menu {
    x: f64,
    y: f64,
    source: String,
    count: usize,
    next: Option<String>,
    windows: Option<Vec<Window>>,
    panel: bool,
    busy: Option<bool>,
    disabled: bool,
}

#[derive(Clone, Serialize)]
#[serde(tag = "type")]
enum DockCommand {
    ResizeEvent { id: String, ratio: f64 },
    SplitCommand { group: String, zone: Zone },
    UnsplitCommand,
    DetachCommand { target: Option<String> },
    CloseCommand,
    DismissCommand,
}

fn resize(event: &PointerEvent, row: bool, bounds: Rect) -> Option<f64> {
    let pointer = event.as_web_event();
    let divider = closest(&pointer, ".dock-divider")?;
    if !divider.has_pointer_capture(pointer.pointer_id()) {
        return None;
    }
    let frame = divider
        .closest(".dock-space")
        .ok()??
        .get_bounding_client_rect();
    let ratio = if row {
        (f64::from(pointer.client_x()) - frame.left() - bounds.left) / bounds.width
    } else {
        (f64::from(pointer.client_y()) - frame.top() - bounds.top) / bounds.height
    };
    ratio.is_finite().then_some(ratio)
}

fn divider(bar: &Bar, send: Callback<DockCommand>) -> Element {
    let Bar {
        row,
        bounds,
        rect,
        ratio,
        id,
    } = bar;
    let (row, bounds, ratio, id) = (*row, *bounds, *ratio, id.clone());
    let change = move |ratio| {
        send.call(DockCommand::ResizeEvent {
            id: id.clone(),
            ratio,
        });
    };
    let drag = change.clone();
    let reset = change.clone();
    let orientation = if row { "vertical" } else { "horizontal" };
    rsx! {
        div {
            role:"separator",
            aria_label:"Resize editor groups",
            class:"dock-divider",
            aria_valuemin:"15",
            aria_valuemax:"85",
            aria_valuenow:(100.0*ratio).round().to_string(),
            tabindex:"0",
            aria_orientation:orientation,
            style:rect.style(),
            onpointerdown:move|event|{
                let pointer=event.as_web_event();
                if pointer.button()==0 && let Some(element)=closest(&pointer,".dock-divider"){
                    let _=element.set_pointer_capture(pointer.pointer_id());
                }
            },
            onpointermove:move |event| {
                if let Some(value)=resize(&event,row,bounds) {drag(value);}
            },
            ondoubleclick:move |_|reset(0.5),
            onkeydown:move|event|{
                let next=match event.key(){
                    Key::ArrowLeft|Key::ArrowUp=>ratio-0.05,
                    Key::ArrowRight|Key::ArrowDown=>ratio+0.05,
                    _=>return,
                };
                consume(&event);
                change(next);
            },
        }
    }
}

fn position(element: &web_sys::Element, x: f64, y: f64) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(popup) = element.dyn_ref::<web_sys::HtmlElement>() else {
        return;
    };
    let style = popup.style();
    for (name, origin, limit, size) in [
        ("left", x, window.inner_width(), popup.offset_width()),
        ("top", y, window.inner_height(), popup.offset_height()),
    ] {
        let max = limit.ok().and_then(|v| v.as_f64()).unwrap_or(origin) - f64::from(size) - 5.;
        let px = origin.min(max).max(4.);
        let _ = style.set_property(name, &format!("{px}px"));
    }
    if let Some(first) = popup
        .query_selector("button:enabled")
        .ok()
        .flatten()
        .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok())
    {
        let _ = first.focus();
    }
}

fn popup(menu: &Menu, send: Callback<DockCommand>) -> Element {
    let (x, y) = (menu.x, menu.y);
    let locked = menu.busy.unwrap_or(false);
    let option = |label: &str, command: DockCommand, unavailable: bool| {
        rsx! {
            button {
                r#type:"button",
                role:"menuitem",
                disabled:menu.disabled||unavailable,
                onclick:move |_|send.call(command.clone()),
                "{label}"
            }
        }
    };
    let split = |zone| DockCommand::SplitCommand {
        group: menu.source.clone(),
        zone,
    };
    rsx! {
        div {
            class:"dock-menu",
            role:"menu",
            aria_label:"Tab actions",
            onmounted:move |event|position(&event.as_web_event(),x,y),
            onkeydown:move |event|{
                event.stop_propagation();
                event.as_web_event().stop_propagation();
                if matches!(event.key(),Key::Escape|Key::Tab){
                    event.prevent_default();
                    send.call(DockCommand::DismissCommand);
                } else {
                    navigate(&event,Navigation::Menu);
                }
            },
            {option("Split right",split(Zone::Right),menu.count<2)}
            {option("Split down",split(Zone::Bottom),menu.count<2)}
            if let Some(next)=&menu.next {
                {option("Move to next group",DockCommand::SplitCommand{group:next.clone(),zone:Zone::Center},false)}
                {option("Unsplit all",DockCommand::UnsplitCommand,false)}
            }
            if let Some(windows)=&menu.windows{
                {option("Move to new window",DockCommand::DetachCommand{target:None},locked)}
                for window in windows {
                    {option(&format!("Move to {}",window.label),DockCommand::DetachCommand{target:Some(window.id.clone())},locked)}
                }
            }
            if menu.panel { {option("Close tab",DockCommand::CloseCommand,locked)} }
        }
    }
}

fn render(view: &Snapshot, send: Callback<DockCommand>) -> Element {
    rsx! {
        for bar in &view.bars {
            div { key:"{bar.id}", style:"display:contents", {divider(bar,send)} }
        }
        if let Some(drag)=&view.drag {
            if let Some(rect)=drag.rect {
                div {
                    class:"dock-preview",
                    style:rect.style(),
                    div { "data-zone":drag.zone.as_deref() }
                }
            }
            div {
                class:"dock-ghost",
                left:"{drag.x + 12.0}px",
                top:"{drag.y + 12.0}px",
                {drag.name.as_deref().unwrap_or_default()}
            }
        }
        if let Some(menu)=&view.menu {
            {popup(menu,send)}
        }
    }
}
