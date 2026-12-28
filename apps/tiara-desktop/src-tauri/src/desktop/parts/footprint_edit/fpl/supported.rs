//! Check the source before reducing it to physical pads. Never drop copper
//! artwork, net ties, cutouts, keepouts or unrecognised electrical records.
use super::{Result, error};
use tiara_kicad_sexpr::Node;

const RULES: &[&str] = &[
    "solder_mask_margin",
    "solder_paste_margin",
    "solder_paste_margin_ratio",
    "clearance",
    "zone_connect",
    "thermal_width",
    "thermal_gap",
    "thermal_bridge_angle",
    "thermal_bridge_width",
    "allow_soldermask_bridges",
];

fn pad(node: &Node, rules: &mut bool) -> Result<()> {
    for name in [
        "at",
        "size",
        "layers",
        "drill",
        "padstack",
        "roundrect_rratio",
    ] {
        if node.children(name).count() > 1 {
            return Err(format!("Ambiguous pad {name} cannot be converted to FPL."));
        }
    }
    for field in node.items().iter().skip(4) {
        let key = field.at(0).ok_or("Unknown KiCad pad attribute.")?;
        match key {
            "at" | "size" | "layers" | "roundrect_rratio" | "uuid" | "tstamp" | "locked" => {}
            "drill"
                if field.children("offset").count() <= 1
                    && field.items().iter().skip(2).all(|n| {
                        n.at(0) == Some("offset")
                            || (field.at(1) == Some("oval") && n.text().is_some())
                    }) => {}
            "padstack" => {
                *rules |= field
                    .children("layer")
                    .any(|layer| RULES.iter().any(|name| layer.child(name).is_some()));
            }
            "remove_unused_layers" | "keep_end_layers"
                if !node.flag(key, false).map_err(error)? => {}
            _ if RULES.contains(&key) => *rules = true,
            _ => {
                return Err(format!(
                    "KiCad pad attribute {key} cannot be transferred safely to FPL."
                ));
            }
        }
    }
    Ok(())
}

pub(super) fn check(root: &Node) -> Result<Vec<String>> {
    let mut artwork = false;
    let mut rules = false;
    let mut embedded = false;
    for field in root.items().iter().skip(2) {
        let key = field.at(0).ok_or("Unknown KiCad footprint attribute.")?;
        match key {
            "version" | "generator" | "generator_version" | "layer" | "uuid" | "tstamp"
            | "descr" | "tags" | "model" | "locked" | "embedded_fonts" => {}
            "attr"
                if field
                    .items()
                    .iter()
                    .skip(1)
                    .all(|v| matches!(v.text(), Some("smd" | "through_hole"))) => {}
            "embedded_files" => embedded = true,
            "pad" => pad(field, &mut rules)?,
            "property" if field.child("layer").is_none() => {}
            "property" | "fp_text" | "fp_text_box" | "fp_line" | "fp_circle" | "fp_rect"
            | "fp_arc" | "fp_curve" | "fp_poly" => {
                let layer = field.value("layer").ok_or("Missing drawing layer.")?;
                if field.children("layer").count() != 1
                    || !matches!(
                        layer,
                        "F.SilkS" | "B.SilkS" | "F.Fab" | "B.Fab" | "F.CrtYd" | "B.CrtYd"
                    )
                {
                    return Err(format!(
                        "Cannot omit {key} on {layer} during FPL conversion."
                    ));
                }
                artwork |= key != "property";
            }
            _ if RULES.contains(&key) => rules = true,
            _ => {
                return Err(format!(
                    "KiCad footprint record {key} cannot be transferred safely to FPL."
                ));
            }
        }
    }
    let mut warnings = Vec::new();
    if artwork {
        warnings.push("Outline drawings, labels and fabrication artwork are omitted.".into());
    }
    if rules {
        warnings.push("Custom clearances, margins and thermal rules are omitted.".into());
    }
    if embedded {
        warnings.push("Embedded files are omitted.".into());
    }
    Ok(warnings)
}
