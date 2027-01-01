use super::{Circuit, Draft, Editor, Image, Point as Pin, Row, Section, review::Item};
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use wasm_bindgen::JsCast;

impl Section {
    const fn name(self) -> &'static str {
        match self {
            Self::Parts => "parts",
            Self::Wires => "wires",
            Self::Labels => "labels",
        }
    }
}

#[derive(Clone, Copy)]
struct Point {
    x: f64,
    y: f64,
}

impl From<Pin> for Point {
    fn from(pin: Pin) -> Self {
        // Draw incomplete coordinates at zero without making them snap targets.
        Self {
            x: pin.x.unwrap_or(f64::NAN),
            y: pin.y.unwrap_or(f64::NAN),
        }
    }
}

impl Item<'_> {
    fn caption(self) -> String {
        match self {
            Self::Part(part) => {
                let name = if part.label.is_empty() {
                    &part.kind
                } else {
                    &part.label
                };
                if part.value.is_empty() {
                    name.clone()
                } else {
                    format!("{name} {}", part.value)
                }
            }
            Self::Label(label) if label.text.is_empty() => "?".into(),
            Self::Label(label) => label.text.clone(),
            Self::Wire(_) => String::new(),
        }
    }

    fn voltage(self) -> bool {
        matches!(self, Self::Part(part) if part.kind=="V")
    }
}

struct Snapshot<'a> {
    width: f64,
    height: f64,
    selected: Row,
    circuit: &'a Circuit,
}

impl Snapshot<'_> {
    fn bound(&self, point: Point) -> Point {
        let clamp = |value: f64, size: f64| value.round().max(0.0).min(size - 1.0);
        Point {
            x: clamp(point.x, self.width),
            y: clamp(point.y, self.height),
        }
    }

    fn snap(&self, mut point: Point, pin: usize, mut radius: f64) -> Point {
        if let Some(other) = self
            .circuit
            .get(self.selected)
            .and_then(|item| item.pins().nth(1 - pin))
            .map(Point::from)
        {
            if (other.x - point.x).abs() < radius {
                point.x = other.x;
            }
            if (other.y - point.y).abs() < radius {
                point.y = other.y;
            }
        }
        let mut snapped = point;
        for (row, item) in self.circuit.rows() {
            if row == self.selected || row.section == Section::Labels {
                continue;
            }
            for target in item.pins().map(Point::from) {
                let gap = (target.x - point.x).hypot(target.y - point.y);
                if gap < radius {
                    snapped = target;
                    radius = gap;
                }
            }
        }
        snapped
    }

    fn size(&self) -> f64 {
        self.width.max(self.height * 1.4) / 140.0
    }
}

pub(super) struct Drag {
    pointer: i32,
    pin: usize,
    svg: web_sys::Element,
}

impl Drag {
    fn begin(event: &PointerEvent, pin: usize) -> Option<Self> {
        let pointer = event.as_web_event();
        if pointer.button() != 0 || !pointer.is_primary() {
            return None;
        }
        let svg = pointer
            .target()?
            .dyn_into::<web_sys::Element>()
            .ok()?
            .closest("svg")
            .ok()??;
        event.prevent_default();
        let pointer = pointer.pointer_id();
        svg.set_pointer_capture(pointer).ok()?;
        Some(Self { pointer, pin, svg })
    }

    fn follow(&self, event: &PointerEvent, view: &Snapshot<'_>) -> Option<Pin> {
        let pointer = event.as_web_event();
        if pointer.pointer_id() != self.pointer {
            return None;
        }
        view.circuit.get(view.selected)?;
        let bounds = self.svg.get_bounding_client_rect();
        // xMidYMid meet centers the image inside the scaled viewport.
        let scale = (bounds.width() / view.width).min(bounds.height() / view.height);
        if scale <= 0.0 {
            return None;
        }
        let x = f64::from(pointer.client_x()) - bounds.left() - bounds.width() / 2.0;
        let y = f64::from(pointer.client_y()) - bounds.top() - bounds.height() / 2.0;
        let point = view.bound(Point {
            x: x / scale + view.width / 2.0,
            y: y / scale + view.height / 2.0,
        });
        let point = if pointer.alt_key() {
            point
        } else {
            view.snap(point, self.pin, 10.0 / scale)
        };
        Some(Pin {
            x: Some(point.x),
            y: Some(point.y),
        })
    }
}

pub(super) fn render(
    draft: &Draft,
    image: &Image,
    editor: Editor,
    mut drag: Signal<Option<Drag>>,
) -> Element {
    let width = f64::from(image.width);
    let height = f64::from(image.height);
    let view = &Snapshot {
        width,
        height,
        circuit: &draft.circuit,
        selected: draft.selected,
    };
    rsx! {
        div {
            class: "image-viewport",
            svg {
                "aria-label": "Schematic preview",
                role: "img",
                width: "{draft.zoom}%",
                height: "{draft.zoom}%",
                view_box: "0 0 {view.width} {view.height}",
                onpointermove: move |event| {
                    if let Some(active) = drag.peek().as_ref() {
                        let next = {
                            let current=editor.state.peek();
                            active.follow(&event,&Snapshot{width,height,circuit:&current.circuit,selected:current.selected})
                        };
                        if let Some(point)=next {
                            editor.change(|draft|draft.move_pin(active.pin,point));
                        }
                    }
                },
                onlostpointercapture: move |_| drag.set(None),
                g { "data-rsx-slot": "bitmap" }
                if draft.visible {
                    for (row, item) in view.circuit.rows().filter(|(row, _)| *row != view.selected) {
                        {mark(view, row, item, editor)}
                    }
                    if let Some(chosen) = view.circuit.get(view.selected) {
                        {mark(view, view.selected, chosen, editor)}
                        for (pin, point) in chosen.pins().enumerate() {
                            {handle(view.bound(point.into()), view.size(), chosen.voltage(), pin, drag)}
                        }
                    }
                }
            }
        }
    }
}

fn handle(
    point: Point,
    size: f64,
    voltage: bool,
    pin: usize,
    mut drag: Signal<Option<Drag>>,
) -> Element {
    let label = match (voltage, pin) {
        (true, 0) => "+",
        (true, _) => "−",
        (false, 0) => "A",
        (false, _) => "B",
    };
    rsx! {
        g {
            transform: "translate({point.x} {point.y})",
            class: "image-handle",
            "data-pin": "{pin}",
            onpointerdown: move |event| {
                if let Some(active) = Drag::begin(&event, pin) { drag.set(Some(active)); }
            },
            circle {
                r: "{size * 1.9}",
                fill: "#6245ce",
                stroke: "white",
                stroke_width: "{size * 0.36}"
            }
            text {
                text_anchor: "middle",
                y: "{size * 0.83}",
                font_weight: "bold",
                font_size: "{size * 2.4}",
                fill: "white",
                "{label}"
            }
        }
    }
}

fn mark(view: &Snapshot<'_>, row: Row, item: Item<'_>, editor: Editor) -> Element {
    let points: Vec<_> = item.pins().map(|pin| view.bound(pin.into())).collect();
    let a = points[0];
    let b = points.get(1).copied().unwrap_or(a);
    let size = view.size();
    let x = a.x.midpoint(b.x);
    let y = a.y.midpoint(b.y);
    let length = (b.x - a.x).hypot(b.y - a.y);
    let angle = (b.y - a.y).atan2(b.x - a.x).to_degrees();
    let caption = item.caption();
    let ground = matches!(item, Item::Part(part) if part.kind == "GND");
    let offset = if ground { size * 6.0 } else { 0.0 };
    let label_x = (x + offset)
        .min(size.mul_add(-4.0, view.width))
        .max(size * 4.0);
    let label_y = size
        .mul_add(if points.len() == 2 { 0.85 } else { -2.6 }, y)
        .min(view.height - size)
        .max(size * 3.0);
    rsx! {
        g {
            key: "{row.section.name()}{row.index}",
            "data-overlay": row.section.name(),
            "data-active": "{row == view.selected}",
            class: "image-mark",
            onclick: move |_| editor.select(row),
            title {
                if caption.is_empty() { "Wire {row.index + 1}" } else { "{caption}" }
            }
            if row.section == Section::Wires {
                {wire_shape(a, b, size)}
            }
            if row.section == Section::Parts {
                g {
                    transform: "translate({x} {y}) rotate({angle})",
                    stroke: "currentColor",
                    stroke_width: "{size * 0.55}",
                    fill: "currentColor",
                    fill_opacity: ".15",
                    if item.voltage() || ground {
                        circle { r: "{(size * 2.0).max(length / 2.0 + size)}" }
                    } else {
                        rect {
                            x: "{-length / 2.0 - size}",
                            y: "{-size * 4.0}",
                            width: "{size.mul_add(2.0, length)}",
                            height: "{size * 8.0}",
                            rx: "{size}"
                        }
                    }
                }
            }
            for point in points {
                circle {
                    cx: "{point.x}",
                    cy: "{point.y}",
                    r: "{size * 0.86}",
                    fill: "currentColor",
                    stroke: "white",
                    stroke_width: "{size * 0.3}"
                }
            }
            if !caption.is_empty() {
                text {
                    x: "{label_x}",
                    y: "{label_y}",
                    font_size: "{size * 2.55}",
                    text_anchor: "middle",
                    fill: "currentColor",
                    stroke: "white",
                    stroke_width: "{size * 1.1}",
                    "paint-order": "stroke",
                    stroke_linejoin: "round",
                    font_weight: "bold",
                    "{caption}"
                }
            }
        }
    }
}

fn wire_shape(a: Point, b: Point, size: f64) -> Element {
    rsx! {
        line {
            x1: "{a.x}",
            y1: "{a.y}",
            x2: "{b.x}",
            y2: "{b.y}",
            stroke_width: "{size * 2.8}",
            stroke: "transparent"
        }
        line {
            x1: "{a.x}",
            y1: "{a.y}",
            x2: "{b.x}",
            y2: "{b.y}",
            stroke_width: "{size}",
            stroke: "currentColor",
            opacity: ".8"
        }
    }
}
