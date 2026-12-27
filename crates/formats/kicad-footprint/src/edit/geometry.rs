//! Validate geometric constraints before replacing any source bytes.
use super::validate::{
    angle, atom, constraint, exact, need, number, pair, positive, scalar, unique, values,
};
use super::{Node, Result, flag, tag};

pub fn points(pts: &Node, minimum: usize) -> Result<usize> {
    let mut count = 0;
    for pt in &pts.items()[1..] {
        match pt.at(0) {
            Some("xy") => {
                pair(pt)?;
                count += 1;
            }
            Some("arc") => {
                arc(pt)?;
                count += 2;
            }
            _ => return Err("Expected xy or arc vertices".into()),
        }
    }
    if count < minimum {
        return Err("Too few vertices".into());
    }
    Ok(count)
}

fn arc(n: &Node) -> Result<()> {
    let [x, y] = pair(need(n, "start")?)?;
    let [x1, y1] = pair(need(n, "mid")?)?;
    let [x2, y2] = pair(need(n, "end")?)?;
    if (x1 - x).mul_add(y2 - y, -(x2 - x) * (y1 - y)).abs() < 1e-14 {
        return Err("Degenerate three-point arc".into());
    }
    Ok(())
}

pub fn graphic(n: &Node, primitive: bool) -> Result<()> {
    let name = tag(n);
    let kind = name
        .strip_prefix(if primitive { "gr_" } else { "fp_" })
        .ok_or("Unsupported graphic")?;
    unique(n, &[])?;
    if primitive && n.items().iter().skip(1).any(|v| v.text().is_some()) {
        return Err("Invalid custom primitive".into());
    }
    if !primitive {
        atom(need(n, "layer")?, 1)?;
    }
    let width = match (n.child("width"), n.child("stroke")) {
        (Some(width), None) => scalar(width)?,
        (None, Some(stroke)) => {
            unique(stroke, &[])?;
            if let Some(t) = stroke.child("type")
                && !matches!(
                    t.at(1),
                    Some("solid" | "default" | "dash" | "dot" | "dash_dot" | "dash_dot_dot")
                )
            {
                return Err("Invalid graphic stroke".into());
            }
            scalar(need(stroke, "width")?)?
        }
        (None, None) if primitive => 0.,
        _ => return Err("Expected one graphic width or stroke".into()),
    };
    if width < 0. {
        return Err("Negative stroke width".into());
    }
    let fields: &[&str] = match kind {
        "line" | "rect" => &["start", "end"],
        "circle" => &["center", "end"],
        "arc" => &["start", "mid", "end"],
        _ => &["pts"],
    };
    for key in ["start", "end", "center", "mid", "pts"] {
        if !fields.contains(&key) && n.child(key).is_some() {
            return Err(format!("Unexpected {key} in {name}"));
        }
    }
    if let Some(fill) = n.child("fill") {
        exact(fill, 1)?;
        if !matches!(fill.at(1), Some("yes" | "no" | "solid" | "none")) {
            return Err("Unsupported graphic fill".into());
        }
    }
    match kind {
        "arc" => arc(n)?,
        "line" | "rect" | "circle" => {
            let start = pair(need(n, if kind == "circle" { "center" } else { "start" })?)?;
            let end = pair(need(n, "end")?)?;
            let dx = (end[0] - start[0]).abs();
            let dy = (end[1] - start[1]).abs();
            if dx + dy == 0. || kind == "rect" && dx.min(dy) == 0. {
                return Err("Degenerate footprint graphic".into());
            }
        }
        "poly" => {
            points(need(n, "pts")?, 3)?;
        }
        "curve" => {
            let pts = need(n, "pts")?;
            if points(pts, 4)? != 4 || pts.child("arc").is_some() {
                return Err("Expected four cubic control points".into());
            }
        }
        _ => return Err(format!("Unsupported graphic {name}")),
    }
    Ok(())
}

fn custom(node: &Node) -> Result<()> {
    let opts = need(node, "options")?;
    unique(opts, &[])?;
    let anchor = need(opts, "anchor")?;
    exact(anchor, 1)?;
    if !matches!(anchor.at(1), Some("rect" | "circle")) {
        return Err("Invalid custom pad anchor".into());
    }
    if let Some(clear) = opts.child("clearance") {
        exact(clear, 1)?;
        if !matches!(clear.at(1), Some("outline" | "convexhull")) {
            return Err("Invalid custom clearance".into());
        }
    }
    let primitives = need(node, "primitives")?;
    if primitives.items().len() == 1 {
        return Err("No custom pad primitives".into());
    }
    for item in &primitives.items()[1..] {
        graphic(item, true)?;
    }
    Ok(())
}

fn drill(n: &Node, size: [f64; 2], hole: bool) -> Result<()> {
    let Some(drill) = n.child("drill") else {
        return if hole {
            Err("Missing through-hole drill".into())
        } else {
            Ok(())
        };
    };
    unique(drill, &[])?;
    let oval = drill.at(1) == Some("oval");
    let start = 1 + usize::from(oval);
    let width = number(drill, start)?;
    let second = oval && drill.at(start + 1).is_some();
    let height = if second {
        number(drill, start + 1)?
    } else {
        width
    };
    let offset = drill.child("offset").map(pair).transpose()?;
    exact(
        drill,
        start + usize::from(second) + usize::from(offset.is_some()),
    )?;
    if !hole {
        if width == 0. && !oval && offset.is_some() {
            return Ok(());
        }
        return Err("A surface pad cannot have a drill".into());
    }
    positive(width)?;
    positive(height)?;
    let shift = offset.unwrap_or_default();
    if n.at(3) != Some("custom")
        && (2.0_f64.mul_add(shift[0].abs(), width) > size[0] + 1e-9
            || 2.0_f64.mul_add(shift[1].abs(), height) > size[1] + 1e-9)
    {
        return Err("Drill extends beyond the pad".into());
    }
    Ok(())
}

fn shape(node: &Node, size: [f64; 2]) -> Result<()> {
    let kind = atom(node, 3)?;
    for (field, allowed) in [
        ("primitives", "custom"),
        ("options", "custom"),
        ("rect_delta", "trapezoid"),
        ("chamfer", "roundrect"),
        ("chamfer_ratio", "roundrect"),
        ("roundrect_rratio", "roundrect"),
    ] {
        if node.child(field).is_some() && kind != allowed {
            return Err(format!("{field} is incompatible with {kind}"));
        }
    }
    match kind {
        "circle" if (size[0] - size[1]).abs() > 1e-9 => {
            return Err("Circle requires equal dimensions".into());
        }
        "circle" | "rect" | "oval" => (),
        "roundrect" => {
            for field in ["roundrect_rratio", "chamfer_ratio"] {
                if let Some(ratio) = node.child(field)
                    && !(0.0..=0.5).contains(&scalar(ratio)?)
                {
                    return Err(format!("Invalid {field}"));
                }
            }
            if let Some(corners) = node.child("chamfer") {
                values(
                    corners,
                    &["top_left", "top_right", "bottom_left", "bottom_right"],
                )?;
            }
        }
        "trapezoid" => {
            let [dx, dy] = pair(need(node, "rect_delta")?)?;
            if dx.abs() >= size[1] || dy.abs() >= size[0] || dx != 0. && dy != 0. {
                return Err("Invalid trapezoid delta".into());
            }
        }
        "custom" => custom(node)?,
        _ => return Err(format!("Unsupported pad shape {kind}")),
    }
    Ok(())
}

pub fn pad(n: &Node) -> Result<()> {
    n.require(1).map_err(|e| e.to_string())?;
    let hole = match atom(n, 2)? {
        "thru_hole" | "np_thru_hole" => true,
        "smd" | "connect" | "non_component" => false,
        _ => return Err("Invalid pad type".into()),
    };
    let at = need(n, "at")?;
    angle(at)?;
    if at.items().len() > 4 || at.at(3) == Some("unlocked") {
        return Err("Invalid pad angle".into());
    }
    let size = pair(need(n, "size")?)?;
    for dim in size {
        positive(dim)?;
    }
    let layers = need(n, "layers")?;
    values(layers, &[])?;
    if n.at(2) != Some("np_thru_hole")
        && !layers
            .items()
            .iter()
            .any(|layer| layer.text().is_some_and(|s| s.ends_with(".Cu")))
    {
        return Err("Electrical pad requires a copper layer".into());
    }
    for key in ["locked", "remove_unused_layers", "keep_end_layers"] {
        flag(n, key)?;
    }
    for item in &n.items()[4..] {
        if item.text().is_none() {
            constraint(item)?;
        } else if item.text() != Some("locked") {
            return Err("Unexpected pad attribute".into());
        }
    }
    shape(n, size)?;
    drill(n, size, hole)
}
