//! Schematic text (`0x0106`) from `FUN_0149d770` and the nested `TText` reader
//! `FUN_01a61410`. The outer anchor drives drawing in `FUN_0149e120`.

use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use super::{
    Error, NATIVE_UNITS_PER_GRID_SQUARE, NativeRecord, Point, encode_obss_string, read_i16,
    read_u16,
};
use crate::equation_text::TextFormat;
use crate::schematic_document::{NativeText, Note, NoteKind};

pub(super) const TAG: u16 = 0x0106;

pub(super) struct Decoded {
    pub at: Point,
    pub text: String,
    pub text_format: TextFormat,
    pub native: NativeText,
    lines: Range<usize>,
    formatting_at: usize,
    pub(super) identity_at: Option<usize>,
    revision: u16,
}

pub(super) fn decode(record: &NativeRecord) -> Result<Option<Decoded>, Error> {
    if record.tag != TAG || !matches!(record.version, 0x101 | 0x102) {
        return Ok(None);
    }
    let revision = read_u16(&record.data, 4).ok_or_else(corrupt)?;
    if !matches!(
        (record.version, revision),
        (0x101, 0x30 | 0x40 | 0x50) | (0x102, 0x60 | 0x70)
    ) {
        return Ok(None);
    }
    decode_body(&record.data, record.version, revision)
        .map(Some)
        .ok_or_else(corrupt)
}

/// Open existing circuits with opaque text intact even when it cannot be projected.
pub(super) fn project(record: &NativeRecord) -> Option<Decoded> {
    decode(record).ok().flatten()
}

fn decode_body(data: &[u8], version: u16, revision: u16) -> Option<Decoded> {
    let units = NATIVE_UNITS_PER_GRID_SQUARE;
    let [x, y] = [i32::from(read_i16(data, 0)?), i32::from(read_i16(data, 2)?)];
    let at = Point::new(x.div_euclid(units), y.div_euclid(units));
    let sub_grid = [
        u8::try_from(x.rem_euclid(units)).ok()?,
        u8::try_from(y.rem_euclid(units)).ok()?,
    ];
    let font_start = if revision == 0x30 { 47 } else { 49 };
    let mut body = TextBody(data.get(font_start..)?);
    let font_family = body.short_string()?;
    let font_color = body.u32()?;
    let font_size = body.u32()?;
    let font_style = body.u32()?;
    let lines_start = data.len() - body.0.len();
    let (text, line_attributes) = body.lines(revision >= 0x50)?;
    let lines_end = data.len() - body.0.len();
    let mode = if revision > 0x50 { body.take(1)?[0] } else { 0 };
    let symbol_font = body.short_string()?;
    let has_background = body.u32()? != 0;
    let background_color = body.u32()?;
    let border = body.u32()? != 0;
    let formatting_at = data.len() - body.0.len();
    // The nested renderer only interprets commands when its format flag is set.
    let formatting = body.u32()? != 0;
    // The remaining appearance and drawing state stay in the native record.
    body.take(6 * 8 + 2 + 2 * 4 + 2 + 2 * 8)?;
    if revision >= 0x70 {
        body.wide_string()?;
    }
    let identity_at = if version == 0x102 {
        let at = data.len() - body.0.len();
        body.short_string()?;
        Some(at)
    } else {
        None
    };
    if !body.0.is_empty() {
        return None;
    }
    Some(Decoded {
        at,
        text_format: native_format(&text, formatting),
        text,
        native: NativeText {
            sub_grid,
            font_family,
            font_color,
            font_size,
            font_style,
            symbol_font,
            mode,
            background: has_background.then_some(background_color),
            border,
            line_attributes,
        },
        lines: lines_start..lines_end,
        formatting_at,
        identity_at,
        revision,
    })
}

pub fn native_format(text: &str, formatting: bool) -> TextFormat {
    let markup = text
        .as_bytes()
        .windows(3)
        .any(|window| window[0] == b'\\' && window[1].is_ascii_alphabetic() && window[2] == b'(');
    if formatting && markup {
        TextFormat::Tina
    } else {
        TextFormat::Plain
    }
}

struct TextBody<'a>(&'a [u8]);

impl<'a> TextBody<'a> {
    fn take(&mut self, len: usize) -> Option<&'a [u8]> {
        let (prefix, remaining) = self.0.split_at_checked(len)?;
        self.0 = remaining;
        Some(prefix)
    }

    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    fn short_string(&mut self) -> Option<String> {
        let len = usize::from(self.take(1)?[0]);
        if len == 0 {
            return Some(String::new());
        }
        let bytes = self.take(len)?.strip_suffix(&[0])?;
        Some(bytes.iter().copied().map(ansi_char).collect())
    }

    fn wide_string(&mut self) -> Option<String> {
        let len = usize::try_from(self.u32()?).ok()?.checked_mul(2)?;
        let bytes = self.take(len)?;
        let units = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]));
        char::decode_utf16(units)
            .collect::<Result<String, _>>()
            .ok()
    }

    fn lines(&mut self, wide: bool) -> Option<(String, Vec<i32>)> {
        let count = usize::try_from(self.u32()?).ok()?;
        if count > self.0.len() / if wide { 8 } else { 5 } {
            return None;
        }
        let mut text = String::new();
        let mut attributes = Vec::with_capacity(count);
        for line in 0..count {
            let run = if wide {
                self.wide_string()?
            } else {
                self.short_string()?
            };
            if line > 0 {
                text.push('\n');
            }
            text.push_str(&run);
            attributes.push(i32::from_le_bytes(self.take(4)?.try_into().ok()?));
        }
        Some((text, attributes))
    }
}

pub(super) fn ansi_char(byte: u8) -> char {
    // The legacy short strings have no stored code page. Use Windows-1252
    // for the display projection and retain their original bytes for output.
    const HIGH_CONTROLS: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž',
        '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}',
        'ž', 'Ÿ',
    ];
    if (0x80..=0x9f).contains(&byte) {
        HIGH_CONTROLS[usize::from(byte - 0x80)]
    } else {
        char::from(byte)
    }
}

pub(super) fn ansi_byte(character: char) -> Option<u8> {
    u8::try_from(u32::from(character))
        .ok()
        .filter(|&byte| ansi_char(byte) == character)
        .or_else(|| (0x80..=0x9f).find(|&byte| ansi_char(byte) == character))
}

fn corrupt() -> Error {
    Error::Corrupt("a native schematic text record has invalid fields or length".into())
}

/// Update the text and outer anchor while retaining the rest of the original object.
pub(super) fn rewrite(template: &NativeRecord, note: &Note) -> Result<NativeRecord, Error> {
    let original = decode(template)?.ok_or(Error::NativeWriteUnsupported)?;
    let native = note
        .native_text
        .as_ref()
        .ok_or(Error::NativeWriteUnsupported)?;
    let mut appearance = original.native.clone();
    appearance
        .line_attributes
        .clone_from(&native.line_attributes);
    if note.kind != NoteKind::Text
        || note.marker.is_some()
        || !note.purpose.is_plain()
        || native != &appearance
    {
        return Err(Error::NativeWriteUnsupported);
    }
    let mut record = template.clone();
    if note.at != original.at {
        record.data[..4].copy_from_slice(&anchor_bytes(note.at, native.sub_grid)?);
    }
    if note.text != original.text
        || note.text_format != original.text_format
        || native.line_attributes != original.native.line_attributes
    {
        if native.mode != 0 || native.line_attributes.len() != note.text.split('\n').count() {
            return Err(Error::NativeWriteUnsupported);
        }
        rewrite_lines(&mut record, original, note, native)?;
    }
    Ok(record)
}

fn anchor_bytes(at: Point, sub_grid: [u8; 2]) -> Result<[u8; 4], Error> {
    let mut result = [0; 4];
    for (index, coordinate) in [at.x, at.y].into_iter().enumerate() {
        let raw = i64::from(coordinate) * i64::from(NATIVE_UNITS_PER_GRID_SQUARE)
            + i64::from(sub_grid[index]);
        let raw = i16::try_from(raw).map_err(|_| Error::NativeWriteUnsupported)?;
        result[index * 2..index * 2 + 2].copy_from_slice(&raw.to_le_bytes());
    }
    Ok(result)
}

fn rewrite_lines(
    record: &mut NativeRecord,
    original: Decoded,
    note: &Note,
    native: &NativeText,
) -> Result<(), Error> {
    let formatting = note.text_format == TextFormat::Tina;
    let flag = &mut record.data[original.formatting_at..original.formatting_at + 4];
    if native_format(&note.text, flag.iter().any(|&byte| byte != 0)) != note.text_format {
        flag.copy_from_slice(&u32::from(formatting).to_le_bytes());
    }
    if original.revision < 0x50
        && let Some(lines) = legacy_lines(&note.text, &native.line_attributes)
    {
        record.data.splice(original.lines, lines);
        return Ok(());
    }
    let lines = unicode_lines(&note.text, &native.line_attributes)?;
    record.data.splice(original.lines, lines);
    if original.revision < 0x50 {
        record.data[4..6].copy_from_slice(&0x50_u16.to_le_bytes());
        if original.revision == 0x30 {
            // Later nested records store the TText object index here. The old
            // reader uses the zero-initialized value when no index is stored.
            record.data.splice(6..6, [0; 2]);
        }
    }
    Ok(())
}

fn legacy_lines(text: &str, attributes: &[i32]) -> Option<Vec<u8>> {
    let count = u32::try_from(attributes.len()).ok()?;
    let mut bytes = count.to_le_bytes().to_vec();
    for (line, attribute) in text.split('\n').zip(attributes) {
        let encoded = line.chars().map(ansi_byte).collect::<Option<Vec<_>>>()?;
        bytes.push(u8::try_from(encoded.len() + 1).ok()?);
        bytes.extend(encoded);
        bytes.push(0);
        bytes.extend(attribute.to_le_bytes());
    }
    Some(bytes)
}

fn unicode_lines(text: &str, attributes: &[i32]) -> Result<Vec<u8>, Error> {
    let count = u32::try_from(attributes.len()).map_err(|_| Error::NativeWriteUnsupported)?;
    let mut bytes = count.to_le_bytes().to_vec();
    for (line, attribute) in text.split('\n').zip(attributes) {
        let count = u32::try_from(line.encode_utf16().count())
            .map_err(|_| Error::NativeWriteUnsupported)?;
        bytes.extend(count.to_le_bytes());
        bytes.extend(line.encode_utf16().flat_map(u16::to_le_bytes));
        bytes.extend(attribute.to_le_bytes());
    }
    Ok(bytes)
}

/// The schematic text constructor and nested `TText` writer initialize the
/// current record with an independent position and default appearance.
pub fn create(
    at: Point,
    text: &str,
    format: TextFormat,
) -> Result<(NativeRecord, NativeText), Error> {
    let native = NativeText {
        sub_grid: [0; 2],
        font_family: "Arial".into(),
        font_color: 0x00ff_0000,
        font_size: 8,
        font_style: 0,
        symbol_font: "Symbol".into(),
        mode: 0,
        background: Some(0x00ff_ffff),
        border: true,
        line_attributes: vec![0; text.split('\n').count()],
    };
    let anchor = anchor_bytes(at, native.sub_grid)?;
    let mut data = anchor.to_vec();
    data.extend(0x70_u16.to_le_bytes());
    data.extend([0, 0, 1]); // object index and independent position flag
    data.extend(anchor);
    data.extend([0; 32]); // four axis-relative positions
    data.extend(12_u16.to_le_bytes());
    data.extend(u16::MAX.to_le_bytes()); // axis reference
    data.extend(encode_obss_string(&native.font_family));
    for value in [native.font_color, native.font_size, native.font_style] {
        data.extend(value.to_le_bytes());
    }
    data.extend(unicode_lines(text, &native.line_attributes)?);
    data.push(native.mode);
    data.extend(encode_obss_string(&native.symbol_font));
    let formatting = format == TextFormat::Tina || native_format(text, true) == TextFormat::Plain;
    for value in [1_u32, 0x00ff_ffff, 1, u32::from(formatting)] {
        data.extend(value.to_le_bytes());
    }
    // Default fraction, paragraph, exponent, and index settings from FUN_01d11b00.
    for value in [0.5_f64, 0.5, 0.75, 0.75, 0.3, 0.5] {
        data.extend(value.to_le_bytes());
    }
    data.extend(2_u16.to_le_bytes());
    data.extend([0xff; 10]); // default text colors and secondary axis reference
    data.extend([0; 16]); // secondary position
    data.extend(0_u32.to_le_bytes()); // empty auxiliary UTF-16 string
    data.extend(encode_obss_string(&new_identity()));
    Ok((
        NativeRecord {
            tag: TAG,
            version: 0x102,
            data,
        },
        native,
    ))
}

pub(super) fn duplicate(template: &NativeRecord, note: &Note) -> Result<NativeRecord, Error> {
    let mut record = rewrite(template, note)?;
    let original = decode(&record)?.ok_or(Error::NativeWriteUnsupported)?;
    if let Some(at) = original.identity_at {
        record.data.truncate(at);
        record.data.extend(encode_obss_string(&new_identity()));
    }
    Ok(record)
}

fn new_identity() -> String {
    static NEXT_IDENTITY: AtomicU64 = AtomicU64::new(0);
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let sequence = NEXT_IDENTITY.fetch_add(1, Ordering::Relaxed);
    // TINA reads this as a name. Time, process and sequence distinguish objects
    // without serializing an address from the running editor.
    format!("Text_{time:X}{:08X}{sequence:016X}", std::process::id())
}
