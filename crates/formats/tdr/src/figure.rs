//! Revision 0x10 diagram annotations. Both figures start with geometry,
//! so the first word cannot be used to address an edit.
use std::collections::BTreeMap;
use std::io;

use super::{
    ANALOG_CURVE, Archive, CIRCLE, ChartPen, DIGITAL_CURVE, LINE, ObjectKind, Record, STEM_CURVE,
    invalid,
};

#[derive(Debug, Clone, PartialEq)]
pub enum ChartGeometry {
    Line {
        capacity: u32,
        pixels: Vec<[i32; 2]>,
        flags: u8,
        /// Nonzero when an additional coordinate pair follows for each vertex.
        position_flag: u8,
        positions: Vec<[f64; 2]>,
    },
    Circle {
        /// Opposite corners, in page fractions or linked diagram coordinates.
        corners: [[f64; 2]; 2],
        pixels: [[i32; 2]; 2],
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChartDrawing {
    pub geometry: ChartGeometry,
    pub pen: ChartPen,
    pub curve: Option<u32>,
}

#[derive(Debug, PartialEq)]
pub struct ChartFigure<'a> {
    /// Index in the current archive's object list, valid until the next edit.
    pub object_index: usize,
    /// None selects the native active-page fallback.
    pub page: Option<u32>,
    pub drawing: ChartDrawing,
    pub extension: &'a [u8],
}

// FUN_00F11910 may allocate a secondary pair for each capacity slot
// during editing. Its byte count is a signed 32-bit value.
pub const MAX_LINE_CAPACITY: u32 = 0x7fff_ffff / 16;

struct Fields<'a>(&'a [u8]);

impl Fields<'_> {
    fn take<const N: usize>(&mut self) -> io::Result<[u8; N]> {
        let (field, rest) = self
            .0
            .split_first_chunk()
            .ok_or_else(|| invalid("Truncated TDR figure."))?;
        self.0 = rest;
        Ok(*field)
    }
    fn word(&mut self) -> io::Result<u32> {
        Ok(u32::from_le_bytes(self.take()?))
    }
    fn link(&mut self) -> io::Result<Option<u32>> {
        let value = self.word()?;
        Ok((value != u32::MAX).then_some(value))
    }
    fn pixel(&mut self) -> io::Result<[i32; 2]> {
        Ok([
            i32::from_le_bytes(self.take()?),
            i32::from_le_bytes(self.take()?),
        ])
    }
    fn position(&mut self) -> io::Result<[f64; 2]> {
        let point = [
            f64::from_le_bytes(self.take()?),
            f64::from_le_bytes(self.take()?),
        ];
        if !point.into_iter().all(f64::is_finite) {
            return Err(invalid("Non-finite TDR figure position."));
        }
        Ok(point)
    }
    fn pen(&mut self) -> io::Result<ChartPen> {
        Ok(ChartPen {
            color: self.word()?,
            style: self.word()?,
            width: self.word()?,
        })
    }

    // FUN_00F11CF0 and FUN_00F11CB0. Bound both arrays by the actual
    // payload before reserving space. Capacity is a native allocation hint.
    fn line(&mut self) -> io::Result<(ChartGeometry, ChartPen)> {
        let capacity = self.word()?;
        let count = self.word()?;
        if count > capacity || capacity > MAX_LINE_CAPACITY {
            return Err(invalid("Invalid TDR line capacity or count."));
        }
        let count = usize::try_from(count).map_err(invalid)?;
        let flag = *self
            .0
            .get(count * 8 + 13)
            .ok_or_else(|| invalid("Missing TDR line fields."))?;
        let stride = if flag == 0 { 8 } else { 24 };
        if self.0.len().saturating_sub(22) / stride < count {
            return Err(invalid("Truncated TDR line vertices."));
        }
        let pixels = (0..count)
            .map(|_| self.pixel())
            .collect::<io::Result<_>>()?;
        let [flags] = self.take()?;
        let pen = self.pen()?;
        let [position_flag] = self.take()?;
        let positions = if position_flag == 0 {
            Vec::new()
        } else {
            (0..count)
                .map(|_| self.position())
                .collect::<io::Result<_>>()?
        };
        Ok((
            ChartGeometry::Line {
                capacity,
                pixels,
                flags,
                position_flag,
                positions,
            },
            pen,
        ))
    }
}

fn read(index: usize, record: Record<'_>) -> io::Result<ChartFigure<'_>> {
    let mut fields = Fields(record.payload);
    let (geometry, line_pen) = match (record.tag, record.revision) {
        (LINE, 0x10) => {
            let (line, pen) = fields.line()?;
            (line, Some(pen))
        }
        // FUN_010EE900 copies six 8-byte fields. FUN_010EE120 maps the
        // four doubles to the two integer pairs consumed by FUN_010EDA50.
        (CIRCLE, 0x10) => (
            ChartGeometry::Circle {
                corners: [fields.position()?, fields.position()?],
                pixels: [fields.pixel()?, fields.pixel()?],
            },
            None,
        ),
        _ => return Err(invalid("Unsupported TDR figure record.")),
    };
    let page = fields.link()?;
    let curve = fields.link()?;
    let pen = match line_pen {
        Some(pen) => pen,
        None => fields.pen()?,
    };
    Ok(ChartFigure {
        object_index: index,
        page,
        drawing: ChartDrawing {
            geometry,
            pen,
            curve,
        },
        extension: fields.0,
    })
}

impl<'a> Archive<'a> {
    /// Decode supported figures in file order. Other revisions remain opaque.
    ///
    /// # Errors
    /// Rejects malformed fields, missing pages and invalid curve references.
    pub fn chart_figures(&self) -> io::Result<Vec<ChartFigure<'a>>> {
        let index: BTreeMap<_, _> = self
            .objects
            .iter()
            .filter_map(|obj| Some((obj.kind.id()?, obj)))
            .collect();
        let mut figures = Vec::new();
        for (i, obj) in self.objects.iter().enumerate() {
            if obj.kind != ObjectKind::Figure {
                continue;
            }
            let [record] = obj.records.as_slice() else {
                return Err(invalid("Expected one TDR figure record."));
            };
            let figure = read(i, *record)?;
            if let Some(page) = figure.page
                && !matches!(
                    index.get(&page).map(|p| p.kind),
                    Some(ObjectKind::Page { .. })
                )
            {
                return Err(invalid("TDR figure references a missing page."));
            }
            if let Some(curve) = figure.drawing.curve
                && !index.get(&curve).is_some_and(|obj| {
                    matches!(obj.kind,ObjectKind::PageItem{page,..} if figure.page.is_none_or(|id| id == page))
                        && obj.records.first().is_some_and(|r| matches!(r.tag,ANALOG_CURVE|DIGITAL_CURVE|STEM_CURVE))
                }) {
                return Err(invalid("TDR figure references a missing or unrelated curve."));
            }
            figures.push(figure);
        }
        Ok(figures)
    }
}
