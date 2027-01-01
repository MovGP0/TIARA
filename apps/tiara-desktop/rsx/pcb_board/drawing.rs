//! Interactive copper views use the same package and pad geometry as print.
use super::{Pad, Part, Point, Side, Track, artwork, xy};
use dioxus::prelude::*;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

crate::instrument_view!(BoardCopper, Copper, (), copper);
crate::instrument_view!(BoardPad, PadSnapshot, (), individual_pad);
crate::instrument_view!(BoardPackages, Packages, (), packages);

#[derive(Deserialize)]
struct Copper {
    tracks: Vec<Track>,
    proposed: Option<Vec<Track>>,
    accepted: BTreeSet<String>,
    layer: Side,
    net: String,
    track: Option<usize>,
}

fn points(trace: &Track) -> String {
    trace
        .points
        .iter()
        .map(|[x, y]| format!("{x},{y}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn copper(view: &Copper, _: Callback<()>) -> Element {
    rsx! {
        for active in [false,true] {
            for (index,trace) in view.tracks.iter().enumerate().filter(|(_,trace)| (trace.layer.unwrap_or(Side::Front)==view.layer)==active){
                {track(view,index,trace,active)}
            }
        }
        for (index,trace) in view.proposed.iter().flatten().enumerate().filter(|(_,trace)|view.accepted.contains(&trace.net)){
            polyline{
                "data-proposed-track":index,
                "data-net":"{trace.net}",
                points:points(trace),
                fill:"none",
                stroke_width:trace.width,
                stroke_linejoin:"round",
                stroke_linecap:"round",
                stroke:if view.net.is_empty()||view.net==trace.net{"#59f5e3"}else{"#59f5e346"},
                title{"{trace.net} · Proposed · {trace.width} mm"}
            }
        }
    }
}

fn track(view: &Copper, index: usize, trace: &Track, active: bool) -> Element {
    let side = trace.layer.unwrap_or(Side::Front);
    let name = if side == Side::Back { "Back" } else { "Front" };
    let selected = view.track == Some(index);
    let color = if selected {
        "#fff"
    } else if view.net == trace.net {
        "#ffed80"
    } else if side == Side::Back {
        "#70baff"
    } else {
        "#ee8560"
    };
    let path = points(trace);
    rsx! {
        g{
            "data-track":index,
            "data-net":"{trace.net}",
            "data-layer":side.label(),
            opacity:if active||selected{"1"}else{"0.5"},
            title{"{trace.net} · {name} · {trace.width} mm"}
            polyline{
                points:"{path}",
                fill:"none",
                stroke:"transparent",
                stroke_width:"9",
                "vector-effect":"non-scaling-stroke",
            }
            polyline{
                points:"{path}",
                fill:"none",
                stroke_width:trace.width,
                stroke_linejoin:"round",
                stroke_linecap:"round",
                stroke:color,
            }
        }
    }
}

#[derive(Deserialize)]
struct PadSnapshot {
    reference: String,
    rotation: i32,
    pad: Pad,
    layer: Side,
    highlight: bool,
}

fn individual_pad(view: &PadSnapshot, _: Callback<()>) -> Element {
    pad(
        &view.reference,
        view.rotation,
        &view.pad,
        0,
        view.layer,
        view.highlight,
    )
}

fn rotate([x, y]: Point, rotation: i32) -> Point {
    match rotation.rem_euclid(360) {
        90 => [-y, x],
        180 => [-x, -y],
        270 => [y, -x],
        _ => [x, y],
    }
}

fn pad(
    reference: &str,
    rotation: i32,
    item: &Pad,
    index: usize,
    side: Side,
    highlight: bool,
) -> Element {
    let [x, y] = rotate(item.at, rotation);
    let face = item
        .stack
        .as_ref()
        .filter(|_| side == Side::Back)
        .map(|stack| &stack.back);
    let [dx, dy] = face.map_or([0.0, 0.0], |face| face.offset);
    let [w, h] = face.map_or(item.size, |face| face.size);
    let radius = match face.map_or(item.shape.as_str(), |face| face.shape.as_str()) {
        "roundrect" => item.radius.unwrap_or_default(),
        "rect" => 0.0,
        _ => w.min(h) / 2.0,
    };
    let number = if item.number.is_empty() {
        "hole"
    } else {
        &item.number
    };
    let suffix = item
        .net
        .as_ref()
        .filter(|net| !net.is_empty())
        .map_or_else(String::new, |net| format!(" · {net}"));
    let layers = item.layers.join(", ");
    let angle = f64::from(rotation) + item.angle;
    let diameter = w.min(h);
    let count = u32::try_from(item.number.encode_utf16().count())
        .unwrap_or(u32::MAX)
        .max(1);
    let font = diameter.min(diameter * 1.3 / f64::from(count)) * 0.6;
    rsx! {
        g{
            transform:"translate({x} {y})",
            "data-pad":"{item.number}",
            "data-pad-index":index,
            "data-net":item.net.clone(),
            opacity:if side==Side::Back&&item.drill.is_none(){"0.4"}else{"1"},
            class:if highlight{"pcb-pad highlight"}else{"pcb-pad"},
            title{"{reference}.{number}{suffix} · {layers}"}
            g{
                transform:"rotate({angle})",
                rect{
                    x:dx-w/2.0,
                    y:dy-h/2.0,
                    width:w,
                    height:h,
                    rx:radius,
                    fill:if item.kind=="np_thru_hole"{"#adbdc1"}else{"#f5be68"},
                }
                if let Some([a,b])=item.drill{
                    rect{
                        x:-a/2.0,
                        y:-b/2.0,
                        width:a,
                        height:b,
                        rx:a.min(b)/2.0,
                        fill:"#090f17",
                    }
                }
            }
            if item.drill.is_none()&&!item.number.is_empty(){
                text{
                    text_anchor:"middle",
                    "dominant-baseline":"central",
                    fill:"#422409",
                    font_size:font,
                    "{item.number}"
                }
            }
        }
    }
}

#[derive(Deserialize)]
struct Packages {
    parts: Vec<Part>,
    selected: Option<String>,
    preview: Option<Preview>,
    extent: f64,
    visible: BTreeMap<String, bool>,
    layer: Side,
    net: String,
}
#[derive(Deserialize)]
struct Preview {
    reference: String,
    at: Point,
}

fn packages(view: &Packages, _: Callback<()>) -> Element {
    rsx! {
        for part in &view.parts{
            {component(view,part)}
        }
    }
}

fn bounds(part: &Part) -> [f64; 4] {
    if part.pads.is_empty() {
        return [-1.0, -1.0, 2.0, 2.0];
    }
    let mut left = f64::INFINITY;
    let mut right = f64::NEG_INFINITY;
    let mut top = f64::INFINITY;
    let mut bottom = f64::NEG_INFINITY;
    for item in &part.pads {
        let [x, y] = rotate(item.at, part.rotation);
        let angle = (f64::from(part.rotation) + item.angle).to_radians();
        let cosine = angle.cos().abs();
        let sine = angle.sin().abs();
        let [w, h] = item.size;
        let dx = w.mul_add(cosine, h * sine) / 2.0;
        let dy = w.mul_add(sine, h * cosine) / 2.0;
        left = left.min(x - dx);
        right = right.max(x + dx);
        top = top.min(y - dy);
        bottom = bottom.max(y + dy);
    }
    [
        left - 0.6,
        top - 0.6,
        right - left + 1.2,
        bottom - top + 1.2,
    ]
}

fn component(view: &Packages, part: &Part) -> Element {
    let preview = view
        .preview
        .as_ref()
        .filter(|item| item.reference == part.reference);
    let Some(at) = preview.map(|item| item.at).or(part.at) else {
        return rsx! {};
    };
    let active = preview.is_some() || view.selected.as_ref() == Some(&part.reference);
    let [x, y, w, h] = bounds(part);
    let [px, py] = at;
    let position = xy(at);
    rsx! {
        g{
            "data-package":"{part.reference}",
            transform:"translate({px} {py})",
            opacity:if preview.is_some(){"0.7"}else{"1"},
            title{"{part.reference} · {part.footprint} · {position}"}
            rect{
                x:x,
                y:y,
                width:w,
                height:h,
                rx:"0.35",
                fill:if active{"#bcbcff22"}else{"#fff0"},
                stroke:if active{"#c7bfff"}else{"#9bc8b1"},
                stroke_width:if active{"1.8"}else{"1"},
                stroke_dasharray:active.then_some("4 3"),
                "vector-effect":"non-scaling-stroke",
            }
            text{
                x:x + w/2.0,
                y:y - 0.55,
                text_anchor:"middle",
                fill:"#e7fff5",
                font_size:(view.extent*0.027).min(1.7),
                "{part.reference}"
            }
            if !part.graphics.is_empty(){
                g{
                    transform:"rotate({part.rotation})",
                    "pointer-events":"none",
                    for side in ["frontSilk","backSilk","frontAssembly","backAssembly"]{
                        if view.visible.get(side)==Some(&true){
                            g{
                                "data-text-layer":side,
                                {artwork::ink(&part.reference,&part.graphics,side)}
                            }
                        }
                    }
                }
            }
            for (index,item) in part.pads.iter().enumerate(){
                {pad(&part.reference,part.rotation,item,index,view.layer,!view.net.is_empty()&&item.net.as_ref()==Some(&view.net))}
            }
        }
    }
}
