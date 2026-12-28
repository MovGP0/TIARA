//! Local footprint geometry and external model assignments.
#![forbid(unsafe_code)]
use std::io::{Error, Result};
use tiara_format_ports::{Import, ImportMapper};
use tiara_kicad_sexpr::{Node, invalid, parse};
use tiara_parts::{Field, Footprint, Model3d, Pad};

pub struct Footprints;
pub mod author;
pub mod codec;
pub mod edit;
pub mod generate;
pub mod legacy;
mod stack;
use codec::{FootprintRecord, ModelRecord, PadRecord};
pub struct FootprintMapper;

impl Import<Footprint> for Footprints {
    type Error = Error;
    fn import(&self, bytes: &[u8]) -> Result<Footprint> {
        FootprintMapper.to_model(&FootprintRecord::read(&parse(bytes, "footprint")?)?)
    }
}
impl ImportMapper<FootprintRecord<'_>, Footprint> for FootprintMapper {
    type Error = Error;
    fn to_model(&self, record: &FootprintRecord<'_>) -> Result<Footprint> {
        let n = record.raw;
        let name = record.name;
        if name.is_empty() {
            return Err(invalid("Empty footprint name"));
        }
        Ok(Footprint {
            name: name.into(),
            layer: record.layer.into(),
            description: n.value("descr").unwrap_or_default().into(),
            tags: n.value("tags").unwrap_or_default().into(),
            fields: n
                .children("property")
                .map(|p| {
                    Ok(Field {
                        name: p.require(1)?.into(),
                        value: p.require(2)?.into(),
                    })
                })
                .collect::<Result<_>>()?,
            pads: record.pads.iter().map(pad).collect::<Result<_>>()?,
            models: record.models.iter().map(model).collect::<Result<_>>()?,
        })
    }
}

fn dimensions(x: f64, y: f64) -> Result<[f64; 2]> {
    if x <= 0.0 || y <= 0.0 {
        return Err(invalid("Non-positive pad or drill size"));
    }
    Ok([x, y])
}

fn drill(n: &Node) -> Result<[f64; 2]> {
    if n.at(1) == Some("oval") {
        let width = n.number(2)?;
        let height = if n.at(3).is_some() {
            n.number(3)?
        } else {
            width
        };
        dimensions(width, height)
    } else {
        let d = n.number(1)?;
        dimensions(d, d)
    }
}

fn pad(n: &PadRecord<'_>) -> Result<Pad> {
    let (at, size, layers) = (n.at, n.size, n.layers);
    layers.require(1)?;
    let size_mm = dimensions(size.number(1)?, size.number(2)?)?;
    let corner_radius_mm = n
        .roundrect_rratio
        .map(|r| {
            let ratio = r.number(1)?;
            if !(0.0..=0.5).contains(&ratio) {
                return Err(invalid("Invalid pad corner radius ratio"));
            }
            Ok(size_mm[0].min(size_mm[1]) * ratio)
        })
        .transpose()?;
    // The offset is stored in the drill record but shifts the land relative
    // to the drill. Keep it local so both views apply the same pad rotation.
    let offset_mm = if let Some(offset) = n.offset {
        [offset.number(1)?, offset.number(2)?]
    } else {
        [0.0; 2]
    };
    Ok(Pad {
        number: n.number.into(),
        kind: n.kind.into(),
        shape: n.shape.into(),
        position_mm: [at.number(1)?, at.number(2)?],
        angle: if at.items().len() > 3 {
            at.number(3)?
        } else {
            0.0
        },
        size_mm,
        offset_mm,
        corner_radius_mm,
        has_shape_overrides: n.raw.child("chamfer").is_some() || n.raw.child("padstack").is_some(),
        copper_faces: stack::faces(n.raw).map_or_else(Vec::new, Vec::from),
        drill_mm: n.drill.map(drill).transpose()?,
        layers: (1..layers.items().len())
            .map(|i| layers.require(i).map(str::to_owned))
            .collect::<Result<_>>()?,
    })
}

fn xyz(node: Option<&Node>, default: f64) -> Result<[f64; 3]> {
    let Some(value) = node else {
        return Ok([default; 3]);
    };
    let v = value.need("xyz")?;
    Ok([v.number(1)?, v.number(2)?, v.number(3)?])
}

fn model(record: &ModelRecord<'_>) -> Result<Model3d> {
    let path = record.path;
    let n = record.raw;
    let opacity = n.child("opacity").map_or(Ok(1.0), |v| v.number(1))?;
    if path.is_empty() || !(0.0..=1.0).contains(&opacity) {
        return Err(invalid("Invalid model name or opacity"));
    }
    // The historical 'at' transform is in inches. 'offset' is always mm.
    let offset_mm = if record.at.is_some() {
        if record.offset.is_some() {
            return Err(invalid("Conflicting model offsets"));
        }
        xyz(record.at, 0.0)?.map(|x| x * 25.4)
    } else {
        xyz(record.offset, 0.0)?
    };
    if !offset_mm.iter().all(|v| v.is_finite()) {
        return Err(invalid("Model offset overflow"));
    }
    Ok(Model3d {
        path: path.into(),
        offset_mm,
        scale: xyz(record.scale, 1.0)?,
        rotation_deg: xyz(record.rotate, 0.0)?,
        opacity,
        visible: !n.flag("hide", false)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mechanical_drill_duplicate_pads_and_transforms() -> Result<()> {
        let package=Footprints.import(br#"(footprint "Socket" (layer "F.Cu") (property "MPN" "S")
         (pad "" np_thru_hole oval (at 0 0) (size 2 3) (drill oval 1 2) (layers "*.Cu" "*.Mask"))
         (pad "1" thru_hole circle (at 1 2 90) (size 2 2) (drill 1) (layers "*.Cu"))
         (pad "1" smd rect (at 1 2) (size 1 1) (layers "F.Cu"))
         (model "body.step" (offset (xyz 1 2 3)) (scale (xyz 1 1 2)) (rotate (xyz 0 90 0)) (opacity 0.5))
         (model "old.wrl" hide (at (xyz 0.5 0 0))))"#)?;
        assert_eq!(package.pads.len(), 3);
        assert!(matches!(package.pads[0].drill_mm, Some([1.0, 2.0])));
        assert!(matches!(package.models[0].offset_mm, [1.0, 2.0, 3.0]));
        assert!(matches!(package.models[0].rotation_deg, [0.0, 90.0, 0.0]));
        assert!(matches!(package.models[0].scale, [1.0, 1.0, 2.0]));
        assert!((package.models[1].offset_mm[0] - 12.7).abs() < 1e-8);
        assert!(!package.models[1].visible);
        Ok(())
    }
    #[test]
    fn single_oval_dimension_sets_both_axes() -> Result<()> {
        let d = drill(&parse(b"(drill oval 0.762)", "drill")?)?;
        assert!(matches!(d, [0.762, 0.762]));
        Ok(())
    }

    #[test]
    fn rounded_land_and_offset_are_in_pad_local_millimetres() -> Result<()> {
        let footprint = Footprints.import(
            br#"(footprint "Offset" (layer "F.Cu")
          (pad "1" thru_hole roundrect (at 4 5 90) (size 4 2)
            (drill oval 1 0.6 (offset -0.5 0.25)) (layers "*.Cu") (roundrect_rratio 0.25))
          (pad "2" smd roundrect (at 1 2) (size 1 1) (layers "F.Cu")
            (roundrect_rratio 0.1) (chamfer top_left)))"#,
        )?;
        let land = &footprint.pads[0];
        assert!(matches!(land.position_mm, [4.0, 5.0]));
        assert!(matches!(land.corner_radius_mm, Some(0.5)));
        assert!(matches!(land.drill_mm, Some([1.0, 0.6])));
        assert!(matches!(land.offset_mm, [-0.5, 0.25]));
        assert!(!land.has_shape_overrides);
        assert!(footprint.pads[1].has_shape_overrides);
        Ok(())
    }

    #[test]
    fn rejects_invalid_model_and_pad() {
        for value in [
            "(model m (rotate (xyz 1 2)))",
            "(model m (opacity 2))",
            "(pad 1 smd roundrect (at 0 0) (size 1 2) (layers F.Cu) (roundrect_rratio 0.6))",
            "(pad 1 thru_hole rect (at 0 0) (size 1 1) (layers *.Cu) (drill 0.5 (offset 1)))",
            "(pad 1 smd rect (at 0 0) (size -1 1) (layers F.Cu))",
        ] {
            assert!(
                Footprints
                    .import(format!("(footprint A (layer F.Cu) {value})").as_bytes())
                    .is_err()
            );
        }
    }
}

pub mod geometry;
