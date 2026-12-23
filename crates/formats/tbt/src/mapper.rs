//! Maps TBT records to the title block layout, checking relationships.
//!
//! The layout extends from the origin to the largest right and bottom bounds
//! of its frames. Every font is referenced by its record index, and every text
//! and field anchor must lie inside the layout.
use std::io;

use tiara_circuit::title_block::{Field, FieldKind, Font, Frame, Label, Layout};
use tiara_format_ports::ImportMapper;

use crate::codec::{Colour, FieldCode, Template, Version};
use crate::invalid;

/// Converts a parsed template to the model.
pub struct LayoutMapper;

impl ImportMapper<Template, Layout> for LayoutMapper {
    type Error = io::Error;

    fn to_model(&self, record: &Template) -> io::Result<Layout> {
        let width = record.rects.iter().map(|r| r.right).max();
        let height = record.rects.iter().map(|r| r.bottom).max();
        let (Some(width), Some(height)) = (width, height) else {
            return Err(invalid("The title block template has no frame rectangle."));
        };
        if record
            .rects
            .iter()
            .any(|r| r.left >= r.right || r.top >= r.bottom)
        {
            return Err(invalid("A title block rectangle has no area."));
        }
        let font_count = record.fonts.len();
        let anchors = record
            .texts
            .iter()
            .map(|t| (t.font, t.x, t.y))
            .chain(record.fields.iter().map(|f| (f.font, f.x, f.y)));
        for (font, x, y) in anchors {
            if font >= font_count {
                return Err(invalid(format!(
                    "Title block font {font} is referenced but not defined."
                )));
            }
            if x > width || y > height {
                return Err(invalid(format!(
                    "Title block anchor ({x}, {y}) lies outside the {width} x {height} frame."
                )));
            }
        }
        if record.fields.iter().any(|f| f.max_characters == 0) {
            return Err(invalid("A title block field has no room for characters."));
        }
        Ok(Layout {
            fonts: record
                .fonts
                .iter()
                .map(|f| Font {
                    family: f.family.clone(),
                    // FUN_010bbee0 overrides the older stored height with eight points.
                    points: if record.version == Version::V10 {
                        8
                    } else {
                        f.point_size
                    },
                    color: f.colour.unwrap_or(Colour::Black).css().to_owned(),
                    bold: f.bold,
                    italic: f.italic,
                    underline: f.underline,
                })
                .collect(),
            frames: record
                .rects
                .iter()
                .map(|r| Frame {
                    weight: r.pen_weight,
                    left: r.left,
                    top: r.top,
                    right: r.right,
                    bottom: r.bottom,
                })
                .collect(),
            labels: record
                .texts
                .iter()
                .map(|t| Label {
                    font: t.font,
                    x: t.x,
                    y: t.y,
                    text: t.caption.clone(),
                })
                .collect(),
            fields: record
                .fields
                .iter()
                .map(|f| Field {
                    font: f.font,
                    x: f.x,
                    y: f.y,
                    limit: f.max_characters,
                    kind: kind(f.code),
                })
                .collect(),
            width,
            height,
        })
    }
}

const fn kind(code: FieldCode) -> FieldKind {
    match code {
        FieldCode::Text => FieldKind::Text,
        FieldCode::Size => FieldKind::Size,
        FieldCode::Revision => FieldKind::Revision,
        FieldCode::Date => FieldKind::Date,
        FieldCode::Page => FieldKind::Page,
        FieldCode::Pages => FieldKind::Pages,
    }
}
