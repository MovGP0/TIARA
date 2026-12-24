//! Local pad and 3D model records, before unit conversion.
use std::io::Result;
use tiara_kicad_sexpr::{Node, invalid};

pub struct FootprintRecord<'a> {
    pub raw: &'a Node,
    pub name: &'a str,
    pub version: Option<&'a str>,
    pub generator: Option<&'a str>,
    pub layer: &'a str,
    pub pads: Vec<PadRecord<'a>>,
    pub models: Vec<ModelRecord<'a>>,
}
pub struct PadRecord<'a> {
    pub raw: &'a Node,
    pub number: &'a str,
    pub kind: &'a str,
    pub shape: &'a str,
    pub at: &'a Node,
    pub size: &'a Node,
    pub layers: &'a Node,
    pub drill: Option<&'a Node>,
    pub offset: Option<&'a Node>,
    pub roundrect_rratio: Option<&'a Node>,
}
pub struct ModelRecord<'a> {
    pub raw: &'a Node,
    pub path: &'a str,
    pub offset: Option<&'a Node>,
    pub at: Option<&'a Node>,
    pub scale: Option<&'a Node>,
    pub rotate: Option<&'a Node>,
}
impl<'a> FootprintRecord<'a> {
    /// # Errors
    /// Requires a footprint with a layer and the mandatory pad geometry tokens.
    pub fn read(raw: &'a Node) -> Result<Self> {
        if raw.at(0) != Some("footprint") {
            return Err(invalid("Expected a footprint"));
        }
        let pads = raw
            .children("pad")
            .map(|p| {
                Ok(PadRecord {
                    raw: p,
                    number: p.require(1)?,
                    kind: p.require(2)?,
                    shape: p.require(3)?,
                    at: p.need("at")?,
                    size: p.need("size")?,
                    layers: p.need("layers")?,
                    drill: p.child("drill"),
                    offset: p.child("drill").and_then(|d| d.child("offset")),
                    roundrect_rratio: p.child("roundrect_rratio"),
                })
            })
            .collect::<Result<_>>()?;
        let models = raw
            .children("model")
            .map(|m| {
                Ok(ModelRecord {
                    raw: m,
                    path: m.require(1)?,
                    offset: m.child("offset"),
                    at: m.child("at"),
                    scale: m.child("scale"),
                    rotate: m.child("rotate"),
                })
            })
            .collect::<Result<_>>()?;
        Ok(Self {
            raw,
            name: raw.require(1)?,
            version: raw.value("version"),
            generator: raw.value("generator"),
            layer: raw.need("layer")?.require(1)?,
            pads,
            models,
        })
    }
}
