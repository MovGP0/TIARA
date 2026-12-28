//! The front/inner/back padstack stores front copper on the pad and
//! two explicit layer records. "Inner" covers all internal layers. It does
//! not identify a particular board layer number.
//! See the [KiCad writer](https://docs.kicad.org/doxygen/pcb__io__kicad__sexpr_8cpp_source.html#l02558).
use tiara_kicad_sexpr::Node;
use tiara_parts::CopperFace;

fn pair(node: &Node) -> Option<[f64; 2]> {
    if node.items().len() != 3 {
        return None;
    }
    Some([node.number(1).ok()?, node.number(2).ok()?])
}

fn face(layer: &str, node: &Node, shape: &str, offset: &Node) -> Option<CopperFace> {
    let size_mm = pair(node.child("size")?)?;
    if size_mm.iter().any(|&v| v <= 0.)
        || node.children("size").count() != 1
        || node.children("roundrect_rratio").count() > 1
        || offset.children("offset").count() > 1
    {
        return None;
    }
    let offset_mm = match offset.child("offset") {
        Some(local) => pair(local)?,
        None => [0.; 2],
    };
    let corner_radius_mm = match (shape, node.child("roundrect_rratio")) {
        ("roundrect", Some(r)) if r.items().len() == 2 => {
            let ratio = r.number(1).ok()?;
            if !(0.0..=0.5).contains(&ratio) {
                return None;
            }
            Some(size_mm[0].min(size_mm[1]) * ratio)
        }
        ("circle", None) if (size_mm[0] - size_mm[1]).abs() < 1e-9 => None,
        ("rect" | "oval", None) => None,
        _ => return None,
    };
    Some(CopperFace {
        layer: layer.to_owned(),
        shape: shape.to_owned(),
        size_mm,
        offset_mm,
        corner_radius_mm,
    })
}

fn override_face(stack: &Node, name: &str, layer: &str) -> Option<CopperFace> {
    let node = stack.children("layer").find(|n| n.at(1) == Some(name))?;
    if node.items().iter().skip(2).any(|n| {
        !matches!(
            n.at(0),
            Some(
                "shape"
                    | "size"
                    | "offset"
                    | "roundrect_rratio"
                    | "thermal_bridge_angle"
                    | "thermal_gap"
                    | "thermal_bridge_width"
                    | "zone_connect"
                    | "clearance"
            )
        )
    }) || node.children("shape").count() != 1
        || node.child("shape")?.items().len() != 2
    {
        return None;
    }
    face(layer, node, node.value("shape")?, node)
}

// Project a complete, unambiguous stack or none of it. Unsupported records
// still import with the original raw data and the dashed-envelope warning.
pub fn faces(pad: &Node) -> Option<[CopperFace; 3]> {
    let stack = pad.child("padstack")?;
    if pad.at(2) != Some("thru_hole")
        || pad.children("padstack").count() != 1
        || pad.children("drill").count() != 1
        || pad.children("layers").count() != 1
        || pad.flag("remove_unused_layers", false).ok()?
        || [
            "chamfer",
            "chamfer_ratio",
            "primitives",
            "rect_delta",
            "offset",
        ]
        .iter()
        .any(|key| pad.child(key).is_some())
        || stack.items().len() != 4
        || stack.value("mode") != Some("front_inner_back")
        || stack.child("mode")?.items().len() != 2
    {
        return None;
    }
    let copper = pad
        .child("layers")?
        .items()
        .iter()
        .skip(1)
        .filter_map(Node::text)
        .filter(|name| name.ends_with(".Cu"));
    if !copper.eq(["*.Cu"]) {
        return None;
    }
    Some([
        face("F.Cu", pad, pad.at(3)?, pad.child("drill")?)?,
        override_face(stack, "Inner", "Inner.Cu")?,
        override_face(stack, "B.Cu", "B.Cu")?,
    ])
}
