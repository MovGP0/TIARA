//! Structural checks for records edited by the user. Non-edited records
//! stay opaque so newer library data can still be carried through a save.
use super::{Node, Result, flag, geometry, tag};
use std::collections::BTreeSet;

pub fn number(node: &Node, index: usize) -> Result<f64> {
    let value = node.number(index).map_err(|e| e.to_string())?;
    if value.abs() > 2_147.483_647
        && !matches!(
            tag(node),
            "at" | "angle" | "rotate" | "thermal_bridge_angle" | "priority" | "hatch_orientation"
        )
    {
        return Err(format!("{} exceeds board coordinate limits", tag(node)));
    }
    Ok(value)
}

pub fn need<'a>(node: &'a Node, key: &str) -> Result<&'a Node> {
    node.need(key).map_err(|e| e.to_string())
}

pub fn atom(node: &Node, index: usize) -> Result<&str> {
    node.at(index)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("Missing {} value", tag(node)))
}

pub fn exact(node: &Node, n: usize) -> Result<()> {
    if node.items().len() == n + 1 {
        Ok(())
    } else {
        Err(format!("Invalid {} argument count", tag(node)))
    }
}

pub fn scalar(node: &Node) -> Result<f64> {
    exact(node, 1)?;
    number(node, 1)
}

pub fn pair(node: &Node) -> Result<[f64; 2]> {
    exact(node, 2)?;
    Ok([number(node, 1)?, number(node, 2)?])
}

pub fn positive(n: f64) -> Result<()> {
    if n <= 0. {
        return Err("Expected positive dimension".into());
    }
    Ok(())
}

pub fn unique(node: &Node, repeat: &[&str]) -> Result<()> {
    let mut keys = BTreeSet::new();
    for child in &node.items()[1..] {
        if let Some(key) = child.at(0)
            && !repeat.contains(&key)
            && !keys.insert(key)
        {
            return Err(format!("Duplicate {key} in {}", tag(node)));
        }
    }
    Ok(())
}

pub fn values(node: &Node, choices: &[&str]) -> Result<()> {
    let mut found = BTreeSet::new();
    for index in 1..node.items().len() {
        let text = atom(node, index)?;
        if !found.insert(text) || !choices.is_empty() && !choices.contains(&text) {
            return Err(format!("Invalid or duplicate {} value {text}", tag(node)));
        }
    }
    if found.is_empty() {
        return Err(format!("Empty {}", tag(node)));
    }
    Ok(())
}

pub fn angle(node: &Node) -> Result<f64> {
    if node.items().len() < 3 || node.items().len() > 5 {
        return Err("Invalid at record".into());
    }
    for i in [1, 2] {
        if number(node, i)?.abs() > 2_147.483_647 {
            return Err("Position exceeds board limits".into());
        }
    }
    let has_angle = node.at(3).is_some_and(|s| s != "unlocked");
    let angle = if has_angle { number(node, 3)? } else { 0. };
    let count = 3 + usize::from(has_angle);
    if angle.abs() > 360_000.0
        || !(node.items().len() == count
            || node.items().len() == count + 1 && node.at(count) == Some("unlocked"))
    {
        return Err("Invalid angle or trailing placement data".into());
    }
    Ok(angle)
}

pub fn constraint(n: &Node) -> Result<bool> {
    let valid = match tag(n) {
        "solder_mask_margin" | "solder_paste_margin" => scalar(n)?.is_finite(),
        "zone_connect" => {
            matches!(n.at(1), Some("-1" | "0" | "1" | "2" | "3")) && n.items().len() == 2
        }
        "solder_paste_ratio" | "solder_paste_margin_ratio" => (-1.0..=1.0).contains(&scalar(n)?),
        "clearance"
        | "thermal_width"
        | "thermal_gap"
        | "thermal_bridge_width"
        | "die_length"
        | "height" => scalar(n)? >= 0.,
        "thermal_bridge_angle" => scalar(n)?.abs() <= 360.,
        "autoplace_cost90" | "autoplace_cost180" => {
            exact(n, 1).is_ok() && atom(n, 1)?.parse::<u8>().is_ok_and(|v| v <= 10)
        }
        _ => return Ok(false),
    };
    if !valid {
        return Err(format!("Invalid {}", tag(n)));
    }
    Ok(true)
}

fn model(node: &Node) -> Result<()> {
    atom(node, 1)?;
    flag(node, "hide")?;
    if node.child("at").is_some() && node.child("offset").is_some() {
        return Err("Conflicting model offsets".into());
    }
    if let Some(opacity) = node.child("opacity")
        && !(0.0..=1.0).contains(&scalar(opacity)?)
    {
        return Err("Expected model opacity between zero and one".into());
    }
    for key in ["at", "offset", "scale", "rotate"] {
        if let Some(transform) = node.child(key) {
            exact(transform, 1)?;
            let xyz = need(transform, "xyz")?;
            exact(xyz, 3)?;
            for i in 1..=3 {
                let value = xyz.number(i).map_err(|e| e.to_string())?;
                if key == "scale" && value <= 0. || value.abs() > 360_000. {
                    return Err(format!("Invalid model {key}"));
                }
            }
        }
    }
    Ok(())
}

fn text(n: &Node) -> Result<()> {
    atom(n, 1)?;
    let value = if tag(n) == "fp_text_box" { 1 } else { 2 };
    n.require(value).map_err(|e| e.to_string())?;
    if tag(n) == "fp_text" && !matches!(n.at(1), Some("reference" | "value" | "user")) {
        return Err("Unknown footprint text role".into());
    }
    if tag(n) != "property" {
        atom(need(n, "layer")?, 1)?;
        if tag(n) == "fp_text_box" {
            if let Some(points) = n.child("pts") {
                if geometry::points(points, 4)? != 4
                    || n.child("start").is_some()
                    || n.child("end").is_some()
                {
                    return Err("Expected four text box corners".into());
                }
            } else {
                pair(need(n, "start")?)?;
                pair(need(n, "end")?)?;
            }
            if let Some(a) = n.child("angle") {
                scalar(a)?;
            }
        } else {
            need(n, "at")?;
        }
    }
    if let Some(at) = n.child("at") {
        angle(at)?;
    }
    if let Some(effects) = n.child("effects") {
        unique(effects, &[])?;
        let font = need(effects, "font")?;
        unique(font, &[])?;
        for size in pair(need(font, "size")?)? {
            positive(size)?;
        }
        if let Some(width) = font.child("thickness") {
            positive(scalar(width)?)?;
        }
        for key in ["italic", "bold"] {
            flag(font, key)?;
        }
        if let Some(j) = effects.child("justify") {
            values(j, &["left", "right", "top", "bottom", "mirror"])?;
            for sides in [["left", "right"], ["top", "bottom"]] {
                if sides
                    .iter()
                    .all(|side| j.items().iter().any(|n| n.text() == Some(*side)))
                {
                    return Err("Conflicting text justification".into());
                }
            }
        }
    }
    Ok(())
}

fn zone(n: &Node) -> Result<()> {
    if let Some(priority) = n.child("priority") {
        exact(priority, 1)?;
        atom(priority, 1)?
            .parse::<u32>()
            .map_err(|_| "Invalid zone priority")?;
    }
    match (n.child("layer"), n.child("layers")) {
        (Some(layer), None) => {
            atom(layer, 1)?;
        }
        (None, Some(layers)) => values(layers, &[])?,
        _ => return Err("Expected one zone layer assignment".into()),
    }
    need(n, "polygon")?;
    for polygon in n.children("polygon") {
        unique(polygon, &[])?;
        geometry::points(need(polygon, "pts")?, 3)?;
    }
    if let Some(keepout) = n.child("keepout") {
        unique(keepout, &[])?;
        for rule in &keepout.items()[1..] {
            exact(rule, 1)?;
            if !matches!(rule.at(1), Some("allowed" | "not_allowed")) {
                return Err("Invalid keepout rule".into());
            }
        }
    }
    if let Some(hatch) = n.child("hatch") {
        exact(hatch, 2)?;
        if !matches!(hatch.at(1), Some("none" | "edge" | "full")) || number(hatch, 2)? < 0. {
            return Err("Invalid zone hatch".into());
        }
    }
    if let Some(width) = n.child("min_thickness") {
        positive(scalar(width)?)?;
    }
    for item in n.children("fill").chain(n.children("connect_pads")) {
        unique(item, &[])?;
        for child in &item.items()[1..] {
            if child.text().is_none() {
                constraint(child)?;
            }
        }
    }
    Ok(())
}

fn check_arguments(n: &Node) -> Result<()> {
    let (start, allowed): (_, &[&str]) = match tag(n) {
        "group" => (2, &["locked"]),
        "property" | "fp_text" => (3, &["locked", "hide", "unlocked"]),
        "fp_text_box" => (2, &["locked", "hide"]),
        "model" => (2, &["hide"]),
        "fp_arc" | "fp_line" | "fp_circle" | "fp_rect" | "fp_poly" | "fp_curve" | "zone" => {
            (1, &["locked"])
        }
        _ => return Ok(()),
    };
    if n.items()
        .iter()
        .skip(start)
        .filter_map(Node::text)
        .any(|s| !allowed.contains(&s))
    {
        return Err("Unexpected bare item argument".into());
    }
    for key in allowed {
        flag(n, key)?;
    }
    if let Some(layer) = n.child("layer") {
        atom(layer, 1)?;
        if !(layer.items().len() == 2
            || layer.items().len() == 3 && layer.at(2) == Some("knockout"))
        {
            return Err("Invalid layer".into());
        }
    }
    Ok(())
}

pub fn record(node: &Node) -> Result<()> {
    if node.text().is_some() || constraint(node)? {
        return Ok(());
    }
    unique(node, &["polygon", "filled_polygon"])?;
    check_arguments(node)?;
    match tag(node) {
        "locked" | "placed" => match node.at(1) {
            None if node.items().len() == 1 => Ok(()),
            Some("yes" | "no") => exact(node, 1),
            _ => Err("Invalid footprint flag".into()),
        },
        "at" => {
            angle(node)?;
            if node.at(3) == Some("unlocked") || node.items().len() > 4 {
                return Err("Invalid footprint placement".into());
            }
            Ok(())
        }
        "layer" if matches!(node.at(1), Some("F.Cu" | "B.Cu")) => exact(node, 1),
        "descr" | "tags" => {
            exact(node, 1)?;
            node.require(1).map(|_| ()).map_err(|e| e.to_string())
        }
        "private_layers" => values(node, &[]),
        "attr" => {
            values(
                node,
                &[
                    "smd",
                    "through_hole",
                    "board_only",
                    "exclude_from_pos_files",
                    "exclude_from_bom",
                    "exclude_from_sim",
                    "allow_missing_courtyard",
                    "dnp",
                    "allow_soldermask_bridges",
                    "virtual",
                ],
            )?;
            if node
                .items()
                .iter()
                .filter(|n| matches!(n.text(), Some("smd" | "through_hole")))
                .count()
                > 1
            {
                return Err("Conflicting footprint attribute types".into());
            }
            Ok(())
        }
        "model" => model(node),
        "pad" => geometry::pad(node),
        "fp_text" | "fp_text_box" | "property" => text(node),
        "zone" => zone(node),
        "group" => {
            node.require(1).map_err(|e| e.to_string())?;
            need(node, "members")?;
            Ok(())
        }
        _ => geometry::graphic(node, false),
    }
}
