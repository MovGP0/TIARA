//! Coordinate-bearing lists are format-specific. In particular `at` is a
//! position on pads and labels, but a legacy inch transform on a model.
use super::{Node, Result, tag};

pub(super) fn spatial(node: &Node) -> Result<bool> {
    let name = tag(node);
    if node.text().is_some() && !matches!(name, "locked" | "placed") {
        return Err(format!("Unsupported footprint attribute {name}."));
    }
    match name {
        "at" | "transform" => {
            Err("Set a local origin on a library footprint without board placement.".into())
        }
        "property" if node.child("at").is_none() => {
            // Older library files also have non-graphical key/value pairs.
            if node.items().len() == 3 && node.at(1).is_some() && node.at(2).is_some() {
                Ok(false)
            } else {
                Err("Cannot locate a footprint property without an explicit position.".into())
            }
        }
        "pad" | "property" | "model" | "zone" | "fp_text" | "fp_text_box" | "fp_line"
        | "fp_rect" | "fp_arc" | "fp_circle" | "fp_curve" | "fp_poly" => Ok(true),
        "version"
        | "generator"
        | "generator_version"
        | "tedit"
        | "tstamp"
        | "uuid"
        | "layer"
        | "locked"
        | "placed"
        | "descr"
        | "tags"
        | "height"
        | "attr"
        | "group"
        | "private_layers"
        | "net_tie_pad_groups"
        | "duplicate_pad_numbers_are_jumpers"
        | "jumper_pin_groups"
        | "embedded_fonts"
        | "embedded_files"
        | "zone_connect"
        | "clearance"
        | "solder_mask_margin"
        | "solder_paste_margin"
        | "solder_paste_ratio"
        | "solder_paste_margin_ratio"
        | "thermal_width"
        | "thermal_gap"
        | "autoplace_cost90"
        | "autoplace_cost180"
        | "allow_soldermask_bridges" => Ok(false),
        _ => Err(format!(
            "Cannot move the origin with unsupported footprint item {name}."
        )),
    }
}

// Permit only known non-spatial fields or well-defined local coordinate
// systems. Future controls, e.g. cached text polygons, need their own rules.
pub(super) fn translate(parent: &str, key: &str) -> Result<bool> {
    let (positions, unchanged) = match parent {
        "pad" => ("at",
            "size layers drill property clearance solder_mask_margin solder_paste_margin
             solder_paste_ratio solder_paste_margin_ratio zone_connect thermal_width thermal_bridge_width
             thermal_gap thermal_bridge_angle die_length roundrect_rratio chamfer chamfer_ratio rect_delta
             options primitives remove_unused_layers keep_end_layers zone_layer_connections
             net pinfunction pintype sim_electrical_type padstack teardrops tenting covering plugging
             capping filling"),
        "fp_text" | "property" => ("at", "layer hide show_name do_not_autoplace unlocked effects knockout"),
        "fp_text_box" => ("start end pts", "layer hide effects angle margins border stroke knockout"),
        "fp_line" | "fp_rect" | "fp_arc" | "fp_circle" | "fp_poly" | "fp_curve" =>
            ("start end center mid pts", "layer stroke width fill solder_mask_margin"),
        "zone" => ("polygon", "net net_name layer layers name hatch priority connect_pads min_thickness
             filled_areas_thickness keepout placement fill"),
        "polygon" => ("pts", ""),
        "pts" => ("xy arc", ""),
        "arc" => ("start mid end", ""),
        "model" if key == "at" => return Err("Cannot move a model with a legacy inch-based at transform. Convert it to a millimetre offset first.".into()),
        "model" => ("offset", "hide rotate scale opacity"),
        "offset" => ("xyz", ""),
        _ => return Err(format!("Unsupported coordinate frame {parent}.")),
    };
    if positions.split_ascii_whitespace().any(|name| name == key) {
        Ok(true)
    } else if matches!(key, "uuid" | "tstamp" | "id" | "locked")
        || unchanged.split_ascii_whitespace().any(|name| name == key)
    {
        Ok(false)
    } else {
        Err(format!(
            "Cannot move the origin with unsupported {parent} field {key}."
        ))
    }
}
