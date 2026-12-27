//! Map local geometry without applying a sheet transform or inventing a grid.
use super::{charge, codec::Unit};
use std::io::Result;
use tiara_kicad_sexpr::{Node, invalid};
use tiara_parts::drawing::{Artwork, Color, Fill, Geometry, Graphic, Label, Point, Stroke};

#[allow(
    clippy::cast_possible_truncation,
    reason = "Range and nanometre precision are checked before conversion"
)]
pub fn nm(mm: f64) -> Result<i32> {
    let value = mm * 1_000_000.0;
    if value.abs() > 1_000_000_000.0 || (value - value.round()).abs() > 0.000_001 {
        return Err(invalid(
            "Symbol coordinate exceeds range or nanometre precision",
        ));
    }
    Ok(value.round() as i32)
}

pub fn point(node: &Node) -> Result<Point> {
    Ok([nm(node.number(1)?)?, nm(node.number(2)?)?])
}

pub fn settings(node: &Node, art: &mut Artwork) -> Result<()> {
    if let Some(names) = node.child("pin_names") {
        art.show_names = !names.flag("hide", false)?;
        if let Some(offset) = names.child("offset") {
            art.name_offset_nm = nm(offset.number(1)?)?;
        }
    }
    if let Some(numbers) = node.child("pin_numbers") {
        art.show_numbers = !numbers.flag("hide", false)?;
    }
    Ok(())
}

pub fn pin_size(node: &Node) -> Result<i32> {
    node.child("effects")
        .and_then(|e| e.child("font"))
        .and_then(|f| f.child("size"))
        .map_or(Ok(1_270_000), |s| nm(s.number(1)?))
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Normalised opacity is checked before rounding to a byte"
)]
fn color(node: &Node) -> Result<Option<Color>> {
    let Some(c) = node.child("color") else {
        return Ok(None);
    };
    let channel = |i| {
        c.require(i)?
            .parse::<u8>()
            .map_err(|_| invalid("Invalid color channel"))
    };
    let alpha = c.number(4)?;
    if !(0.0..=1.0).contains(&alpha) {
        return Err(invalid("Invalid opacity"));
    }
    let rgba = [
        channel(1)?,
        channel(2)?,
        channel(3)?,
        (alpha * 255.0).round() as u8,
    ];
    Ok((rgba != [0; 4]).then_some(rgba))
}

fn fill(node: &Node) -> Result<Fill> {
    let Some(f) = node.child("fill") else {
        return Ok(Fill::None);
    };
    match f.value("type") {
        Some("none") => Ok(Fill::None),
        Some("outline") => Ok(Fill::Outline),
        Some("background") => Ok(Fill::Background),
        Some("color") => Ok(Fill::Color {
            rgba: color(f)?.unwrap_or([0; 4]),
        }),
        _ => Err(invalid("Unsupported symbol fill")),
    }
}
fn stroke(node: &Node, budget: &mut usize) -> Result<Stroke> {
    let Some(s) = node.child("stroke") else {
        return Ok(Stroke {
            width_nm: 0,
            pattern: "solid".into(),
            color: None,
        });
    };
    let pattern = s.value("type").unwrap_or("default");
    charge(budget, pattern.len())?;
    Ok(Stroke {
        width_nm: s.child("width").map_or(Ok(0), |w| nm(w.number(1)?))?,
        pattern: pattern.into(),
        color: color(s)?,
    })
}

fn label(node: &Node, budget: &mut usize) -> Result<Label> {
    let value = node.require(1)?;
    let at = node.need("at")?;
    let effects = node.need("effects")?;
    let font = effects.need("font")?;
    let face = font.value("face");
    charge(budget, value.len() + face.map_or(0, str::len) + 160)?;
    let mut justify = Vec::new();
    if let Some(j) = effects.child("justify") {
        for word in &j.items()[1..] {
            let flag = word
                .text()
                .ok_or_else(|| invalid("Invalid text alignment"))?;
            charge(budget, flag.len() + 24)?;
            justify.push(flag.to_owned());
        }
    }
    let mut margins = [0; 4];
    if let Some(m) = node.child("margins") {
        for (i, v) in margins.iter_mut().enumerate() {
            *v = nm(m.number(i + 1)?)?;
        }
    }
    Ok(Label {
        value: value.into(),
        at: point(at)?,
        angle: at
            .at(3)
            .unwrap_or("0")
            .parse()
            .map_err(|_| invalid("Invalid text angle"))?,
        size_nm: point(font.need("size")?)?,
        thickness_nm: font
            .child("thickness")
            .map(|thickness| {
                let width = nm(thickness.number(1)?)?;
                if width < 0 {
                    return Err(invalid("Negative symbol font thickness"));
                }
                Ok(width)
            })
            .transpose()?,
        face: face.map(str::to_owned),
        bold: font.flag("bold", false)?,
        italic: font.flag("italic", false)?,
        justify,
        color: color(font)?,
        box_size: node.child("size").map(point).transpose()?,
        margins,
    })
}

fn vertices(node: &Node, budget: &mut usize) -> Result<Vec<Point>> {
    let pts = node.need("pts")?;
    charge(budget, pts.items().len() * 8)?;
    let points = pts.children("xy").map(point).collect::<Result<Vec<_>>>()?;
    if points.len() < 2 {
        return Err(invalid("Incomplete symbol path"));
    }
    Ok(points)
}

pub fn graphics(unit: &Unit<'_>, art: &mut Artwork, budget: &mut usize) -> Result<()> {
    for node in unit.raw.items().iter().skip(2) {
        let xy = |name| point(node.need(name)?);
        let geometry = match node.at(0) {
            Some("rectangle") => Geometry::Rectangle {
                start: xy("start")?,
                end: xy("end")?,
            },
            Some("circle") => {
                let radius_nm = nm(node.need("radius")?.number(1)?)?;
                if radius_nm <= 0 {
                    return Err(invalid("Invalid symbol radius"));
                }
                Geometry::Circle {
                    center: xy("center")?,
                    radius_nm,
                }
            }
            Some("arc") => Geometry::Arc {
                start: xy("start")?,
                mid: xy("mid")?,
                end: xy("end")?,
            },
            Some("polyline") => Geometry::Polyline {
                points: vertices(node, budget)?,
            },
            Some("bezier") => Geometry::Bezier {
                points: vertices(node, budget)?
                    .try_into()
                    .map_err(|_| invalid("Expected four cubic control points"))?,
            },
            Some("text" | "text_box") => {
                if node.need("effects")?.flag("hide", false)? {
                    continue;
                }
                Geometry::Text {
                    label: Box::new(label(node, budget)?),
                }
            }
            _ => continue,
        };
        charge(budget, 128)?;
        art.graphics.push(Graphic {
            unit: unit.number,
            style: unit.style,
            stroke: stroke(node, budget)?,
            fill: fill(node)?,
            geometry,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiara_format_ports::Import;

    #[test]
    fn keeps_common_graphics_and_alternate_styles_in_derived_symbols() -> Result<()> {
        let parts=crate::Symbols.import(br#"(kicad_symbol_lib(version 20260101)
            (symbol "Alias"(extends "A"))
            (symbol "A"(pin_names(offset 1.016))(pin_numbers(hide yes))
              (symbol "A_0_0" (rectangle(start -1.27 1)(end 2 -1)(stroke(width 0.1)(type dash))(fill(type background))))
              (symbol "A_1_2" (bezier(pts(xy 0 0)(xy 1 1)(xy 2 2)(xy 3 2)))
                (text "Gate"(at 1 -2 0)(effects(font(size 1.27 1.27)(bold yes))(justify left)))
                (arc(start 1 0)(mid 0 1)(end -1 0)))))"#)?;
        let art = &parts[0].artwork;
        assert_eq!(art, &parts[1].artwork);
        assert!(!art.show_numbers);
        assert_eq!(art.name_offset_nm, 1_016_000);
        assert_eq!(art.graphics.len(), 4);
        let rect = &art.graphics[0];
        assert_eq!(
            (rect.unit, rect.style, rect.stroke.width_nm),
            (0, 0, 100_000)
        );
        assert_eq!(rect.fill, Fill::Background);
        assert!(matches!(
            rect.geometry,
            Geometry::Rectangle {
                start: [-1_270_000, 1_000_000],
                ..
            }
        ));
        assert_eq!(art.graphics[1].style, 2);
        assert!(
            matches!(&art.graphics[2].geometry,Geometry::Text{label} if label.bold && label.value=="Gate")
        );
        Ok(())
    }
    #[test]
    fn refuses_ambiguous_geometry() {
        for g in [
            "(arc(start 1 0)(end 0 0))",
            "(circle(center 0 0)(radius -1))",
            "(bezier(pts(xy 0 0)(xy 1 1)))",
            "(polyline(pts(xy 0 0)(xy 1 0.0000001)))",
        ] {
            let file = format!("(kicad_symbol_lib(version 20241209)(symbol A(symbol A_1_0 {g})))");
            assert!(crate::Symbols.import(file.as_bytes()).is_err());
        }
    }
}
