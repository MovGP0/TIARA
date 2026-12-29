//! Extra 2D data for inspecting source footprints. Coordinates are local mm,
//! while pad and text angles in the source are absolute board angles.
//! See the [KiCad writer](https://docs.kicad.org/doxygen/pcb__io__kicad__sexpr_8cpp_source.html).
use serde::Serialize;
use std::io::Result;
use tiara_kicad_sexpr::{Node, invalid};

mod drawing;
#[cfg(test)]
mod tests;
use drawing::{Drawing, Graphic, Text, Zone};

type Point = [f64; 2];

#[derive(Debug, Clone, Serialize)]
pub struct Geometry {
    translate: Point,
    rotate: f64,
    scale: Point,
    pads: Vec<Land>,
    graphics: Vec<Graphic>,
    texts: Vec<Text>,
    zones: Vec<Zone>,
    groups: Vec<Group>,
    warnings: Vec<String>,
}

/// Extract only silk and fabrication drawings. Unrelated preview geometry
/// (for example a courtyard or zone) cannot change electrical assignment.
///
/// # Errors
/// Rejects invalid geometry and fills the board would lose on export.
pub fn board_graphics(root: &Node) -> Result<Vec<tiara_parts::FootprintGraphic>> {
    if root.at(0) != Some("footprint") || root.items().len() > 32_768 {
        return Err(invalid("Expected a bounded footprint definition"));
    }
    let mut graphics = Vec::new();
    for node in root.items().iter().skip(2) {
        if !matches!(
            node.at(0),
            Some("fp_line" | "fp_arc" | "fp_rect" | "fp_circle" | "fp_poly" | "fp_curve")
        ) || !matches!(
            node.value("layer"),
            Some("F.Fab" | "B.Fab" | "F.SilkS" | "B.SilkS")
        ) {
            continue;
        }
        if let Some(fill) = node.child("fill")
            && !matches!(fill.at(1), Some("none" | "no" | "yes" | "solid"))
        {
            return Err(invalid(
                "Only plain or solid footprint graphics can be transferred to PCB Design",
            ));
        }
        graphics.push(drawing::graphic(node)?);
    }
    Ok(graphics)
}

#[derive(Debug, Clone, Serialize)]
struct Group {
    name: String,
    members: usize,
}

#[derive(Debug, Clone, Serialize)]
struct Land {
    delta: Point,
    chamfer: Vec<String>,
    chamfer_ratio: f64,
    mask: f64,
    paste: Point,
    anchor: Option<String>,
    primitives: Vec<Drawing>,
    stacked: bool,
}

fn xy(node: &Node) -> Result<Point> {
    Ok([node.number(1)?, node.number(2)?])
}

fn angle(at: &Node) -> Result<f64> {
    if matches!(at.at(3), None | Some("unlocked")) {
        Ok(0.0)
    } else {
        at.number(3)
    }
}

fn numeric(node: &Node, key: &str) -> Result<Option<f64>> {
    node.child(key).map(|v| v.number(1)).transpose()
}

fn words(node: &Node) -> Result<Vec<String>> {
    (1..node.items().len())
        .map(|i| node.require(i).map(str::to_owned))
        .collect()
}

#[derive(Default)]
struct Margins {
    mask: f64,
    paste: f64,
    ratio: f64,
}

impl Margins {
    fn overrides(&self, n: &Node) -> Result<Self> {
        Ok(Self {
            mask: numeric(n, "solder_mask_margin")?.unwrap_or(self.mask),
            paste: numeric(n, "solder_paste_margin")?.unwrap_or(self.paste),
            ratio: match numeric(n, "solder_paste_margin_ratio")? {
                Some(ratio) => ratio,
                None => numeric(n, "solder_paste_ratio")?.unwrap_or(self.ratio),
            },
        })
    }
}

fn land(defaults: &Margins, pad: &Node) -> Result<Land> {
    let size = xy(pad.need("size")?)?;
    let Margins { mask, paste, ratio } = defaults.overrides(pad)?;
    // The relative margin acts per edge, independently for each dimension.
    let paste = size.map(|d| d.mul_add(ratio, paste).max(-d / 2.0));
    if !paste.iter().all(|v| v.is_finite()) {
        return Err(invalid("Paste margin overflow"));
    }
    let stacked = pad.child("padstack").is_some() && crate::stack::faces(pad).is_none();
    let mut primitives = Vec::new();
    let anchor = if pad.at(3) == Some("custom") {
        let name = pad
            .child("options")
            .and_then(|n| n.value("anchor"))
            .unwrap_or("circle");
        if !matches!(name, "rect" | "circle") {
            return Err(invalid(format!("Unsupported custom pad anchor {name}")));
        }
        if let Some(shapes) = pad.child("primitives") {
            for primitive in shapes.items().iter().skip(1) {
                primitives.push(drawing::shape(primitive)?);
            }
        }
        Some(name.to_owned())
    } else {
        None
    };
    Ok(Land {
        delta: pad
            .child("rect_delta")
            .map(xy)
            .transpose()?
            .unwrap_or_default(),
        chamfer: pad
            .child("chamfer")
            .map(words)
            .transpose()?
            .unwrap_or_default(),
        chamfer_ratio: numeric(pad, "chamfer_ratio")?.unwrap_or_default(),
        mask,
        paste,
        anchor,
        primitives,
        stacked,
    })
}

/// Read supplemental drawing data without modifying the source or its pad order.
///
/// # Errors
/// Returns an error when the requested view cannot faithfully locate a feature.
pub fn geometry(root: &Node) -> Result<Geometry> {
    if root.at(0) != Some("footprint") {
        return Err(invalid("Expected a footprint"));
    }
    let (translate, rotate, scale) = match (root.child("at"), root.child("transform")) {
        (Some(_), Some(_)) => return Err(invalid("Conflicting footprint placements")),
        (Some(at), None) => (xy(at)?, angle(at)?, [1.0; 2]),
        (None, Some(transform)) => (
            transform
                .child("translate")
                .map(xy)
                .transpose()?
                .unwrap_or_default(),
            numeric(transform, "rotate")?.unwrap_or_default(),
            transform
                .child("scale")
                .map(xy)
                .transpose()?
                .unwrap_or([1.0; 2]),
        ),
        (None, None) => ([0.0; 2], 0.0, [1.0; 2]),
    };
    let mut result = Geometry {
        translate,
        rotate,
        scale,
        pads: Vec::new(),
        graphics: Vec::new(),
        texts: Vec::new(),
        zones: Vec::new(),
        groups: Vec::new(),
        warnings: Vec::new(),
    };
    if root.items().len() > 32_768 {
        return Err(invalid("Footprint exceeds the 2D preview limit"));
    }
    let margins = Margins::default().overrides(root)?;
    for node in root.items().iter().skip(2) {
        match node.at(0).unwrap_or_default() {
            "pad" => result.pads.push(land(&margins, node)?),
            "fp_text" | "property" if node.child("at").is_some() => {
                result.texts.push(drawing::text(node)?);
            }
            "fp_text_box" => result.texts.push(drawing::text(node)?),
            "group" => result.groups.push(Group {
                name: node.at(1).unwrap_or_default().into(),
                members: node
                    .child("members")
                    .map_or(0, |m| m.items().len().saturating_sub(1)),
            }),
            "zone" => result.zones.push(drawing::zone(node)?),
            "fp_line" | "fp_arc" | "fp_rect" | "fp_circle" | "fp_poly" | "fp_curve" => {
                result.graphics.push(drawing::graphic(node)?);
            }
            other
                if result.warnings.len() < 8
                    && (other.starts_with("fp_")
                        || matches!(other, "image" | "dimension" | "table" | "barcode")) =>
            {
                result.warnings.push(format!(
                    "{other} is preserved but omitted from this preview."
                ));
            }
            _ => (),
        }
    }
    if result.pads.iter().any(|pad| pad.stacked) {
        result
            .warnings
            .push("Layer-specific padstack overrides are shown as dashed bounds.".into());
    }
    Ok(result)
}
