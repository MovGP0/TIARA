use super::{Bounds, Extents, GRID, Point, symbol::Rotation};
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use wasm_bindgen::JsCast;

#[derive(Deserialize)]
struct Group {
    id: i64,
    name: String,
    parent: Option<i64>,
    members: Vec<i64>,
    #[serde(default)]
    ports: Vec<Port>,
}

#[derive(Deserialize)]
struct Frames {
    groups: Vec<Group>,
    active: Option<i64>,
    selected: HashSet<i64>,
    enabled: bool,
    objects: Extents,
}

#[derive(Serialize)]
struct SelectGroupCommand {
    id: i64,
    add: bool,
}

crate::instrument_view!(SheetGroupFrames, Frames, SelectGroupCommand, frames);

fn frames(view: &Frames, send: Callback<SelectGroupCommand>) -> Element {
    let objects: HashMap<_, _> = view
        .objects
        .entries()
        .filter_map(|(id, area)| id.map(|id| (id, area)))
        .collect();
    rsx! {
        for group in view.groups.iter().filter(|group|group.parent==view.active) {
            if let Some(area)=group.members.iter().filter_map(|id|objects.get(id).copied()).reduce(Bounds::merge) {
                {frame(view,group,area,send)}
            }
        }
    }
}

fn focus_sheet(target: Option<web_sys::EventTarget>) {
    if let Some(element) = target.and_then(|t| t.dyn_into::<web_sys::Element>().ok())
        && let Ok(Some(svg)) = element.closest("svg")
    {
        // SVGElement and HTMLElement both implement the DOM focus method.
        let _ = svg.unchecked_ref::<web_sys::HtmlElement>().focus();
    }
}

fn caption(name: &str, width: f64) -> String {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "nonnegative whole character count"
    )]
    let limit = ((width - 16.0) / 7.0).floor().max(4.0) as usize;
    if name.encode_utf16().count() <= limit {
        return name.to_owned();
    }
    let prefix: Vec<_> = name.encode_utf16().take(limit - 1).collect();
    String::from_utf16_lossy(&prefix) + "…"
}

#[allow(
    clippy::suboptimal_flops,
    reason = "Round grid coordinates before adding the SVG frame padding, as in JavaScript"
)]
fn frame(
    view: &Frames,
    group: &Group,
    area: Bounds,
    send: Callback<SelectGroupCommand>,
) -> Element {
    let id = group.id;
    let enabled = view.enabled;
    let disabled = !enabled;
    let pressed = group.members.iter().all(|id| view.selected.contains(id));
    let x = area.left * GRID - 14.0;
    let y = area.top * GRID - 44.0;
    let width = (area.right - area.left) * GRID + 28.0;
    let height = (area.bottom - area.top) * GRID + 58.0;
    let label = caption(&group.name, width);
    rsx! {
        g {
            key:"{id}",
            "data-group-outline":"{id}",
            class:"group-outline",
            role:"button",
            "aria-label":"Select group {group.name}",
            "aria-pressed":"{pressed}",
            "aria-disabled":"{disabled}",
            "tabindex":enabled.then_some("0"),
            onpointerdown:move |event| {
                let native=event.as_web_event();
                if enabled && native.button()==0 && native.is_primary() {
                    event.prevent_default();
                    event.stop_propagation();
                    native.stop_propagation();
                    focus_sheet(native.target());
                    send.call(SelectGroupCommand{id,add:native.shift_key()});
                }
            },
            onclick:move |event| {
                let native=event.as_web_event();
                if enabled && native.detail()==0 {
                    send.call(SelectGroupCommand{id,add:native.shift_key()});
                }
            },
            onkeydown:move |event| {
                let native=event.as_web_event();
                if enabled && matches!(native.key().as_str(),"Enter"|" ") {
                    event.prevent_default();
                    event.stop_propagation();
                    native.stop_propagation();
                    if !native.repeat() {
                        focus_sheet(native.target());
                        send.call(SelectGroupCommand{id,add:native.shift_key()});
                    }
                }
            },
            title { "{group.name} · Select the group, then drag a component or use the arrow keys." }
            for class in ["group-frame","group-hit"] {
                rect {
                    key:"{class}",
                    x:x,
                    y:y,
                    width:width,
                    height:height,
                    rx:6,
                    class:class,
                }
            }
            text { x:x+8.0, y:y+4.0, "{label}" }
        }
    }
}

#[derive(Deserialize)]
struct Port {
    key: String,
    at: Point,
    bus: bool,
}

#[derive(Deserialize)]
struct Part {
    id: i64,
    at: Point,
    #[serde(default)]
    rotation: Rotation,
    #[serde(default)]
    mirrored: bool,
    pins: Vec<Pin>,
}

#[derive(Deserialize)]
struct Pin {
    offset: Point,
}

#[derive(Deserialize)]
struct Ports {
    groups: Vec<Group>,
    active: Option<i64>,
    parts: Vec<Part>,
    wires: Vec<(i64, Point, Point)>,
}

struct Anchors<'a> {
    parts: HashMap<i64, &'a Part>,
    wires: HashMap<i64, (Point, Point)>,
}

impl Anchors<'_> {
    // Follow local drag anchors until the router returns the re-segmented wires.
    fn position(&self, key: &str) -> Option<Point> {
        let mut fields = key.split(':');
        let kind = fields.next()?;
        let id = fields.next()?.parse::<i64>().ok()?;
        let index = fields.next()?;
        match kind {
            "pin" => {
                let part = self.parts.get(&id)?;
                let pin = part.pins.get(index.parse::<usize>().ok()?)?;
                let offset = part.rotation.orient(pin.offset, part.mirrored);
                Some(Point {
                    x: part.at.x + offset.x,
                    y: part.at.y + offset.y,
                })
            }
            "wire" => {
                let &(from, to) = self.wires.get(&id)?;
                Some(if index == "0" { from } else { to })
            }
            _ => None,
        }
    }
}

crate::instrument_view!(SheetGroupPorts, Ports, (), ports);

fn ports(view: &Ports, _send: Callback<()>) -> Element {
    let anchors = Anchors {
        parts: view.parts.iter().map(|part| (part.id, part)).collect(),
        wires: view
            .wires
            .iter()
            .map(|&(id, from, to)| (id, (from, to)))
            .collect(),
    };
    rsx! {
        for group in view.groups.iter().filter(|group|group.parent==view.active || Some(group.id)==view.active) {
            g {
                key:"{group.id}",
                "data-group-ports":"{group.id}",
                "pointer-events":"none",
                for port in &group.ports {
                    {render_port(group,port,anchors.position(&port.key).unwrap_or(port.at))}
                }
            }
        }
    }
}

fn render_port(group: &Group, port: &Port, at: Point) -> Element {
    let kind = if port.bus { "bus port" } else { "port" };
    let x = at.x * GRID;
    let y = at.y * GRID;
    rsx! {
        g {
            key:"{port.key}",
            "data-group-port":"{port.key}",
            "data-bus":"{port.bus}",
            role:"img",
            "aria-label":"{group.name} {kind} {port.key}",
            transform:"translate({x} {y})",
            if port.bus {
                rect { x:-5,y:-5,width:10,height:10,rx:1 }
            } else {
                circle { r:5 }
            }
        }
    }
}
