use super::{Item, Point, Tool, complete, coordinates, mm};
use crate::footprint_layers::{ManualLand, arc};
use dioxus::prelude::*;
use serde_json::{Value, json};
use std::collections::HashSet;

pub(super) fn delta(a: Point, b: Point) -> Point {
    [mm(a[0] - b[0]), mm(a[1] - b[1])]
}

fn plus(a: Point, b: Point) -> Point {
    [mm(a[0] + b[0]), mm(a[1] + b[1])]
}

pub fn moved(item: &Item, by: Point) -> Item {
    let mut next = item.clone();
    for field in ["at", "center", "start", "mid", "end"] {
        if let Some(value) = next.fields.get_mut(field) {
            let [x, y] = coordinates(value);
            *value = json!([x.map(|n| mm(n + by[0])), y.map(|n| mm(n + by[1]))]);
        }
    }
    next
}

pub fn free_number(items: &[Item]) -> String {
    let used: HashSet<_> = items
        .iter()
        .filter_map(|item| item.fields.get("number")?.as_str())
        .collect();
    let mut n = 1;
    while used.contains(n.to_string().as_str()) {
        n += 1;
    }
    n.to_string()
}

fn new_pad(items: &[Item], at: Point) -> Item {
    let mut fields = items
        .iter()
        .rev()
        .find(|item| item.kind == Tool::Pad)
        .map_or_else(
            || {
                serde_json::Map::from_iter([
                    ("mount".into(), json!("throughHole")),
                    ("shape".into(), json!("circle")),
                    ("size".into(), json!([1.6, 1.6])),
                    ("drill".into(), json!([0.8, 0.8])),
                    ("mask".into(), json!(true)),
                    ("paste".into(), json!(false)),
                    ("rotation".into(), json!(0)),
                ])
            },
            |pad| pad.fields.clone(),
        );
    fields.insert("number".into(), Value::String(free_number(items)));
    fields.insert("at".into(), json!(at));
    Item {
        kind: Tool::Pad,
        fields,
    }
}

pub fn draw(kind: Tool, start: Point, to: Point, items: &[Item]) -> Item {
    if kind == Tool::Pad {
        return new_pad(items, to);
    }
    let mut fields = serde_json::Map::from_iter([
        ("layers".into(), json!(["F.SilkS"])),
        ("width".into(), json!(0.127)),
    ]);
    if kind == Tool::Text {
        fields.insert("text".into(), json!("Label"));
        fields.insert("at".into(), json!(to));
        fields.insert("size".into(), json!(1));
        fields.insert("rotation".into(), json!(0));
    } else {
        let end = if start.map(f64::to_bits) == to.map(f64::to_bits) {
            let offset = match kind {
                Tool::Circle => [2.0, 0.0],
                Tool::Rect => [4.0, 2.0],
                _ => [4.0, 0.0],
            };
            plus(start, offset)
        } else {
            to
        };
        let key = if kind == Tool::Circle {
            "center"
        } else {
            "start"
        };
        fields.insert(key.into(), json!(start));
        fields.insert("end".into(), json!(end));
        if kind == Tool::Arc {
            let [x, y] = delta(end, start);
            fields.insert(
                "mid".into(),
                json!(plus(start, [x.midpoint(y), y.midpoint(-x)])),
            );
        }
    }
    Item { kind, fields }
}

fn size(value: &Value) -> Option<Point> {
    complete(coordinates(value)).filter(|[w, h]| *w > 0.0 && *h > 0.0)
}

fn pad(item: &Item, selected: bool, select: Callback<i32>) -> Element {
    let fields = &item.fields;
    let Some(outer) = size(&fields["size"]) else {
        return rsx! {};
    };
    let inner = fields.get("innerSize").and_then(size);
    let drill = fields.get("drill").and_then(size);
    if fields.contains_key("drill") != drill.is_some()
        || fields.contains_key("innerSize") != inner.is_some()
    {
        return rsx! {};
    }
    let position = complete(coordinates(&fields["at"])).unwrap_or_default();
    let angle = fields["rotation"].as_f64().unwrap_or_default();
    let land = ManualLand {
        number: fields["number"].as_str().unwrap_or_default(),
        angle,
        position,
        size: outer,
        drill,
        back: fields["mount"] == "back",
        shape: fields["shape"].as_str().unwrap_or_default(),
    };
    let [x, y] = position;
    rsx! {
        {land.draw(selected, select)}
        if let Some([w, h]) = inner {
            rect {
                transform: "translate({x},{y}) rotate({-angle})",
                x: "{-w / 2.0}",
                y: "{-h / 2.0}",
                width: "{w}",
                height: "{h}",
                rx: "{land.radius([w, h])}",
                fill: "none",
                stroke: "#56e0bc",
                stroke_dasharray: "4 2",
                "vector-effect": "non-scaling-stroke",
                stroke_width: "1.5",
            }
        }
    }
}

pub(super) fn shape(item: &Item, selected: bool, select: Callback<i32>) -> Element {
    let fields = &item.fields;
    if fields
        .values()
        .any(|v| v.is_null() || v.as_array().is_some_and(|a| a.iter().any(Value::is_null)))
    {
        return rsx! {};
    }
    if item.kind == Tool::Pad {
        return pad(item, selected, select);
    }
    let layer = fields["layers"][0].as_str().unwrap_or_default();
    let tone = if selected {
        "#fff5a0"
    } else if layer.ends_with(".CrtYd") {
        "#f397db"
    } else if layer.ends_with(".Fab") {
        "#72c8c0"
    } else {
        "#e2e8ec"
    };
    let point = |name: &str| complete(coordinates(&fields[name])).unwrap_or_default();
    if item.kind == Tool::Text {
        let font = fields["size"].as_f64().unwrap_or_default();
        if font <= 0.0 {
            return rsx! {};
        }
        let [x, y] = point("at");
        let angle = -fields["rotation"].as_f64().unwrap_or_default();
        let scale = if layer.starts_with("B.") { -1 } else { 1 };
        let content = fields["text"].as_str().unwrap_or_default();
        return rsx! {
            text {
                transform: "translate({x},{y}) rotate({angle}) scale({scale} 1)",
                text_anchor: "middle",
                dominant_baseline: "central",
                fill: tone,
                font_size: "{font}",
                "{content}"
            }
        };
    }
    let [x, y] = point("end");
    let [a, b] = point(if item.kind == Tool::Circle {
        "center"
    } else {
        "start"
    });
    let path_data = match item.kind {
        Tool::Arc => arc([a, b], point("mid"), [x, y]),
        Tool::Line => format!("M{a} {b} L{x} {y}"),
        _ => format!("M{a} {b}H{x}V{y}H{a}Z"),
    };
    let width = fields["width"].as_f64().unwrap_or_default().max(0.0);
    rsx! {
        g {
            fill: "none",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            for (color, weight, effect) in [("transparent", 11.0, Some("non-scaling-stroke")), (tone, width, None)] {
                if item.kind == Tool::Circle {
                    circle {
                        cx: "{a}",
                        cy: "{b}",
                        r: "{(x-a).hypot(y-b)}",
                        stroke: color,
                        stroke_width: "{weight}",
                        "vector-effect": effect,
                    }
                } else {
                    path {
                        d: "{path_data}",
                        stroke: color,
                        stroke_width: "{weight}",
                        "vector-effect": effect,
                    }
                }
            }
        }
    }
}
