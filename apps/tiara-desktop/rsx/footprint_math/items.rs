use super::{
    encode,
    record::{Key, parse},
};
use serde::Serialize;
use wasm_bindgen::prelude::*;

const TITLES: &[(&str, &str)] = &[
    ("pad", "Mechanical hole"),
    ("at", "Board position"),
    ("locked", "Lock"),
    ("placed", "Placed"),
    ("layer", "Copper side"),
    ("descr", "Description"),
    ("tags", "Tags"),
    ("height", "Height"),
    ("attr", "Attributes"),
    ("property", "Property"),
    ("private_layers", "Private layers"),
    ("fp_text", "Text"),
    ("fp_text_box", "Text box"),
    ("fp_line", "Line"),
    ("fp_rect", "Rectangle"),
    ("fp_circle", "Circle"),
    ("fp_arc", "Arc"),
    ("fp_poly", "Polygon"),
    ("fp_curve", "Bézier curve"),
    ("zone", "Zone"),
    ("group", "Group"),
    ("model", "3D model"),
    ("solder_mask_margin", "Mask expansion"),
    ("solder_paste_margin", "Paste margin"),
    ("solder_paste_margin_ratio", "Paste ratio"),
    ("solder_paste_ratio", "Paste ratio"),
    ("clearance", "Clearance"),
    ("zone_connect", "Zone connection"),
    ("thermal_width", "Thermal width"),
    ("thermal_gap", "Thermal gap"),
    ("autoplace_cost90", "90° placement cost"),
    ("autoplace_cost180", "180° placement cost"),
];
const DRAWING: &[(&str, &str)] = &[
    ("line", "(start -1 0) (end 1 0)"),
    ("rect", "(start -1 -1) (end 1 1)"),
    ("circle", "(center 0 0) (end 1 0)"),
    ("arc", "(start -1 0) (mid 0 -1) (end 1 0)"),
    ("poly", "(pts (xy -1 -1) (xy 1 -1) (xy 1 1) (xy -1 1))"),
    ("curve", "(pts (xy -1 0) (xy -1 -1) (xy 1 1) (xy 1 0))"),
];

#[derive(Serialize)]
struct CatalogResponse {
    titles: &'static [(&'static str, &'static str)],
    drawing: &'static [(&'static str, &'static str)],
}

#[wasm_bindgen]
pub fn footprint_catalog() -> Result<String, JsError> {
    encode(&CatalogResponse {
        titles: TITLES,
        drawing: DRAWING,
    })
}

fn lookup<'a>(pairs: &[(&str, &'a str)], tag: &str) -> Option<&'a str> {
    pairs
        .iter()
        .find_map(|&(key, value)| (key == tag).then_some(value))
}

#[wasm_bindgen]
pub fn footprint_primitive(kind: &str) -> String {
    let drawing = lookup(DRAWING, kind).unwrap_or("undefined");
    let style = if matches!(kind, "poly" | "rect" | "circle") {
        "(width 0) (fill yes)"
    } else {
        "(width 0.2)"
    };
    format!("(gr_{kind} {drawing} {style})")
}

fn group(records: &[String], uuid: &str) -> Result<String, JsError> {
    let member = records
        .iter()
        .filter_map(|record| parse(record))
        .find_map(|root| {
            let id = root.read(&[Key::from("uuid"), Key::Index(1)]);
            (!id.is_empty()).then(|| id.to_owned())
        });
    let text = member.as_ref().map(encode).transpose()?.unwrap_or_default();
    Ok(format!(r#""Group" (uuid "{uuid}") (members {text})"#))
}

#[wasm_bindgen]
pub fn footprint_template(tag: &str, records: &str, uuid: &str) -> Result<String, JsError> {
    const FONT: &str = "(effects (font (size 1 1) (thickness 0.15)))";
    let body = match tag {
        "pad" => r#""" np_thru_hole circle (at 0 0) (size 2 2) (drill 2) (layers "*.Cu" "*.Mask")"#
            .into(),
        "locked" | "placed" => "yes".into(),
        "descr" | "tags" => r#""""#.into(),
        "attr" => "smd".into(),
        "private_layers" => r#""User.1""#.into(),
        "property" => format!(r#""Field" "" (at 0 0) (layer "F.Fab") {FONT}"#),
        "fp_text" => format!(r#"user "Note" (at 0 0) (layer "F.SilkS") {FONT}"#),
        "fp_text_box" => format!(r#""Note" (start -3 -2) (end 3 2) (layer "F.SilkS") {FONT}"#),
        "model" => {
            r#""model.step" (offset (xyz 0 0 0)) (scale (xyz 1 1 1)) (rotate (xyz 0 0 0))"#.into()
        }
        "zone" => format!(
            r#"(net 0) (net_name "") (layer "F.Cu") (hatch edge 0.5) (connect_pads (clearance 0)) (min_thickness 0.1) (keepout (tracks not_allowed) (vias not_allowed) (pads allowed) (copperpour not_allowed) (footprints allowed)) (polygon {})"#,
            lookup(DRAWING, "poly").unwrap_or_default()
        ),
        "group" => group(&serde_json::from_str::<Vec<String>>(records)?, uuid)?,
        _ => tag
            .strip_prefix("fp_")
            .and_then(|kind| lookup(DRAWING, kind))
            .map_or_else(
                || "0".to_owned(),
                |shape| {
                    format!(r#"{shape} (stroke (width 0.15) (type default)) (layer "F.SilkS")"#)
                },
            ),
    };
    Ok(format!("({tag} {body})"))
}

#[wasm_bindgen]
pub fn footprint_can_add(tag: &str, tags: Vec<String>) -> bool {
    match tag {
        "at" | "layer" | "solder_paste_ratio" => false,
        "pad" | "group" | "model" | "property" | "zone" => true,
        "solder_paste_margin_ratio" if tags.iter().any(|key| key == "solder_paste_ratio") => false,
        _ => tag.starts_with("fp_") || !tags.into_iter().any(|key| key == tag),
    }
}

#[wasm_bindgen]
pub fn footprint_removable(tag: &str, text: &str) -> bool {
    match tag {
        "at" | "layer" => false,
        "property" | "fp_text" => parse(text).is_none_or(|node| {
            let field = node.read(&[Key::Index(1)]);
            !field.eq_ignore_ascii_case("reference") && !field.eq_ignore_ascii_case("value")
        }),
        "pad" => parse(text).is_some_and(|node| {
            node.find(&[Key::Index(1)])
                .is_some_and(|token| token.value.is_empty())
                && node.read(&[Key::Index(2)]) == "np_thru_hole"
                && ["net", "pinfunction", "pintype", "sim_electrical_type"]
                    .iter()
                    .all(|field| node.find(&[Key::from(*field)]).is_none())
        }),
        _ => true,
    }
}

#[wasm_bindgen]
pub fn footprint_caption(tag: &str, text: &str) -> String {
    let title = lookup(TITLES, tag).unwrap_or(tag);
    if !matches!(
        tag,
        "pad" | "fp_text" | "fp_text_box" | "property" | "group" | "model"
    ) {
        return title.to_owned();
    }
    let Some(node) = parse(text) else {
        return title.to_owned();
    };
    let value = node.read(&[Key::Index(if tag == "fp_text" { 2 } else { 1 })]);
    if value.is_empty() {
        title.to_owned()
    } else if tag == "pad" {
        format!("Pad {value}")
    } else {
        format!(
            "{title} · {}",
            value.rsplit(['/', '\\']).next().unwrap_or_default()
        )
    }
}
