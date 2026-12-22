//! TIARA-owned automatic package layout. Pin names and their array order come
//! from the catalogue. Placement on either side is a drawing choice; it does
//! not assign electrical input, output, power, or simulation roles.

use crate::ddb_device::{Facing, Figure, Place};
use crate::ddb_graphics::{Shape, ShapeMode, Text};
use crate::schematic_document::{Pin, Point};
use crate::symbol_library::SymbolDrawing;

pub fn drawing(names: &[String]) -> Option<SymbolDrawing> {
    if names.is_empty()
        || names.len() > 512
        || names.iter().any(|name| {
            name.is_empty() || name.chars().count() > 128 || name.chars().any(char::is_control)
        })
    {
        return None;
    }
    let rows = names.len().div_ceil(2);
    let longest = names.iter().map(|name| name.chars().count()).max()?;
    let width = i16::try_from((longest + 4).max(12)).ok()?;
    let height = i16::try_from((rows + 1) * 3).ok()?;
    let place = |x: i16, y: i16| Place { x: x * 8, y: y * 8 };
    let mut figures = vec![Figure::Shape(Shape {
        mode: ShapeMode::Rectangle,
        from: place(2, 0),
        to: place(width + 2, height),
        stroke: [0, 0, 0],
        fill: None,
        width: 0,
    })];
    let mut pins = Vec::new();
    for (index, name) in names.iter().enumerate() {
        let left = index < rows;
        let row = if left { index } else { index - rows };
        let y = i16::try_from((row + 1) * 3).ok()?;
        let x = if left { 0 } else { width + 4 };
        let inside = if left { 2 } else { width + 2 };
        let facing = if left { Facing::Left } else { Facing::Right };
        figures.push(Figure::Line {
            from: place(x, y),
            to: place(inside, y),
        });
        figures.push(Figure::Pin {
            name: name.clone(),
            at: place(x, y),
            facing,
        });
        let text_x = if left {
            3
        } else {
            width + 1 - i16::try_from(name.chars().count()).ok()?
        };
        figures.push(Figure::Text(Text::owned(
            name.clone(),
            place(text_x, y - 1),
        )));
        pins.push(Pin::new(name.clone(), Point::new(i32::from(x), i32::from(y))).facing(facing));
    }
    Some(SymbolDrawing {
        designator: "U".into(),
        figures,
        pins,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automatic_packages_keep_catalogue_order_names_and_unique_wire_endpoints() {
        let names = ["V+", "GND", "Clock", "µEnable", "NC", "NC"].map(String::from);
        let drawing = drawing(&names).unwrap();
        assert_eq!(
            drawing
                .pins
                .iter()
                .map(|pin| pin.name.as_str())
                .collect::<Vec<_>>(),
            names.iter().map(String::as_str).collect::<Vec<_>>()
        );
        assert_eq!(drawing.pins[0].offset, Point::new(0, 3));
        assert_eq!(drawing.pins[3].offset.y, 3);
        let points = drawing
            .pins
            .iter()
            .map(|pin| (pin.offset.x, pin.offset.y))
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(points.len(), names.len());
        assert!(drawing.figures.iter().any(|figure| matches!(figure, Figure::Text(text) if text.formatted().unwrap().text == "µEnable")));
    }

    #[test]
    fn unresolved_or_excessive_automatic_pinouts_are_refused() {
        for names in [
            vec![],
            vec![String::new()],
            vec!["bad\nname".into()],
            vec!["X".into(); 513],
        ] {
            assert!(drawing(&names).is_none());
        }
    }
}
