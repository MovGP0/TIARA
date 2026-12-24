//! Native system text (`FUN_01a61fe0`). A page owns free text. For existing
//! linked text both position values are in the original curve's data units.
use super::{
    Archive, ChartFont, ChartText, Object, ObjectKind, Record, TEXT, decode, encode,
    encoding::{short_text, write_utf16},
    invalid,
    presentation::read_font,
    presentation_edit::write_font,
};
use std::collections::{BTreeMap, BTreeSet};
use std::io;

/// A label follows the owning curve's axes even without a visible pointer.
#[derive(Clone, Copy)]
pub struct TextAnchor {
    pub curve: u32,
    pub point_to: Option<[f64; 2]>,
}

// FUN_01a5daf0 draws a leader only when both values are below 1e30.
fn attachment(anchor: Option<TextAnchor>) -> io::Result<[u8; 18]> {
    let mut field = [0; 18];
    let (id, point) = if let Some(link) = anchor {
        let id = u16::try_from(link.curve).map_err(invalid)?;
        if id == u16::MAX
            || link
                .point_to
                .is_some_and(|p| p.iter().any(|v| !v.is_finite() || *v >= 1e30))
        {
            return Err(invalid("Invalid TDR text anchor or pointer endpoint."));
        }
        (id, link.point_to.unwrap_or([1e30; 2]))
    } else {
        (u16::MAX, [0.; 2])
    };
    field[..2].copy_from_slice(&id.to_le_bytes());
    field[2..10].copy_from_slice(&point[0].to_le_bytes());
    field[10..].copy_from_slice(&point[1].to_le_bytes());
    Ok(field)
}

pub struct NewChartText<'a> {
    pub anchor: Option<TextAnchor>,
    pub body: &'a str,
    pub position: [f64; 2],
    pub font: ChartFont<'a>,
    pub background: Option<u32>,
    pub border: u32,
}

#[derive(Default)]
pub struct TextPatch<'a> {
    pub anchor: Option<TextAnchor>,
    pub body: Option<&'a str>,
    pub position: Option<[f64; 2]>,
    pub font: Option<ChartFont<'a>>,
    /// Mode and COLORREF. Transparent text retains its dormant color.
    pub background: Option<(u32, u32)>,
    pub border: Option<u32>,
}
pub enum TextEdit<'a> {
    Insert(NewChartText<'a>),
    Update { id: u32, patch: TextPatch<'a> },
    Delete { id: u32 },
}

fn lines(out: &mut Vec<u8>, body: &str, old: Option<&ChartText<'_>>) -> io::Result<()> {
    let rows = body.split('\n');
    out.extend(
        u32::try_from(rows.clone().count())
            .map_err(invalid)?
            .to_le_bytes(),
    );
    for (index, row) in rows.enumerate() {
        write_utf16(out, row)?;
        let data = old
            .and_then(|label| label.lines.get(index))
            .map_or(0, |line| line.data);
        out.extend(data.to_le_bytes());
    }
    Ok(())
}

fn new_record(id: u32, page: u32, label: &NewChartText<'_>) -> io::Result<Vec<u8>> {
    let owner = u16::try_from(page).map_err(invalid)?;
    if owner == u16::MAX {
        return Err(invalid("TDR text needs a page."));
    }
    let mut out = u16::try_from(id).map_err(invalid)?.to_le_bytes().to_vec();
    out.push(0);
    // The pixel fields use a reference canvas. Native rendering scales
    // free text from the fractions, independently of monitor DPI.
    let size = i16::try_from(label.font.size_points).map_err(invalid)?;
    let canvas = [880., 400.];
    // A linked object's position is in data units. There is no stable
    // pixel equivalent until the reader resolves the curve's axes.
    let pixels = if label.anchor.is_some() {
        [0.; 2]
    } else {
        label.position
    };
    for (value, extent) in pixels.into_iter().zip(canvas) {
        if !(0.0..=1.0).contains(&value) {
            return Err(invalid("TDR text must be on the page."));
        }
        #[allow(clippy::cast_possible_truncation)]
        let pixel = (value * extent).round() as i16;
        out.extend(pixel.to_le_bytes());
    }
    out.extend(label.position.into_iter().flat_map(f64::to_le_bytes));
    for extent in canvas {
        out.extend((f64::from(size) / extent).to_le_bytes());
    }
    out.extend(size.to_le_bytes());
    out.extend(owner.to_le_bytes());
    write_font(&mut out, label.font)?;
    lines(&mut out, label.body, None)?;
    out.push(0);
    out.extend(short_text(b"Symbol")?);
    out.extend(u32::from(label.background.is_some()).to_le_bytes());
    out.extend(label.background.unwrap_or(0x00ff_ffff).to_le_bytes());
    out.extend(label.border.to_le_bytes());
    out.extend(1u32.to_le_bytes());
    out.extend(
        [0.5, 0.5, 0.75, 0.75, 0.3, 0.5]
            .into_iter()
            .flat_map(f64::to_le_bytes),
    );
    out.extend(2i16.to_le_bytes());
    out.extend([0xff; 8]); // reserved words
    out.extend(attachment(label.anchor)?);
    Ok(out)
}

fn updated(
    record: Record<'_>,
    label: &ChartText<'_>,
    patch: &TextPatch<'_>,
) -> io::Result<Vec<u8>> {
    // All lengths and offsets were checked by chart_text. Copy raw spans
    // around edits so unknown flags, symbol font and extensions survive.
    let original = record.payload;
    let mut out = original[..43].to_vec();
    if let Some([x, y]) = patch.position {
        out[7..15].copy_from_slice(&x.to_le_bytes());
        out[15..23].copy_from_slice(&y.to_le_bytes());
    }
    let mut at = 43;
    read_font(record, &mut at)?;
    if let Some(font) = patch.font {
        if font.size_points != label.font.size_points {
            let size = i16::try_from(font.size_points).map_err(invalid)?;
            let scale = f64::from(size) / f64::from(label.absolute_size);
            for (offset, relative) in [23, 31].into_iter().zip(label.relative_size) {
                out[offset..offset + 8].copy_from_slice(&(relative * scale).to_le_bytes());
            }
            out[39..41].copy_from_slice(&size.to_le_bytes());
        }
        write_font(&mut out, font)?;
    } else {
        out.extend(&original[43..at]);
    }
    if let Some(body) = patch.body {
        lines(&mut out, body, Some(label))?;
        at += 4;
        for line in &label.lines {
            at += 8 + 2 * line.text.encode_utf16().count();
        }
    }
    let tail = original.len() - label.extension.len() - 92;
    out.extend(&original[at..tail]);
    let offset = out.len();
    out.extend(&original[tail..]);
    if let Some((mode, color)) = patch.background {
        out[offset..offset + 4].copy_from_slice(&mode.to_le_bytes());
        out[offset + 4..offset + 8].copy_from_slice(&color.to_le_bytes());
    }
    if let Some(anchor) = patch.anchor {
        if label.curve != Some(anchor.curve) && patch.position.is_none() {
            return Err(invalid(
                "Changing a TDR text owner requires coordinates on the new axes.",
            ));
        }
        out[offset + 74..offset + 92].copy_from_slice(&attachment(Some(anchor))?);
    }
    if let Some(border) = patch.border {
        out[offset + 8..offset + 12].copy_from_slice(&border.to_le_bytes());
    }
    Ok(out)
}

/// Apply a page's edits together and return new object IDs in insertion order.
///
/// # Errors
/// Rejects duplicate edits, wrong owners, unsupported field values and invalid links.
pub fn encode_text(
    archive: &Archive<'_>,
    page: u32,
    edits: &[TextEdit<'_>],
) -> io::Result<(Vec<u8>, Vec<u32>)> {
    if !archive
        .objects
        .iter()
        .any(|o| o.kind == ObjectKind::Page { id: page })
    {
        return Err(invalid("Missing TDR text page."));
    }
    let mut labels: BTreeMap<_, _> = archive
        .chart_text()?
        .into_iter()
        .filter(|label| label.page == Some(page))
        .map(|label| (label.id, label))
        .collect();
    let used: BTreeSet<_> = archive
        .objects
        .iter()
        .filter(|obj| obj.kind != ObjectKind::Figure)
        .filter_map(|obj| {
            obj.kind.id().or_else(|| {
                let word = obj.records.first()?.payload.first_chunk::<2>()?;
                Some(u32::from(u16::from_le_bytes(*word)))
            })
        })
        .collect();
    let mut available = (1..=0x7fff).filter(|n| !used.contains(n));
    let mut replacements = BTreeMap::new();
    let mut added = Vec::new();
    for edit in edits {
        match edit {
            TextEdit::Insert(label) => {
                let id = available
                    .next()
                    .ok_or_else(|| invalid("TDR text IDs exhausted."))?;
                added.push((id, new_record(id, page, label)?));
            }
            TextEdit::Update { id, .. } | TextEdit::Delete { id } => {
                let label = labels
                    .remove(id)
                    .ok_or_else(|| invalid("Duplicate or unknown TDR text on this page."))?;
                let payload = if let TextEdit::Update { patch, .. } = edit {
                    let record = archive
                        .objects
                        .iter()
                        .find(|obj| obj.kind == ObjectKind::Text { id: *id })
                        .ok_or_else(|| invalid("Missing TDR text."))?
                        .records[0];
                    Some(updated(record, &label, patch)?)
                } else {
                    None
                };
                replacements.insert(*id, payload);
            }
        }
    }
    let mut objects = Vec::new();
    for obj in &archive.objects {
        let records = if let ObjectKind::Text { id } = obj.kind
            && let Some(change) = replacements.get(&id)
        {
            let Some(payload) = change else {
                continue;
            };
            vec![Record {
                payload,
                ..obj.records[0]
            }]
        } else {
            obj.records.clone()
        };
        objects.push(Object {
            kind: obj.kind,
            records,
        });
    }
    for &(id, ref payload) in &added {
        objects.push(Object {
            kind: ObjectKind::Text { id },
            records: vec![Record {
                tag: TEXT,
                revision: 0x60,
                payload,
            }],
        });
    }
    let bytes = encode(&Archive {
        objects,
        ..*archive
    })?;
    decode(&bytes)?.chart_text()?;
    Ok((bytes, added.into_iter().map(|(id, _)| id).collect()))
}
