//! Rectangular hierarchical blocks. Side order is top, right, bottom, left.
//! Horizontal edges read left to right and vertical edges top to bottom.
use super::{Document, Pin, Point, Rotation, Sheet};
use crate::ddb_device::{Facing, Figure, Place};
use crate::ddb_graphics::{FormattedText, Shape, ShapeMode, Text, TextRange};
use crate::macro_interface::{Interface, PinBinding, Source};
use crate::symbol_library::SymbolDrawing;
use serde::{Deserialize, Serialize};

const BAD_SIZE: &str = "The block dimensions exceed the drawing grid.";
const BAD_LABEL: &str = "Use paired tildes around nonempty text for an inverted pin.";
const BAD_COUNT: &str = "Enter between 1 and 512 pins for the block.";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlockSymbol {
    pub name: String,
    pub counts: [usize; 4],
    pub pins: Vec<String>,
}

/// The electrical name keeps the markers so that Q and ~Q~ remain distinct.
fn label(name: &str) -> Result<FormattedText, &'static str> {
    if name.trim().is_empty() || name.chars().count() > 128 || name.chars().any(char::is_control) {
        return Err("Use pin names between 1 and 128 characters.");
    }
    let mut text = String::new();
    let mut overbars = Vec::new();
    let mut start = None;
    for ch in name.chars() {
        if ch != '~' {
            text.push(ch);
        } else if let Some(first) = start.take() {
            let end = text.chars().count();
            if end == first {
                return Err(BAD_LABEL);
            }
            overbars.push(TextRange { start: first, end });
        } else {
            start = Some(text.chars().count());
        }
    }
    if start.is_some() || text.trim().is_empty() {
        return Err(BAD_LABEL);
    }
    Ok(FormattedText { text, overbars })
}

fn place(x: i32, y: i32) -> Result<Place, &'static str> {
    Ok(Place {
        x: i16::try_from(x * 8).map_err(|_| BAD_SIZE)?,
        y: i16::try_from(y * 8).map_err(|_| BAD_SIZE)?,
    })
}

fn width(text: &str) -> i32 {
    // All callers have already enforced the 128 character limit.
    i32::try_from(text.chars().count()).unwrap_or(128)
}

impl BlockSymbol {
    /// Build the inside sheet and the matching external interface in one operation.
    /// # Errors
    /// Reports invalid names, unmatched overbars, duplicate ports or excess dimensions.
    pub fn body(name: &str, edges: [&str; 4]) -> Result<Document, &'static str> {
        Self::parse(name, edges)?.into_body()
    }

    /// Parse the four editable edge fields in top, right, bottom, left order.
    /// # Errors
    /// Reports an excessive terminal count. Drawing checks names and geometry.
    pub fn parse(name: &str, edges: [&str; 4]) -> Result<Self, &'static str> {
        let name = name.trim();
        let mut counts = [0; 4];
        let mut pins = Vec::new();
        for (i, edge) in edges.iter().enumerate() {
            for pin in edge
                .split([',', '\n', '\r'])
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                if pins.len() >= 512 {
                    return Err(BAD_COUNT);
                }
                counts[i] += 1;
                pins.push(pin.to_owned());
            }
        }
        Ok(Self {
            name: name.into(),
            counts,
            pins,
        })
    }

    fn into_body(self) -> Result<Document, &'static str> {
        let drawing = self.drawing()?;
        let counts = self.counts;
        let mut inner = Sheet::default();
        let mut ports = Vec::with_capacity(drawing.pins.len());
        let mut bindings = Vec::with_capacity(drawing.pins.len());
        for (terminal, pin) in drawing.pins.into_iter().enumerate() {
            let id = inner.load_part("BlockPin", pin.offset, Rotation::None, false, &pin.name, "");
            let part = inner.document.parts.last_mut().ok_or("Missing terminal.")?;
            part.pins
                .push(Pin::new(pin.name.clone(), Point::new(0, 0)).facing(pin.facing));
            part.locked = true;
            ports.push(id);
            bindings.push(PinBinding {
                name: pin.name,
                terminal,
            });
        }
        inner.document.with_macro_interface(Interface {
            name: self.name,
            terminals: self.pins,
            source: Source::Block { ports, counts },
            pins: bindings,
            library: None,
            device: None,
            layout: None,
        })
    }

    fn labels(&self) -> Result<Vec<FormattedText>, &'static str> {
        if self.name.trim().is_empty()
            || self.name.chars().count() > 128
            || self.name.chars().any(char::is_control)
        {
            return Err("Enter a block name of up to 128 characters.");
        }
        if !(1..=512).contains(&self.pins.len())
            || self
                .counts
                .iter()
                .try_fold(0usize, |n, x| n.checked_add(*x))
                != Some(self.pins.len())
        {
            return Err(BAD_COUNT);
        }
        self.pins.iter().map(|name| label(name)).collect()
    }

    /// # Errors
    /// Rejects inconsistent counts, invalid text and drawings beyond the native grid.
    pub fn drawing(&self) -> Result<SymbolDrawing, &'static str> {
        let labels = self.labels()?;
        let mut offset = 0;
        let mut spans = [0; 4];
        for (i, count) in self.counts.iter().enumerate() {
            let widths = labels[offset..offset + count]
                .iter()
                .map(|item| width(&item.text));
            spans[i] = if i % 2 == 0 {
                widths.map(|label_width| label_width + 2).sum()
            } else {
                widths.max().unwrap_or(0)
            };
            offset += count;
        }
        let box_width = (spans[1] + spans[3] + width(&self.name) + 6)
            .max(spans[0] + 2)
            .max(spans[2] + 2)
            .max(12);
        let box_height =
            6 + 3 * i32::try_from(self.counts[1].max(self.counts[3]) + 1).map_err(|_| BAD_SIZE)?;
        let mut figures = vec![
            Figure::Shape(Shape {
                mode: ShapeMode::Rectangle,
                from: place(0, 0)?,
                to: place(box_width, box_height)?,
                stroke: [0, 0, 0],
                fill: None,
                width: 0,
            }),
            Figure::Text(Text::owned_label(
                FormattedText {
                    text: self.name.clone(),
                    overbars: Vec::new(),
                },
                place(
                    (box_width + spans[3] - spans[1] - (width(&self.name) * 2 + 1) / 3) / 2,
                    box_height / 2,
                )?,
                9.0,
            )),
        ];
        let mut pins = Vec::with_capacity(labels.len());
        let mut iter = labels.into_iter().zip(&self.pins);
        for (side, count) in self.counts.iter().copied().enumerate() {
            let mut cursor = (box_width - spans[side]) / 2;
            for (row, (formatted, name)) in iter.by_ref().take(count).enumerate() {
                let label_width = width(&formatted.text);
                let x = cursor + 1 + label_width / 2;
                cursor += label_width + 2;
                let y = box_height / 2 + 3 * i32::try_from(row).map_err(|_| BAD_SIZE)?
                    - 3 * (i32::try_from(count).map_err(|_| BAD_SIZE)? - 1) / 2;
                let (px, py, ex, ey, tx, ty, facing) = match side {
                    0 => (x, -2, x, 0, x - label_width / 2, 1, Facing::Up),
                    1 => (
                        box_width + 2,
                        y,
                        box_width,
                        y,
                        box_width - 1 - label_width,
                        y - 1,
                        Facing::Right,
                    ),
                    2 => (
                        x,
                        box_height + 2,
                        x,
                        box_height,
                        x - label_width / 2,
                        box_height - 2,
                        Facing::Down,
                    ),
                    _ => (-2, y, 0, y, 1, y - 1, Facing::Left),
                };
                let at = place(px, py)?;
                figures.push(Figure::Line {
                    from: at,
                    to: place(ex, ey)?,
                });
                figures.push(Figure::Pin {
                    name: name.clone(),
                    at,
                    facing,
                });
                figures.push(Figure::Text(Text::owned_label(
                    formatted,
                    place(tx, ty)?,
                    9.0,
                )));
                pins.push(Pin::new(name, Point::new(px, py)).facing(facing));
            }
        }
        Ok(SymbolDrawing {
            designator: "U".into(),
            pins,
            figures,
        })
    }
}

/// A terminal on the inside sheet has one contact at its origin.
#[must_use]
pub fn terminal_drawing(pins: &[Pin]) -> SymbolDrawing {
    SymbolDrawing {
        designator: String::new(),
        pins: pins.to_vec(),
        figures: vec![Figure::Shape(Shape {
            mode: ShapeMode::Rectangle,
            from: Place { x: -4, y: -4 },
            to: Place { x: 4, y: 4 },
            stroke: [0, 0, 0],
            fill: None,
            width: 0,
        })],
    }
}

#[cfg(test)]
#[path = "schematic_block_tests.rs"]
mod tests;
