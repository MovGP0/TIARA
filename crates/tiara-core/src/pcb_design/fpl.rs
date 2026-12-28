//! Hand off verified physical FPL stacks. The shared drill is at the pad
//! position and each contour's offset is expressed in local pad axes.
use super::{
    BTreeSet, Deserialize, Land, MAX_SHAPES, Point, Serialize, dimensions, location, name,
};
use tiara_parts::{CopperFace, Footprint, Pad};

#[cfg(test)]
mod tests;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct FplSource {
    pub library: String,
    pub record: usize,
    pub origin: String,
}

impl FplSource {
    pub(super) fn validate(&self) -> Result<(), String> {
        if !matches!(self.origin.as_str(), "installation" | "catalog" | "session")
            || self.record >= 1_000_000
            || self
                .library
                .contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
            || !self.library.rsplit_once('.').is_some_and(|(stem, ext)| {
                name(stem) && !stem.ends_with('.') && ext.eq_ignore_ascii_case("fpl")
            })
        {
            return Err("Invalid FPL library filename, record index or source.".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Face {
    pub shape: String,
    pub size: Point,
    pub offset: Point,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Stack {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inner: Option<Face>,
    pub back: Face,
}

pub(super) fn annulus(shape: &str, [w, h]: Point, [x, y]: Point, bore: f64) -> bool {
    match shape {
        "circle" => w.total_cmp(&h).is_eq() && x.hypot(y).mul_add(2.0, bore) < w,
        "rect" => x.abs().mul_add(2.0, bore) < w && y.abs().mul_add(2.0, bore) < h,
        _ => false,
    }
}

impl Face {
    fn new(face: &CopperFace) -> Self {
        Self {
            shape: face.shape.clone(),
            size: face.size_mm,
            offset: face.offset_mm,
        }
    }
}

// The front values are duplicated by the reader from a single record.
// Comparing them is an identity check, with no geometric tolerance.
fn same_pair(left: Point, right: Point) -> bool {
    left.into_iter()
        .zip(right)
        .all(|(x, y)| x.total_cmp(&y).is_eq())
}

impl Stack {
    pub(super) fn distinct_inner(&self, pad: &Land) -> bool {
        self.inner.as_ref().is_some_and(|inner| {
            inner.shape != pad.shape
                || !same_pair(inner.size, pad.size)
                || inner.offset.iter().any(|&v| v != 0.0)
        })
    }

    pub(super) fn validate(&self, pad: &Land) -> Result<(), String> {
        let Some([dx, dy]) = pad.drill else {
            return Err("Layer-specific FPL copper requires a drill.".into());
        };
        if pad.kind != "thru_hole"
            || pad.number.is_empty()
            || !dx.total_cmp(&dy).is_eq()
            || !annulus(&pad.shape, pad.size, [0.; 2], dx)
            || self.inner.iter().chain([&self.back]).any(|face| {
                !dimensions(face.size)
                    || !location(face.offset)
                    || !annulus(&face.shape, face.size, face.offset, dx)
            })
        {
            return Err(
                "FPL copper must leave a ring around the common round drill on every layer.".into(),
            );
        }
        Ok(())
    }
}

// A shape override on a generic footprint can represent an arbitrary
// primitive or chamfer. Accept only the explicit FPL face vocabulary. In
// particular, the KiCad reader uses Inner.Cu for its own stack projection.
pub(super) fn stack(pad: &Pad) -> Result<Option<Stack>, String> {
    if pad.copper_faces.is_empty() {
        return Ok(None);
    }
    let invalid = || {
        format!(
            "Pad {} has ambiguous or unsupported layer geometry.",
            pad.number
        )
    };
    if pad.kind != "thru_hole" || !pad.has_shape_overrides {
        return Err(invalid());
    }
    let mut front = None;
    let mut inner = None;
    let mut back = None;
    for face in &pad.copper_faces {
        let target = match face.layer.as_str() {
            "F.Cu" => &mut front,
            "In1.Cu" => &mut inner,
            "B.Cu" => &mut back,
            _ => return Err(invalid()),
        };
        if face.corner_radius_mm.is_some() || target.replace(face).is_some() {
            return Err(invalid());
        }
    }
    let top = front.ok_or_else(invalid)?;
    if top.shape != pad.shape
        || !same_pair(top.size_mm, pad.size_mm)
        || !same_pair(top.offset_mm, pad.offset_mm)
    {
        return Err(invalid());
    }
    Ok(Some(Stack {
        inner: inner.map(Face::new),
        back: Face::new(back.ok_or_else(invalid)?),
    }))
}

fn normalize(pad: &mut Pad) -> Result<(), String> {
    if !matches!(pad.shape.as_str(), "circle" | "rect")
        || pad.corner_radius_mm.is_some()
        || pad.has_shape_overrides == pad.copper_faces.is_empty()
        || pad.angle != 0.0
        || pad.offset_mm.iter().any(|&v| v != 0.0)
    {
        return Err("Unresolved FPL style, rotation or front copper offset.".into());
    }
    let layers: BTreeSet<_> = pad.layers.iter().map(String::as_str).collect();
    if layers.len() != pad.layers.len() || !layers.contains("F.Cu") {
        return Err("A unique front copper face is required.".into());
    }
    if pad.kind == "smd" && pad.copper_faces.is_empty() {
        return Ok(());
    }
    let Some([dx, dy]) = pad.drill_mm else {
        return Err("Expected front SMD or a plated through pad with a common drill.".into());
    };
    if pad.kind != "thru_hole"
        || !dx.total_cmp(&dy).is_eq()
        || !annulus(&pad.shape, pad.size_mm, [0.; 2], dx)
        || !layers.contains("B.Cu")
        || !layers.iter().all(|&s| {
            matches!(
                s,
                "F.Cu" | "B.Cu" | "In1.Cu" | "F.Mask" | "B.Mask" | "F.Paste" | "B.Paste"
            )
        })
    {
        return Err("Expected verified FPL outer faces and copper around the round bore.".into());
    }
    let inner = layers.contains("In1.Cu");
    if !pad.copper_faces.is_empty() {
        if inner != pad.copper_faces.iter().any(|f| f.layer == "In1.Cu") {
            return Err("FPL inner layer and copper profile disagree.".into());
        }
    } else if layers.contains("F.Paste") || layers.contains("B.Paste") {
        // Paste on a plated hole is specific to the FPL stack contract.
        // Materialize the uniform faces to carry that contract in the board.
        pad.copper_faces = ["F.Cu", "In1.Cu", "B.Cu"]
            .into_iter()
            .filter(|&layer| layers.contains(layer))
            .map(|layer| CopperFace {
                layer: layer.to_owned(),
                shape: pad.shape.clone(),
                size_mm: pad.size_mm,
                offset_mm: pad.offset_mm,
                corner_radius_mm: None,
            })
            .collect();
        pad.has_shape_overrides = true;
    }
    pad.layers.retain(|layer| !layer.ends_with(".Cu"));
    pad.layers.insert(0, "*.Cu".to_owned());
    Ok(())
}

/// Convert the physical model from the FPL reader to a front-side board
/// footprint, keeping the terminal numbers and each plated hole intact.
///
/// # Errors
/// Returns an error for unsupported styles or layers, mismatched drills,
/// ambiguous pad identities and invalid physical dimensions.
pub fn fpl_footprint(mut footprint: Footprint) -> Result<Footprint, String> {
    if !footprint.layer.is_empty()
        || !name(&footprint.name)
        || !(1..=MAX_SHAPES).contains(&footprint.pads.len())
    {
        return Err("Expected a named FPL library footprint with electrical pads.".into());
    }
    let mut numbers = BTreeSet::new();
    for pad in &mut footprint.pads {
        if !name(&pad.number) || !numbers.insert(pad.number.to_lowercase()) {
            return Err(format!(
                "Missing or repeated FPL pad number {:?}.",
                pad.number
            ));
        }
        normalize(pad)
            .and_then(|()| super::handoff::land(pad.clone(), None)?.validate())
            .map_err(|why| format!("FPL pad {}: {why}", pad.number))?;
    }
    "F.Cu".clone_into(&mut footprint.layer);
    Ok(footprint)
}
