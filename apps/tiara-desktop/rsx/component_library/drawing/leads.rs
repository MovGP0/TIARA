use super::{Drawing, Pin, count, markup::formatted, svg_point, units};
use dioxus::prelude::*;

fn rows(pin: &Pin, numbers: Vec<String>, pins: &[Pin], size: f64) -> Vec<String> {
    if numbers.len() < 2 {
        return numbers;
    }
    let compact = numbers.join(",");
    let label = format!("[{compact}]");
    if count(label.encode_utf16().count()) * size * 0.6 <= units(pin.length_nm) {
        return vec![label];
    }
    let vertical = matches!(pin.angle, 90.0 | 270.0);
    let [x, y] = pin.position_nm;
    let crowded = numbers.len() > 6
        || pins.len() > 512
        || pins.iter().any(|other| {
            if other.hidden || !pin.angle.total_cmp(&other.angle).is_eq() {
                return false;
            }
            let [ox, oy] = other.position_nm;
            let (axis, distance) = if vertical {
                (y - oy, x - ox)
            } else {
                (x - ox, oy - y)
            };
            axis == 0.0 && distance > 0.0 && units(distance) < count(numbers.len()) * size * 1.1
        });
    if !crowded {
        return numbers;
    }
    vec![if compact.encode_utf16().count() <= 5 {
        compact
    } else {
        format!("{}…", pin.number)
    }]
}

fn lead(shape: &str, length: f64, side: f64) -> Element {
    let radius = (length / 2.0).min(6.35);
    let inverted = matches!(shape, "inverted" | "inverted_clock");
    let high = shape == "edge_clock_high";
    let span = 2.0 * radius;
    let end = if inverted || high {
        length - span
    } else {
        length
    };
    let tip = if high { -span } else { span };
    rsx! {
        g {
            fill: "none",
            stroke: "currentColor",
            stroke_width: "1.524",
            "data-lead-shape": shape,
            line { x2: "{end}" }
            if inverted {
                circle {
                    cx: "{length-radius}",
                    r: "{radius}",
                }
            }
            if high || matches!(shape, "clock" | "clock_low" | "inverted_clock") {
                path {
                    transform: "translate({length} 0)",
                    d: "M 0 {-radius} L {tip} 0 L 0 {radius}",
                }
            }
            if matches!(shape, "input_low" | "clock_low") {
                path { d: "M {length-span} 0 v {side*span} L {length} 0" }
            }
            if shape == "output_low" {
                path { d: "M {length} {side*span} L {length-span} 0" }
            }
            if shape == "non_logic" {
                path {
                    transform: "translate({length} 0)",
                    d: "M -6.35 -6.35 L 6.35 6.35 M -6.35 6.35 L 6.35 -6.35",
                }
            }
        }
    }
}

pub(super) fn terminal(view: &Drawing, indices: &[usize]) -> Element {
    let group: Vec<_> = indices.iter().filter_map(|&i| view.pins.get(i)).collect();
    let Some(&pin) = group.first() else {
        return rsx! {};
    };
    let length = units(pin.length_nm);
    let [x, y] = svg_point(pin.position_nm);
    let flip = matches!(pin.angle, 180.0 | 270.0);
    let side = if flip { 1.0 } else { -1.0 };
    let angle = if flip { 180 } else { 0 };
    let title = group
        .iter()
        .map(|p| p.number.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let focused = group.iter().any(|p| Some(&p.number) == view.focus.as_ref());
    let name_size = units(
        group
            .iter()
            .find(|p| !p.hidden && p.name_size_nm > 0.0)
            .map_or(pin.name_size_nm, |p| p.name_size_nm),
    ) * 1.2;
    let offset = units(view.artwork.name_offset_nm);
    let (anchor, dx, dy) = if offset > 0.0 {
        (
            if flip { "end" } else { "start" },
            length + offset.max(name_size * 0.25),
            0.0,
        )
    } else {
        ("middle", length / 2.0, -side * name_size * 0.65)
    };
    rsx! {
        g {
            "data-library-pin": "{pin.number}",
            "data-focus-pin": focused.then_some(""),
            transform: "translate({x},{y}) rotate({-pin.angle})",
            opacity: if pin.hidden { "0.4" } else { "1" },
            title { "{title} {pin.name}" }
            {lead(&pin.shape, length, side)}
            if pin.electrical == "no_connect" {
                path {
                    "data-library-no-connect": "",
                    d: "M -4 -4 L 4 4 M -4 4 L 4 -4",
                    stroke: "currentColor",
                    stroke_width: "1.524",
                    fill: "none",
                }
            } else {
                circle { r: "1.8" }
            }
            if view.artwork.show_numbers && pin.number != "~" {
                {numbers(pin, &group, &view.pins, side, angle)}
            }
            if view.artwork.show_names && name_size > 0.0 && pin.name != "~" {
                text {
                    font_size: "{name_size}",
                    dominant_baseline: "central",
                    text_anchor: anchor,
                    transform: "translate({dx} {dy}) rotate({angle})",
                    {formatted(&pin.name)}
                }
            }
        }
    }
}

fn numbers(pin: &Pin, group: &[&Pin], pins: &[Pin], side: f64, angle: i32) -> Element {
    let numbered: Vec<_> = group
        .iter()
        .copied()
        .filter(|p| {
            p.number_size_nm > 0.0 && (std::ptr::eq(*p, pin) || !p.hidden || pin.show_stack_numbers)
        })
        .collect();
    let Some(first) = numbered.first() else {
        return rsx! {};
    };
    let number_height = units(first.number_size_nm) * 1.2;
    let length = units(pin.length_nm);
    let rows = rows(
        pin,
        numbered.iter().map(|p| p.number.clone()).collect(),
        pins,
        number_height,
    );
    let fit = rows.len() == 1
        && rows[0] != pin.number
        && length > 0.0
        && count(rows[0].encode_utf16().count()) * number_height * 0.6 > length;
    let low = matches!(pin.shape.as_str(), "input_low" | "clock_low" | "output_low");
    let offset = if low { length.min(12.7) + 2.5 } else { 2.5 };
    let font = if fit {
        number_height * 0.85
    } else {
        number_height
    };
    rsx! {
        text {
            text_anchor: "middle",
            font_size: "{font}",
            "textLength": fit.then(|| length.to_string()),
            "lengthAdjust": "spacingAndGlyphs",
            transform: "translate({length/2.0} {side*offset}) rotate({angle})",
            if rows.len() > 1 {
                for (i, row) in rows.iter().enumerate() {
                    tspan {
                        x: "0",
                        y: "{(count(i+1)-count(rows.len()))*number_height*1.1}",
                        "{row}"
                    }
                }
            } else {
                "{rows[0]}"
            }
        }
    }
}
