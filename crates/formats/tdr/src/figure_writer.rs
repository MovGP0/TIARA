//! Editing a batch uses indexes into the original archive. Neither figure
//! serializes an ID, and removing one must not shift later edit targets.
use std::collections::BTreeMap;
use std::io;

use super::encoding::OwnedRecord;
use super::figure::MAX_LINE_CAPACITY;
use super::{
    Archive, CIRCLE, ChartDrawing, ChartGeometry, ChartPen, LINE, Object, ObjectKind, decode,
    encode, invalid,
};

pub enum FigureEdit<'a> {
    Insert(&'a ChartDrawing),
    Replace {
        object_index: usize,
        drawing: &'a ChartDrawing,
    },
    Delete {
        object_index: usize,
    },
}

fn pen(out: &mut Vec<u8>, value: ChartPen) {
    for word in [value.color, value.style, value.width] {
        out.extend(word.to_le_bytes());
    }
}

fn positions(out: &mut Vec<u8>, points: &[[f64; 2]]) -> io::Result<()> {
    for &value in points.iter().flatten() {
        if !value.is_finite() {
            return Err(invalid("Non-finite TDR drawing coordinate."));
        }
        out.extend(value.to_le_bytes());
    }
    Ok(())
}

fn record(page: u32, drawing: &ChartDrawing, extension: &[u8]) -> io::Result<OwnedRecord> {
    if page == u32::MAX || drawing.curve == Some(u32::MAX) {
        return Err(invalid("Reserved TDR drawing reference."));
    }
    let mut payload = Vec::new();
    let tag = match &drawing.geometry {
        // FUN_00F11EF0 stores only the live vertices from each buffer.
        ChartGeometry::Line {
            capacity,
            pixels,
            flags,
            position_flag,
            positions: coords,
        } => {
            let count = u32::try_from(pixels.len()).map_err(invalid)?;
            if count < 2
                || count > *capacity
                || *capacity > MAX_LINE_CAPACITY
                || coords.len() != if *position_flag == 0 { 0 } else { pixels.len() }
            {
                return Err(invalid("Inconsistent TDR line vertices or capacity."));
            }
            payload.extend(capacity.to_le_bytes());
            payload.extend(count.to_le_bytes());
            payload.extend(pixels.iter().flatten().copied().flat_map(i32::to_le_bytes));
            payload.push(*flags);
            pen(&mut payload, drawing.pen);
            payload.push(*position_flag);
            positions(&mut payload, coords)?;
            LINE
        }
        // FUN_010EEA60 puts the circle pen after its two owner fields.
        ChartGeometry::Circle { corners, pixels } => {
            positions(&mut payload, corners)?;
            payload.extend(pixels.iter().flatten().copied().flat_map(i32::to_le_bytes));
            CIRCLE
        }
    };
    payload.extend(page.to_le_bytes());
    payload.extend(drawing.curve.unwrap_or(u32::MAX).to_le_bytes());
    if tag == CIRCLE {
        pen(&mut payload, drawing.pen);
    }
    payload.extend(extension);
    Ok(OwnedRecord {
        tag,
        revision: 0x10,
        payload,
    })
}

/// Apply a page's figure edits and return the new archive. Read its figures
/// again before the next batch, as object indexes can change.
///
/// # Errors
/// Rejects invalid drawings, duplicate targets, changes of shape type and
/// references to pages or curves outside the selected page.
pub fn encode_figures(
    archive: &Archive<'_>,
    page: u32,
    edits: &[FigureEdit<'_>],
) -> io::Result<Vec<u8>> {
    if !archive
        .objects
        .iter()
        .any(|o| o.kind == ObjectKind::Page { id: page })
    {
        return Err(invalid("Missing TDR figure page."));
    }
    let mut figures: BTreeMap<_, _> = archive
        .chart_figures()?
        .into_iter()
        .filter(|f| f.page == Some(page))
        .map(|f| (f.object_index, f))
        .collect();
    let mut changed = BTreeMap::new();
    let mut added = Vec::new();
    for edit in edits {
        match *edit {
            FigureEdit::Insert(drawing) => added.push(record(page, drawing, &[])?),
            FigureEdit::Replace { object_index, .. } | FigureEdit::Delete { object_index } => {
                let previous = figures
                    .remove(&object_index)
                    .ok_or_else(|| invalid("Duplicate or unknown TDR figure on this page."))?;
                let replacement = if let FigureEdit::Replace { drawing, .. } = edit {
                    let updated = record(page, drawing, previous.extension)?;
                    if updated.tag != archive.objects[object_index].records[0].tag {
                        return Err(invalid("A TDR figure cannot change shape type."));
                    }
                    Some(updated)
                } else {
                    None
                };
                changed.insert(object_index, replacement);
            }
        }
    }
    let mut objects = Vec::new();
    for (index, obj) in archive.objects.iter().enumerate() {
        let records = match changed.get(&index) {
            None => obj.records.clone(),
            Some(None) => continue,
            Some(Some(updated)) => vec![updated.record()],
        };
        objects.push(Object {
            kind: obj.kind,
            records,
        });
    }
    objects.extend(added.iter().map(|new| Object {
        kind: ObjectKind::Figure,
        records: vec![new.record()],
    }));
    let bytes = encode(&Archive {
        objects,
        ..*archive
    })?;
    decode(&bytes)?.chart_figures()?;
    Ok(bytes)
}
