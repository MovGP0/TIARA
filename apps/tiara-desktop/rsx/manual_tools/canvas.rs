use super::{
    InputPoint, Item, Point, Tool, Unit, complete,
    drawing::{delta, draw, moved, shape},
    mm, show, suffix,
};
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use js_sys::{Function, Reflect};
use serde::{Deserialize, Serialize};
use wasm_bindgen::{JsCast, JsValue};

#[derive(Deserialize)]
struct Spec {
    origin: InputPoint,
    items: Vec<Item>,
}

#[derive(Deserialize)]
struct Snapshot {
    spec: Spec,
    selected: i32,
    unit: Unit,
    tool: Tool,
    step: f64,
    snap: bool,
    grid: String,
}

impl Snapshot {
    fn snap(&self, point: Point) -> Point {
        point.map(|n| {
            mm(if self.snap {
                (n / self.step + 0.5).floor() * self.step
            } else {
                n
            })
        })
    }

    const fn hint(&self) -> &'static str {
        match self.tool {
            Tool::Select => "Drag an item to move it. Drag empty space to pan.",
            Tool::Pad => "Click to place a numbered pad. The next pad copies its settings.",
            Tool::Line => "Drag from start to end.",
            Tool::Rect => "Drag between opposite corners.",
            Tool::Circle => "Drag from the center to the circumference.",
            Tool::Arc => "Drag between endpoints, then edit Mid X and Mid Y to set the curve.",
            Tool::Text => "Click to place text, then edit the label.",
            Tool::Origin => "Click to set the mounting point. The items stay in place.",
        }
    }
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum CanvasEvent {
    #[serde(rename = "OriginEvent")]
    Origin { point: Point },
    #[serde(rename = "SelectEvent")]
    Select { index: usize },
    #[serde(rename = "PlaceEvent")]
    Place {
        item: Item,
        #[serde(skip_serializing_if = "Option::is_none")]
        index: Option<usize>,
    },
}

crate::instrument_view!(ManualCanvas, Snapshot, CanvasEvent, render);

fn method(object: &JsValue, key: &str) -> Option<Function> {
    Reflect::get(object, &key.into()).ok()?.dyn_into().ok()
}

fn values<const N: usize>(object: &JsValue, keys: [&str; N]) -> Option<[f64; N]> {
    let mut result = [0.0; N];
    for (number, key) in result.iter_mut().zip(keys) {
        *number = Reflect::get(object, &key.into()).ok()?.as_f64()?;
    }
    Some(result)
}

type Matrix = [f64; 6];

fn inverse(svg: &web_sys::Element) -> Option<Matrix> {
    let matrix = method(svg, "getScreenCTM")?.call0(svg).ok()?;
    let inverse = method(&matrix, "inverse")?.call0(&matrix).ok()?;
    values(&inverse, ["a", "b", "c", "d", "e", "f"])
}

fn project(event: &web_sys::MouseEvent, [xx, yx, xy, yy, tx, ty]: Matrix) -> Point {
    let x = f64::from(event.client_x());
    let y = f64::from(event.client_y());
    [
        xx.mul_add(x, xy.mul_add(y, tx)),
        yx.mul_add(x, yy.mul_add(y, ty)),
    ]
}

fn target(event: &web_sys::MouseEvent) -> Option<web_sys::Element> {
    event.target()?.dyn_into().ok()
}

fn bounds(event: &MouseEvent) -> Option<[f64; 4]> {
    let strip = target(&event.as_web_event())?
        .closest(".mf-canvas-tools")
        .ok()??;
    let group = strip
        .next_element_sibling()?
        .query_selector("[data-scene]")
        .ok()??;
    let bbox = method(&group, "getBBox")?.call0(&group).ok()?;
    values(&bbox, ["x", "y", "width", "height"])
}

#[derive(Clone, Copy)]
enum Mode {
    Pan,
    Move(usize),
    Draw(Tool),
    Origin,
}

#[derive(Clone, Copy)]
struct Gesture {
    id: i32,
    start: Point,
    center: Point,
    matrix: Matrix,
    mode: Mode,
}

enum Ghost {
    Origin(Point),
    Item(Item, Option<usize>),
}

struct Canvas {
    center: Point,
    width: f64,
    drag: Option<Gesture>,
    ghost: Option<Ghost>,
    cursor: Option<Point>,
}

impl Default for Canvas {
    fn default() -> Self {
        Self {
            center: [0.0; 2],
            width: 38.1,
            drag: None,
            ghost: None,
            cursor: None,
        }
    }
}

impl Canvas {
    fn zoom(&mut self, ratio: f64) {
        self.width = (self.width * ratio).clamp(0.1, 5000.0);
    }

    fn fit(&mut self, bbox: Option<[f64; 4]>, [ox, oy]: Point) {
        let [x, y, w, h] = bbox.unwrap_or_default();
        if w == 0.0 && h == 0.0 {
            self.center = [0.0; 2];
            self.width = 38.1;
            return;
        }
        let left = x.min(ox);
        let top = y.min(oy);
        let right = (x + w).max(ox);
        let bottom = (y + h).max(oy);
        self.center = [left.midpoint(right), top.midpoint(bottom)];
        self.width = ((right - left).max(2.0 * (bottom - top)).max(1.0) * 1.25).min(5000.0);
    }

    fn cancel(&mut self) {
        self.drag = None;
        self.ghost = None;
    }

    fn start(&mut self, event: &PointerEvent, view: &Snapshot) -> Option<()> {
        let pointer = event.as_web_event();
        if pointer.button() > 1 || !pointer.is_primary() || self.drag.is_some() {
            return None;
        }
        let element = target(&pointer)?;
        let svg = element.closest("svg").ok()??;
        let matrix = inverse(&svg)?;
        event.prevent_default();
        // End a pending properties edit before the drag opens its own undo entry.
        if let Some(focus) = method(&svg, "focus") {
            let options = js_sys::Object::new();
            let _ = Reflect::set(&options, &"preventScroll".into(), &JsValue::TRUE);
            let _ = focus.call1(&svg, &options);
        }
        let hit = element
            .closest("[data-item]")
            .ok()?
            .and_then(|el| el.get_attribute("data-item")?.parse().ok());
        let mode = match (pointer.button(), view.tool, hit) {
            (1, _, _) | (_, Tool::Select, None) => Mode::Pan,
            (_, Tool::Select, Some(i)) => Mode::Move(i),
            (_, Tool::Origin, _) => Mode::Origin,
            (_, tool, _) => Mode::Draw(tool),
        };
        let id = pointer.pointer_id();
        svg.set_pointer_capture(id).ok()?;
        self.drag = Some(Gesture {
            id,
            start: project(&pointer, matrix),
            center: self.center,
            matrix,
            mode,
        });
        self.trace(event, view, false);
        Some(())
    }

    fn trace(
        &mut self,
        event: &PointerEvent,
        view: &Snapshot,
        finish: bool,
    ) -> Option<CanvasEvent> {
        let pointer = event.as_web_event();
        let matrix = match self.drag {
            Some(gesture) => gesture.matrix,
            None => inverse(&target(&pointer)?.closest("svg").ok()??)?,
        };
        let point = project(&pointer, matrix);
        let end = view.snap(point);
        self.cursor = Some(end);
        let gesture = self.drag.filter(|g| g.id == pointer.pointer_id())?;
        if finish {
            self.cancel();
        }
        let (item, index) = match gesture.mode {
            Mode::Pan => {
                self.center = delta(gesture.center, delta(point, gesture.start));
                return None;
            }
            Mode::Origin => {
                if finish {
                    return Some(CanvasEvent::Origin { point: end });
                }
                self.ghost = Some(Ghost::Origin(end));
                return None;
            }
            Mode::Move(index) => {
                let by = view.snap(delta(point, gesture.start));
                if finish && by[0] == 0.0 && by[1] == 0.0 {
                    return Some(CanvasEvent::Select { index });
                }
                (moved(view.spec.items.get(index)?, by), Some(index))
            }
            Mode::Draw(tool) => (
                draw(tool, view.snap(gesture.start), end, &view.spec.items),
                None,
            ),
        };
        if finish {
            Some(CanvasEvent::Place { item, index })
        } else {
            self.ghost = Some(Ghost::Item(item, index));
            None
        }
    }
}

fn render(view: &Snapshot, send: Callback<CanvasEvent>) -> Element {
    let mut canvas = use_signal(Canvas::default);
    let state = use_context::<Signal<Snapshot>>();
    let select = use_callback(|_: i32| {});
    let current = canvas.read();
    let origin = match current.ghost {
        Some(Ghost::Origin(point)) => point,
        _ => complete(view.spec.origin).unwrap_or_default(),
    };
    let [x, y] = current.center;
    let w = current.width;
    let unit = view.unit;
    rsx! {
        div {
            class: "mf-strip mf-canvas-tools",
            span { "{view.hint()}" }
            button {
                r#type: "button",
                aria_label: "Zoom out drawing",
                onclick: move |_| canvas.write().zoom(1.5),
                "−"
            }
            button {
                r#type: "button",
                onclick: move |event| canvas.write().fit(bounds(&event), origin),
                "Fit"
            }
            button {
                r#type: "button",
                aria_label: "Zoom in drawing",
                onclick: move |_| canvas.write().zoom(1.0 / 1.5),
                "+"
            }
        }
        svg {
            class: "mf-canvas",
            role: "img",
            "aria-label": "Footprint drawing",
            "tabindex": "-1",
            "data-select": "{view.tool == Tool::Select}",
            view_box: "{x-w/2.0} {y-w/4.0} {w} {w/2.0}",
            onkeydown: move |event| {
                if event.key() == Key::Escape && canvas.peek().drag.is_some() {
                    event.prevent_default();
                    canvas.write().cancel();
                }
            },
            onpointerdown: move |event| {
                canvas.write().start(&event, &state.peek());
            },
            onpointermove: move |event| {
                canvas.write().trace(&event, &state.peek(), false);
            },
            onpointerup: move |event| {
                let action = canvas.write().trace(&event, &state.peek(), true);
                if let Some(message) = action {
                    send.call(message);
                }
            },
            onlostpointercapture: move |_| canvas.write().cancel(),
            onpointercancel: move |_| canvas.write().cancel(),
            {scene(view, &current, origin, select)}
        }
        div {
            class: "mf-coordinates",
            span {
                if let Some([a,b]) = current.cursor {
                    "X {show(Some(a), unit)}   Y {show(Some(b), unit)} {suffix(unit)}"
                } else {
                    "X → · Y ↓"
                }
            }
            span { "Origin {show(Some(origin[0]), unit)}, {show(Some(origin[1]), unit)} {suffix(unit)}" }
        }
    }
}

fn scene(view: &Snapshot, canvas: &Canvas, [ox, oy]: Point, select: Callback<i32>) -> Element {
    let [x, y] = canvas.center;
    let width = canvas.width;
    let size = width / 750.0;
    let dot = view.step * (width / 120.0 / view.step).ceil().max(1.0);
    let left = width.mul_add(-2.0, x);
    let top = y - width;
    let selected = usize::try_from(view.selected).ok();
    rsx! {
        defs {
            pattern {
                id: "{view.grid}",
                x: "{-dot/2.0}",
                y: "{-dot/2.0}",
                width: "{dot}",
                height: "{dot}",
                "patternUnits": "userSpaceOnUse",
                circle {
                    cx: "{dot/2.0}",
                    cy: "{dot/2.0}",
                    r: "{size}",
                    fill: "#46627a",
                }
            }
        }
        rect {
            x: "{left}",
            y: "{top}",
            width: "{4.0*width}",
            height: "{2.0*width}",
            fill: "url(#{view.grid})",
        }
        path {
            d: "M{left} 0h{4.0*width} M0 {top}v{2.0*width}",
            stroke: "#445871",
            "vector-effect": "non-scaling-stroke",
            stroke_width: "1",
        }
        g {
            "data-scene": "",
            for (index, item) in view.spec.items.iter().enumerate() {
                g {
                    key: "{index}",
                    "data-item": "{index}",
                    {shape(match &canvas.ghost {
                        Some(Ghost::Item(ghost, Some(i))) if *i == index => ghost,
                        _ => item,
                    }, selected == Some(index), select)}
                }
            }
        }
        if let Some(Ghost::Item(item, None)) = &canvas.ghost {
            g {
                opacity: "0.75",
                {shape(item, true, select)}
            }
        }
        g {
            transform: "translate({ox},{oy}) scale({size})",
            fill: "none",
            stroke: "#ff8098",
            stroke_width: "2",
            "pointer-events": "none",
            circle { r: "7" }
            path { d: "M-14 0H-3 M3 0H14 M0 -14V-3 M0 3V14" }
        }
    }
}
