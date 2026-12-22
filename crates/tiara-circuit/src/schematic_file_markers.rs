//! Native input and output marker records.

use super::{
    Error, NATIVE_UNITS_PER_GRID_SQUARE, NativeRecord, native_point, native_point_on_grid,
    read_i16, read_u32, write_native_point,
};
use crate::schematic_document::{AnalysisMarker, Note, NoteKind, Point};

const INPUT_TAG: u16 = 0x0101;
const OUTPUT_TAG: u16 = 0x0102;
const INPUT_UNICODE: u16 = 0x12;
const OUTPUT_UNICODE: u16 = 0x11;

pub(super) struct DecodedMarker {
    pub at: Point,
    pub text: String,
    pub marker: AnalysisMarker,
    pub on_grid: bool,
    pub has_caption: bool,
}

pub(super) const fn kind(tag: u16) -> Option<NoteKind> {
    // FUN_017BCDE0 selects the record tag from the signed marker subtype.
    match tag {
        INPUT_TAG => Some(NoteKind::Input),
        OUTPUT_TAG => Some(NoteKind::Output),
        _ => None,
    }
}

pub(super) fn decode(record: &NativeRecord, kind: NoteKind) -> Result<DecodedMarker, Error> {
    let data = &record.data;
    let invalid = || Error::Corrupt(format!("Malformed TSC {kind:?} marker."));
    // FUN_01CF0620 reads the first point. FUN_017BCFE0 reads the trailing
    // subtype and second point after the optional caption block.
    let tail = data
        .len()
        .checked_sub(6)
        .filter(|tail| *tail >= 4)
        .ok_or_else(invalid)?;
    let at = native_point(data, 0).ok_or_else(invalid)?;
    let subtype = read_i16(data, tail).ok_or_else(invalid)?;
    let reference = native_point(data, tail + 2).ok_or_else(invalid)?;
    if (subtype < 0) != (kind == NoteKind::Input) {
        return Err(invalid());
    }
    let text = if tail == 4 {
        String::new()
    } else {
        // The caption block contains a position, a flag, and a versioned string.
        let caption = data.get(9..tail).ok_or_else(invalid)?;
        if unicode(record.version, kind) {
            let units = read_u32(caption, 0)
                .and_then(|value| usize::try_from(value).ok())
                .ok_or_else(invalid)?;
            let bytes = caption
                .get(4..)
                .filter(|bytes| units.checked_mul(2) == Some(bytes.len()))
                .ok_or_else(invalid)?;
            let text: Vec<_> = bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
                .collect();
            String::from_utf16_lossy(&text)
        } else {
            let mut offset = 0;
            let text = super::read_obss_string(caption, &mut offset).map_err(|_| invalid())?;
            if offset != caption.len() {
                return Err(invalid());
            }
            text
        }
    };
    Ok(DecodedMarker {
        at,
        text,
        marker: AnalysisMarker { reference, subtype },
        on_grid: native_point_on_grid(data, 0) && native_point_on_grid(data, tail + 2),
        has_caption: tail != 4,
    })
}

const fn unicode(version: u16, kind: NoteKind) -> bool {
    // FUN_017BDED0 applies separate revision cutoffs to the two tags.
    match kind {
        NoteKind::Input => version >= INPUT_UNICODE,
        NoteKind::Output => version >= OUTPUT_UNICODE,
        NoteKind::Text => false,
    }
}

pub(super) fn create(note: &Note) -> Result<NativeRecord, Error> {
    let marker = validated(note)?;
    if note.at == marker.reference {
        return Err(Error::NativeWriteUnsupported);
    }
    let (tag, version) = match note.kind {
        NoteKind::Input => (INPUT_TAG, INPUT_UNICODE),
        NoteKind::Output => (OUTPUT_TAG, OUTPUT_UNICODE),
        NoteKind::Text => return Err(Error::NativeWriteUnsupported),
    };
    let mut data = vec![0; 9]; // First point and blank caption placement.
    write_native_point(&mut data, 0, note.at)?;
    append_caption(&mut data, &note.text, true)?;
    data.extend(marker.subtype.to_le_bytes());
    let offset = data.len();
    data.extend([0; 4]);
    write_native_point(&mut data, offset, marker.reference)?;
    Ok(NativeRecord { tag, version, data })
}

pub(super) fn update(
    record: &NativeRecord,
    kind: NoteKind,
    note: &Note,
) -> Result<NativeRecord, Error> {
    let marker = validated(note)?;
    if note.kind != kind {
        return Err(Error::NativeWriteUnsupported);
    }
    let original = decode(record, kind)?;
    let mut changed = record.clone();
    let old_tail = changed.data.len() - 6;
    if original.text != note.text {
        if old_tail == 4 || !note.can_set_marker_label() {
            return Err(Error::NativeWriteUnsupported);
        }
        let mut caption = Vec::new();
        append_caption(&mut caption, &note.text, unicode(record.version, kind))?;
        changed.data.splice(9..old_tail, caption);
    }
    let tail = changed.data.len() - 6;
    shift_point(&mut changed.data, 0, original.at, note.at)?;
    shift_point(
        &mut changed.data,
        tail + 2,
        original.marker.reference,
        marker.reference,
    )?;
    changed.data[tail..tail + 2].copy_from_slice(&marker.subtype.to_le_bytes());
    Ok(changed)
}

fn validated(note: &Note) -> Result<AnalysisMarker, Error> {
    note.marker
        .filter(|marker| {
            note.kind != NoteKind::Text
                && note.purpose.is_plain()
                && note.text_format.is_plain()
                && (marker.subtype < 0) == (note.kind == NoteKind::Input)
        })
        .ok_or(Error::NativeWriteUnsupported)
}

fn append_caption(data: &mut Vec<u8>, text: &str, wide: bool) -> Result<(), Error> {
    if text.contains('\0') {
        return Err(Error::NativeWriteUnsupported);
    }
    if wide {
        let units = u32::try_from(text.encode_utf16().count())
            .map_err(|_| Error::NativeWriteUnsupported)?;
        data.extend(units.to_le_bytes());
        data.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    } else {
        let encoded = text
            .chars()
            .map(|character| u8::try_from(u32::from(character)))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| Error::NativeWriteUnsupported)?;
        data.push(u8::try_from(encoded.len() + 1).map_err(|_| Error::NativeWriteUnsupported)?);
        data.extend(encoded);
        data.push(0);
    }
    Ok(())
}

fn shift_point(data: &mut [u8], offset: usize, before: Point, after: Point) -> Result<(), Error> {
    // Translate the retained native units so a sub-grid offset is not silently discarded.
    for (offset, old, new) in [(offset, before.x, after.x), (offset + 2, before.y, after.y)] {
        let native = read_i16(data, offset).ok_or(Error::NativeWriteUnsupported)?;
        let delta = (i64::from(new) - i64::from(old)) * i64::from(NATIVE_UNITS_PER_GRID_SQUARE);
        let adjusted =
            i16::try_from(i64::from(native) + delta).map_err(|_| Error::NativeWriteUnsupported)?;
        if i32::from(adjusted) / NATIVE_UNITS_PER_GRID_SQUARE != new {
            return Err(Error::NativeWriteUnsupported);
        }
        data[offset..offset + 2].copy_from_slice(&adjusted.to_le_bytes());
    }
    Ok(())
}
