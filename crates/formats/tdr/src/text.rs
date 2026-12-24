//! Native system text, tag 0x0408. Keep the record itself intact for
//! re-encoding, including per-line metadata and extensions.
use super::{
    ANALOG_CURVE, Archive, ChartFont, DIGITAL_CURVE, ObjectKind, Record, STEM_CURVE, field_at,
    invalid, presentation::read_font, read_utf16, u32_at,
};
use std::collections::BTreeMap;
use std::io;

#[derive(Debug, PartialEq, Eq)]
pub struct ChartTextLine {
    pub text: String,
    pub data: u32,
}

#[derive(Debug, PartialEq)]
pub struct ChartText<'a> {
    pub id: u32,
    pub page: Option<u32>,
    pub alone: bool,
    pub absolute: [i16; 2],
    /// Page fractions for free text, data coordinates for a curve label.
    pub position: [f64; 2],
    pub relative_size: [f64; 2],
    pub absolute_size: i16,
    pub font: ChartFont<'a>,
    pub lines: Vec<ChartTextLine>,
    pub content_type: u8,
    pub symbol_font: &'a [u8],
    pub background_mode: u32,
    pub background_color: u32,
    pub border: u32,
    pub style: u32,
    pub ratios: [f64; 6],
    pub spacing: i16,
    pub reserved: [u32; 2],
    pub curve: Option<u32>,
    pub point_to: [f64; 2],
    pub extension: &'a [u8],
}

fn link(record: Record<'_>, at: usize) -> io::Result<Option<u32>> {
    let value = u16::from_le_bytes(field_at(record, at)?);
    Ok((value != u16::MAX).then_some(u32::from(value)))
}

// FUN_01a61410 reads the fields written by FUN_01a61fe0. In particular
// FUN_01d325e0 writes a 32-bit value after EACH counted Unicode line.
fn read(id: u32, record: Record<'_>) -> io::Result<ChartText<'_>> {
    let short = |at| field_at(record, at).map(i16::from_le_bytes);
    let number = |at| {
        let v = f64::from_le_bytes(field_at(record, at)?);
        if v.is_finite() {
            Ok(v)
        } else {
            Err(invalid("Non-finite TDR text field."))
        }
    };
    let mut at = 43;
    let font = read_font(record, &mut at)?;
    let count = u32_at(record, at)?;
    at += 4;
    let mut lines = Vec::new();
    for _ in 0..count {
        let text = read_utf16(record, &mut at)?;
        let data = u32_at(record, at)?;
        at += 4;
        lines.push(ChartTextLine { text, data });
    }
    let [content_type] = field_at(record, at)?;
    at += 1;
    let symbol_font = tiara_obss::read_string_bytes(record.payload, &mut at).map_err(invalid)?;
    let mut ratios = [0.; 6];
    for (i, ratio) in ratios.iter_mut().enumerate() {
        *ratio = number(at + 16 + i * 8)?;
    }
    Ok(ChartText {
        id,
        page: link(record, 41)?,
        alone: record.payload[2] != 0,
        absolute: [short(3)?, short(5)?],
        position: [number(7)?, number(15)?],
        relative_size: [number(23)?, number(31)?],
        absolute_size: short(39)?,
        font,
        lines,
        content_type,
        symbol_font,
        background_mode: u32_at(record, at)?,
        background_color: u32_at(record, at + 4)?,
        border: u32_at(record, at + 8)?,
        style: u32_at(record, at + 12)?,
        ratios,
        spacing: short(at + 64)?,
        reserved: [u32_at(record, at + 66)?, u32_at(record, at + 70)?],
        curve: link(record, at + 74)?,
        point_to: [number(at + 76)?, number(at + 84)?],
        extension: &record.payload[at + 92..],
    })
}

impl<'a> Archive<'a> {
    /// Read revision 0x60 text after indexing all objects, allowing forward
    /// references. Other revisions remain opaque.
    ///
    /// # Errors
    /// Reject truncated records, invalid strings and dangling or cross-page links.
    pub fn chart_text(&self) -> io::Result<Vec<ChartText<'a>>> {
        let index: BTreeMap<_, _> = self
            .objects
            .iter()
            .filter_map(|obj| Some((obj.kind.id()?, obj)))
            .collect();
        let mut result = Vec::new();
        for obj in &self.objects {
            let ObjectKind::Text { id } = obj.kind else {
                continue;
            };
            let record = obj
                .records
                .first()
                .ok_or_else(|| invalid("Missing TDR text record."))?;
            let text = read(id, *record)?;
            if let Some(page) = text.page
                && !matches!(
                    index.get(&page).map(|p| p.kind),
                    Some(ObjectKind::Page { .. })
                )
            {
                return Err(invalid(format!(
                    "TDR text {id} references missing page {page}."
                )));
            }
            if let Some(curve) = text.curve {
                let same_page = index.get(&curve).is_some_and(|obj| {
                    matches!(obj.kind,ObjectKind::PageItem {page,..} if Some(page) == text.page)
                        && obj.records.first().is_some_and(|r| {
                            matches!(r.tag, ANALOG_CURVE | DIGITAL_CURVE | STEM_CURVE)
                        })
                });
                if !same_page {
                    return Err(invalid(format!("Invalid curve {curve} for TDR text {id}.")));
                }
            }
            result.push(text);
        }
        Ok(result)
    }
}
