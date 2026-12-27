use super::{Node, Point, Result, Serialize, angle, invalid, numeric, words, xy};

#[derive(Debug, Clone, Serialize)]
pub(super) struct Drawing {
    pub(super) kind: String,
    pub(super) points: Vec<Point>,
    pub(super) arcs: Vec<usize>,
    width: f64,
    fill: bool,
    dash: String,
}

#[derive(Debug, Clone, Serialize)]
pub(super) struct Graphic {
    layer: String,
    pub(super) drawing: Drawing,
}

#[derive(Debug, Clone, Serialize)]
pub(super) struct Text {
    pub(super) value: String,
    layer: String,
    at: Point,
    pub(super) angle: f64,
    size: Point,
    bold: bool,
    italic: bool,
    hidden: bool,
    pub(super) justify: Vec<String>,
    pub(super) frame: Option<Vec<Point>>,
}

#[derive(Debug, Clone, Serialize)]
pub(super) struct Zone {
    name: String,
    pub(super) layers: Vec<String>,
    pub(super) keepout: bool,
    pub(super) polygons: Vec<Vec<Point>>,
    pub(super) arcs: Vec<Vec<usize>>,
}

// An arc index denotes a start/mid/end triple in the shared vertex array.
fn points(node: &Node) -> Result<(Vec<Point>, Vec<usize>)> {
    let mut result = Vec::new();
    let mut arcs = Vec::new();
    for p in node.need("pts")?.items().iter().skip(1) {
        match p.at(0) {
            Some("xy") => result.push(xy(p)?),
            Some("arc") => {
                arcs.push(result.len());
                for key in ["start", "mid", "end"] {
                    result.push(xy(p.need(key)?)?);
                }
            }
            _ => return Err(invalid("Unsupported polygon point in footprint preview")),
        }
    }
    Ok((result, arcs))
}

pub(super) fn shape(node: &Node) -> Result<Drawing> {
    let token = node.require(0)?;
    let kind = token
        .strip_prefix("fp_")
        .or_else(|| token.strip_prefix("gr_"))
        .unwrap_or(token);
    let at = |name| xy(node.need(name)?);
    let mut arcs = Vec::new();
    let points = match kind {
        "line" | "rect" => vec![at("start")?, at("end")?],
        "circle" => vec![at("center")?, at("end")?],
        "arc" if node.child("mid").is_some() => vec![at("start")?, at("mid")?, at("end")?],
        "arc" => {
            // Earlier .kicad_mod files stored a centre, start and signed sweep.
            let [x, y] = at("start")?;
            let start = at("end")?;
            let turn = |angle: f64| {
                let (s, c) = angle.sin_cos();
                let (dx, dy) = (start[0] - x, start[1] - y);
                [
                    dx.mul_add(c, (-dy).mul_add(s, x)),
                    dx.mul_add(s, dy.mul_add(c, y)),
                ]
            };
            let sweep = node.need("angle")?.number(1)?.to_radians();
            vec![start, turn(sweep / 2.0), turn(sweep)]
        }
        "poly" | "curve" => {
            let (path, indices) = points(node)?;
            arcs = indices;
            if path.len() < 3 || (kind == "curve" && (path.len() != 4 || !arcs.is_empty())) {
                return Err(invalid(format!("Invalid {token} point count")));
            }
            path
        }
        _ => return Err(invalid(format!("Unsupported footprint primitive {token}"))),
    };
    let stroke = node.child("stroke").unwrap_or(node);
    let fill = match node.value("fill") {
        Some("yes" | "solid") => true,
        Some(_) => false,
        None => kind == "poly",
    };
    Ok(Drawing {
        kind: kind.into(),
        points,
        arcs,
        width: numeric(stroke, "width")?.unwrap_or_default(),
        fill,
        dash: stroke.value("type").unwrap_or("solid").into(),
    })
}

pub(super) fn graphic(node: &Node) -> Result<Graphic> {
    Ok(Graphic {
        layer: node.need("layer")?.require(1)?.into(),
        drawing: shape(node)?,
    })
}

pub(super) fn text(node: &Node) -> Result<Text> {
    let (at, rotation, value, frame) = if node.at(0) == Some("fp_text_box") {
        let corners = if node.child("pts").is_some() {
            points(node)?.0
        } else {
            let [x, y] = xy(node.need("start")?)?;
            let [u, v] = xy(node.need("end")?)?;
            vec![[x, y], [u, y], [u, v], [x, v]]
        };
        let [[x, y], _, [u, v], _, ..] = corners.as_slice() else {
            return Err(invalid("Incomplete footprint text box"));
        };
        let center = [x.midpoint(*u), y.midpoint(*v)];
        (
            center,
            numeric(node, "angle")?.unwrap_or_default(),
            node.require(1)?,
            Some(corners),
        )
    } else {
        let position = node.need("at")?;
        (xy(position)?, angle(position)?, node.require(2)?, None)
    };
    let effects = node.child("effects");
    let font = effects.and_then(|effects| effects.child("font"));
    let justify = effects
        .and_then(|effects| effects.child("justify"))
        .map(words)
        .transpose()?
        .unwrap_or_default();
    let hidden = node
        .items()
        .iter()
        .skip(3)
        .any(|n| n.text() == Some("hide"))
        || node.child("hide").is_some_and(|h| h.at(1) != Some("no"))
        || effects.is_some_and(|e| e.value("hide") == Some("yes"));
    Ok(Text {
        value: value.into(),
        frame,
        layer: node.value("layer").unwrap_or("F.SilkS").into(),
        at,
        angle: rotation,
        size: font
            .and_then(|n| n.child("size"))
            .map(xy)
            .transpose()?
            .unwrap_or([1.0; 2]),
        bold: font
            .map(|f| f.flag("bold", false))
            .transpose()?
            .unwrap_or_default(),
        italic: font
            .map(|f| f.flag("italic", false))
            .transpose()?
            .unwrap_or_default(),
        hidden,
        justify,
    })
}

pub(super) fn zone(node: &Node) -> Result<Zone> {
    let layers = if let Some(layers) = node.child("layers") {
        words(layers)?
    } else {
        vec![node.need("layer")?.require(1)?.into()]
    };
    let mut polygons = Vec::new();
    let mut arcs = Vec::new();
    for polygon in node.children("polygon") {
        let (vertices, indices) = points(polygon)?;
        polygons.push(vertices);
        arcs.push(indices);
    }
    Ok(Zone {
        name: node.value("name").unwrap_or_default().into(),
        layers,
        keepout: node.child("keepout").is_some(),
        polygons,
        arcs,
    })
}
