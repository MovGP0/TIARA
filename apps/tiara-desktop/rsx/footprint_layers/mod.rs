//! Shared footprint SVG. Standalone marks and the interactive preview use the same geometry.
use dioxus::prelude::*;
use serde::Deserialize;
use std::fmt::Write as _;

type Point = [f64; 2];

crate::instrument_view!(FootprintLayers, Scene, i32, Scene::render);

#[derive(Deserialize)]
pub struct Scene {
    drawing: Option<Drawing>,
    #[serde(default)]
    margin: f64,
    #[serde(default)]
    layer: String,
    artwork: Option<Artwork>,
    #[serde(default)]
    pads: Vec<Pad>,
}

#[derive(Deserialize)]
pub struct Drawing {
    kind: String,
    points: Vec<Point>,
    arcs: Option<Vec<usize>>,
    width: f64,
    fill: bool,
    #[serde(default)]
    dash: String,
}

#[derive(Deserialize)]
struct Artwork {
    rotate: f64,
    zones: Vec<Zone>,
    graphics: Vec<Graphic>,
    texts: Vec<Label>,
}

#[derive(Deserialize)]
struct Zone {
    name: String,
    keepout: bool,
    layers: Vec<String>,
    polygons: Vec<Vec<Point>>,
    arcs: Option<Vec<Vec<usize>>>,
}

#[derive(Deserialize)]
struct Graphic {
    layer: String,
    drawing: Drawing,
    ink: String,
}

#[derive(Deserialize)]
struct Label {
    layer: String,
    ink: String,
    hidden: bool,
    value: String,
    at: Point,
    size: Point,
    angle: f64,
    bold: bool,
    italic: bool,
    justify: Vec<String>,
    frame: Option<Vec<Point>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent pad visibility, stack resolution and display flags"
)]
struct Pad {
    index: i32,
    number: String,
    kind: String,
    angle: f64,
    rotate: f64,
    position: Point,
    size: Point,
    drill: Option<Point>,
    board: bool,
    numbers: bool,
    fit_smd_numbers: bool,
    selected: bool,
    stacked: bool,
    resolved: bool,
    belongs: bool,
    hint: String,
    tone: String,
    contours: Vec<Contour>,
}

#[derive(Deserialize)]
struct Contour {
    w: f64,
    h: f64,
    radius: f64,
    path: Option<String>,
    unknown: bool,
    mx: f64,
    my: f64,
    offset: Option<Point>,
    face: Option<String>,
    ink: Option<String>,
    primitives: Option<Vec<Drawing>>,
}

impl Scene {
    pub fn render(&self, select: Callback<i32>) -> Element {
        let all = self.layer == "all";
        rsx! {
            if let Some(drawing) = &self.drawing {
                {mark(drawing, self.margin)}
            }
            if let Some(artwork) = &self.artwork {
                for zone in &artwork.zones {
                    {zone_path(zone)}
                }
                for graphic in &artwork.graphics {
                    if all || self.layer == graphic.layer {
                        g {
                            color: "{graphic.ink}",
                            title { "{graphic.layer}" }
                            {mark(&graphic.drawing, 0.0)}
                        }
                    }
                }
                for label in &artwork.texts {
                    if !label.hidden && (all || self.layer == label.layer) {
                        {label_text(label, artwork.rotate)}
                    }
                }
            }
            for pad in &self.pads {
                {pad_mark(pad, &self.layer, select)}
            }
        }
    }
}

fn pad_mark(pad: &Pad, layer: &str, select: Callback<i32>) -> Element {
    let all = layer == "all";
    let land = if pad.stacked {
        !pad.contours.is_empty()
    } else if all {
        pad.kind != "np_thru_hole"
    } else {
        pad.belongs
    };
    let drill = pad
        .drill
        .filter(|_| all || layer == "holes" || (pad.resolved && land));
    if drill.is_none() && !land {
        return rsx! {};
    }
    let tone: &str = if pad.selected { "#fff5a0" } else { &pad.tone };
    let turn = pad.rotate - pad.angle;
    let [x, y] = pad.position;
    let index = pad.index;
    rsx! {
        g {
            transform: "translate({x} {y}) rotate({turn})",
            color: "{tone}",
            class: "fp-pad",
            "data-pad": "{pad.number}",
            onclick: move |_| select.call(index),
            title { "{pad.hint}" }
            if land {
                for item in &pad.contours {
                    {contour(item, all)}
                }
            }
            if let Some([w, h]) = drill {
                rect {
                    "data-drill": "",
                    x: "{-w / 2.0}",
                    y: "{-h / 2.0}",
                    width: "{w}",
                    height: "{h}",
                    rx: "{w.min(h) / 2.0}",
                    fill: "#0c1722",
                    stroke: if pad.selected { tone } else { "#b9ccdf" },
                    "vector-effect": "non-scaling-stroke",
                    stroke_width: if pad.selected { "2" } else { "0.75" },
                }
            }
            if pad.numbers && !pad.number.is_empty() {
                {pad_number(pad, turn, drill)}
            }
        }
    }
}

fn pad_number(pad: &Pad, turn: f64, drill: Option<Point>) -> Element {
    let bore = drill.filter(|_| pad.stacked);
    let [w, h] = bore.unwrap_or(pad.size);
    let fit = pad.fit_smd_numbers && pad.kind == "smd";
    let along = fit && w > h && ((turn % 180.0).abs() - 90.0).abs() < f64::EPSILON;
    let angle = if pad.board { pad.angle } else { -turn };
    let length = f64::from(u32::try_from(pad.number.encode_utf16().count()).unwrap_or(u32::MAX));
    let size = if fit {
        (0.85 * h).min(0.95 * w / length)
    } else {
        ((if bore.is_some() { 0.8 } else { 0.42 }) * h).min(0.8 * w / length)
    };
    rsx! {
        text {
            text_anchor: "middle",
            dominant_baseline: "central",
            font_size: "{size}",
            fill: if drill.is_some() { "white" } else { "#0c1722" },
            font_weight: "650",
            transform: (!along).then(|| format!("rotate({angle})")),
            "{pad.number}"
        }
    }
}

fn contour(item: &Contour, all: bool) -> Element {
    let [dx, dy] = item.offset.unwrap_or_default();
    let x = item.w.mul_add(-0.5, dx);
    let y = item.h.mul_add(-0.5, dy);
    let ink = item.ink.as_deref().unwrap_or("currentColor");
    let overlay = item.face.is_some() && all;
    if item.w <= 0.0 || item.h <= 0.0 {
        return rsx! {};
    }
    rsx! {
        if let Some(path) = item.path.as_ref().filter(|_| !item.unknown) {
            path {
                transform: "translate({dx} {dy})",
                d: "{path}",
                fill: "currentColor",
            }
        } else {
            rect {
                x: "{x}",
                y: "{y}",
                width: "{item.w}",
                height: "{item.h}",
                "data-face": item.face.as_deref(),
                rx: (!item.unknown).then(|| item.radius.to_string()),
                fill: if item.unknown { "none" } else { ink },
                fill_opacity: if overlay { "0.32" } else { "1" },
                stroke: if item.unknown { Some("#f8b86d") } else { overlay.then_some(ink) },
                stroke_dasharray: item.unknown.then_some("3 2"),
                stroke_width: "1.5",
                "vector-effect": "non-scaling-stroke",
            }
        }
        if let Some(primitives) = item.primitives.as_ref().filter(|p| !p.is_empty() && !item.unknown) {
            g {
                transform: "translate({dx} {dy})",
                for drawing in primitives {
                    {mark(drawing, item.mx.min(item.my))}
                }
            }
        }
    }
}

fn zone_path(zone: &Zone) -> Element {
    let ink = if zone.keepout { "#ff8b89" } else { "#89aaff" };
    let kind = if zone.keepout { "Keepout" } else { "Zone" };
    let layers = zone.layers.join(", ");
    let title = [zone.name.as_str(), kind, &layers]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    let paths = zone
        .polygons
        .iter()
        .enumerate()
        .map(|(i, points)| {
            let arcs = zone.arcs.as_ref().and_then(|a| a.get(i));
            polygon_path(points, arcs.map_or(&[], Vec::as_slice))
        })
        .collect::<Vec<_>>()
        .join(" ");
    rsx! {
        path {
            fill_rule: "evenodd",
            fill_opacity: "0.15",
            fill: ink,
            stroke: ink,
            "vector-effect": "non-scaling-stroke",
            stroke_width: "1",
            stroke_dasharray: zone.keepout.then_some("5 3"),
            d: "{paths}",
            title { "{title}" }
        }
    }
}

fn label_text(label: &Label, rotate: f64) -> Element {
    let has = |value: &str| label.justify.iter().any(|j| j == value);
    let anchor = if has("left") {
        "start"
    } else if has("right") {
        "end"
    } else {
        "middle"
    };
    let baseline = if has("top") {
        "hanging"
    } else if has("bottom") {
        "text-after-edge"
    } else {
        "central"
    };
    let mirror = if has("mirror") { -1 } else { 1 };
    let [x, y] = label.at;
    let angle = rotate - label.angle;
    let length = f64::from(u32::try_from(label.value.encode_utf16().count()).unwrap_or(u32::MAX))
        * label.size[0]
        * 0.75;
    rsx! {
        g {
            if let Some(frame) = &label.frame {
                polygon {
                    points: point_list(frame),
                    stroke: "{label.ink}",
                    stroke_dasharray: "3 2",
                    fill: "none",
                    "vector-effect": "non-scaling-stroke",
                    stroke_width: "0.75",
                }
            }
            text {
                transform: "translate({x},{y}) rotate({angle}) scale({mirror} 1)",
                fill: "{label.ink}",
                font_weight: if label.bold { "700" } else { "400" },
                font_style: if label.italic { "italic" } else { "normal" },
                font_size: "{label.size[1]}",
                "textLength": "{length}",
                "lengthAdjust": "spacingAndGlyphs",
                text_anchor: anchor,
                dominant_baseline: baseline,
                "{label.value}"
            }
        }
    }
}

pub fn mark(drawing: &Drawing, margin: f64) -> Element {
    let weight = margin.mul_add(2.0, drawing.width).max(0.0);
    let fill = if drawing.fill && drawing.kind != "arc" {
        "currentColor"
    } else {
        "none"
    };
    let pattern: &[f64] = match drawing.dash.as_str() {
        "dash" => &[6.0, 3.0],
        "dot" => &[1.0, 2.0],
        "dash_dot" => &[6.0, 3.0, 1.0, 3.0],
        "dash_dot_dot" => &[6.0, 3.0, 1.0, 3.0, 1.0, 3.0],
        _ => &[],
    };
    let dash = (!pattern.is_empty()).then(|| {
        pattern
            .iter()
            .map(|n| (n * weight).to_string())
            .collect::<Vec<_>>()
            .join(" ")
    });
    macro_rules! shape {
        ($tag:ident, $($args:tt)*) => {
            rsx! {
                $tag {
                    fill: fill,
                    stroke: "currentColor",
                    stroke_width: weight.to_string(),
                    stroke_linecap: "round",
                    stroke_linejoin: "round",
                    stroke_dasharray: dash,
                    $($args)*
                }
            }
        };
    }
    match (drawing.kind.as_str(), drawing.points.as_slice()) {
        ("line", [[x1, y1], [x2, y2], ..]) => shape!(line,
            x1: x1.to_string(),
            y1: y1.to_string(),
            x2: x2.to_string(),
            y2: y2.to_string(),
        ),
        ("rect", [[x, y], [u, v], ..]) => shape!(rect,
            x: x.min(*u).to_string(),
            y: y.min(*v).to_string(),
            width: (x - u).abs().to_string(),
            height: (y - v).abs().to_string(),
        ),
        ("circle", [[x, y], [u, v], ..]) => shape!(circle,
            cx: x.to_string(),
            cy: y.to_string(),
            r: (x - u).hypot(y - v).to_string(),
        ),
        ("poly", points) => {
            shape!(path, d: polygon_path(points, drawing.arcs.as_deref().unwrap_or_default()))
        }
        ("arc", [a, b, c, ..]) => shape!(path, d: arc(*a, *b, *c)),
        ("curve", [[x, y], first, second, end, ..]) => {
            let controls = point_list(&[*first, *second, *end]);
            let path_data = format!("M{x},{y} C{controls}");
            shape!(path, d: path_data)
        }
        _ => rsx! {},
    }
}

fn point_list(points: &[Point]) -> String {
    points
        .iter()
        .map(|[x, y]| format!("{x},{y}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn polygon_path(points: &[Point], arcs: &[usize]) -> String {
    if points.is_empty() {
        return String::new();
    }
    if arcs.is_empty() {
        return format!("M{}Z", point_list(points));
    }
    let mut next = arcs.iter().peekable();
    let mut path = String::new();
    let mut i = 0;
    while i < points.len() {
        path.push(if i == 0 { 'M' } else { 'L' });
        if next.next_if_eq(&&i).is_some() && i + 2 < points.len() {
            path.push_str(&arc(points[i], points[i + 1], points[i + 2])[1..]);
            i += 3;
        } else {
            let [x, y] = points[i];
            let _ = write!(path, "{x},{y}");
            i += 1;
        }
    }
    path.push('Z');
    path
}

// Build the circumcircle relative to the start, preserving small arcs far from the origin.
pub fn arc([x, y]: Point, [mx, my]: Point, [ex, ey]: Point) -> String {
    let bx = mx - x;
    let by = my - y;
    let cx = ex - x;
    let cy = ey - y;
    let bb = bx.mul_add(bx, by * by);
    let cc = cx.mul_add(cx, cy * cy);
    if bb == 0.0 && cc == 0.0 {
        return format!("M {x} {y}");
    }
    if cc.sqrt() <= 1e-12 * bb.sqrt() {
        let r = bb.sqrt() / 2.0;
        return format!("M {x} {y} A {r} {r} 0 0 1 {mx} {my} A {r} {r} 0 0 1 {ex} {ey}");
    }
    let cross = bx.mul_add(cy, -by * cx);
    if cross.abs() <= 1e-12 * bb.max(cc) {
        return format!("M {x} {y} L {ex} {ey}");
    }
    let ux = cy.mul_add(bb, -by * cc) / (2.0 * cross);
    let uy = bx.mul_add(cc, -cx * bb) / (2.0 * cross);
    let r = ux.hypot(uy);
    let large = u8::from(cx.mul_add(uy, -cy * ux) * (-cross) > 0.0);
    let sweep = u8::from(cross > 0.0);
    format!("M {x} {y} A {r} {r} 0 {large} {sweep} {ex} {ey}")
}

/// Unencoded land on the manual drawing canvas, before `KiCad` stack resolution.
pub struct ManualLand<'a> {
    pub number: &'a str,
    pub angle: f64,
    pub position: Point,
    pub size: Point,
    pub drill: Option<Point>,
    pub back: bool,
    pub shape: &'a str,
}

impl ManualLand<'_> {
    pub fn radius(&self, [w, h]: Point) -> f64 {
        match self.shape {
            "circle" | "oval" => w.min(h) / 2.0,
            "roundrect" => w.min(h) / 4.0,
            _ => 0.0,
        }
    }

    fn hint(&self) -> String {
        let format = |v: f64| ((v * 1e5).round() / 1e5).to_string();
        let [x, y] = self.position.map(format);
        let [w, h] = self.size.map(format);
        let number = if self.number.is_empty() {
            "—"
        } else {
            self.number
        };
        let face = if self.back { "B.Cu" } else { "F.Cu" };
        let drill = self.drill.map_or_else(String::new, |size| {
            let [width, height] = size.map(format);
            format!(" · Drill {width} × {height} mm")
        });
        format!(
            "Pad {number} · {} · {w} × {h} mm · X {x} Y {y} · {}°{drill} · {face}",
            self.shape,
            format(self.angle)
        )
    }

    pub fn draw(&self, selected: bool, select: Callback<i32>) -> Element {
        let [w, h] = self.size;
        let pad = Pad {
            index: 0,
            number: self.number.into(),
            kind: if self.drill.is_some() {
                "thru_hole"
            } else {
                "smd"
            }
            .into(),
            angle: self.angle,
            rotate: 0.0,
            position: self.position,
            size: self.size,
            drill: self.drill,
            board: false,
            numbers: true,
            fit_smd_numbers: true,
            selected,
            stacked: false,
            resolved: false,
            belongs: true,
            hint: self.hint(),
            tone: if self.back { "#6baaff" } else { "#f2ae54" }.into(),
            contours: vec![Contour {
                w,
                h,
                radius: self.radius(self.size),
                path: None,
                unknown: false,
                mx: 0.0,
                my: 0.0,
                offset: None,
                face: None,
                ink: None,
                primitives: None,
            }],
        };
        pad_mark(&pad, "all", select)
    }
}
