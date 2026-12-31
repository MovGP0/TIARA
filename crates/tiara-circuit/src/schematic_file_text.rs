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
use crate::schematic_document::{
    NativeText, Note, NoteKind, TextAppearance, TextBorder, TextProperties,
};

pub(super) const TAG: u16 = 0x0106;
const TEXT_REVISION: u16 = 0x70;
/// Text subtype passed by the Python Shell's Place command (`FUN_0146f670`).
pub const PYTHON_SCRIPT: u8 = 7;
pub const GLOBAL_PARAMETERS: u8 = 2;
pub const SPICE_COMMAND: u8 = super::operating_point::SPICE_COMMAND_NOTE;

/// Windows registered format for editable equations.
pub const EQUATION_CLIPBOARD_FORMAT: &str = "Tina &text";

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

// FUN_01a61410 reads overlaps before sizes. The settings dialog
// (FUN_01466720) interleaves each size with its corresponding overlap.
const DIALOG_SLOTS: [usize; 6] = [1, 3, 0, 2, 4, 5];

const fn font_offset(revision: u16) -> usize {
    if revision == 0x30 { 47 } else { 49 }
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

/// The last short string in a 0x102 text record is its persisted identity.
/// Earlier records and opaque bodies have no verified XML binding.
pub fn translation_key(record: &NativeRecord) -> Option<(String, bool)> {
    let note = project(record)?;
    let id = TextBody(record.data.get(note.identity_at?..)?).short_string()?;
    let formatted = TextBody(record.data.get(note.formatting_at..)?).u32()? != 0;
    (!id.is_empty()).then_some((id, formatted))
}

fn decode_body(data: &[u8], version: u16, revision: u16) -> Option<Decoded> {
    let units = NATIVE_UNITS_PER_GRID_SQUARE;
    let [x, y] = [i32::from(read_i16(data, 0)?), i32::from(read_i16(data, 2)?)];
    let at = Point::new(x.div_euclid(units), y.div_euclid(units));
    let sub_grid = [
        u8::try_from(x.rem_euclid(units)).ok()?,
        u8::try_from(y.rem_euclid(units)).ok()?,
    ];
    let font_start = font_offset(revision);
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
    let has_background = body.u32()? & 0xff != 0;
    let background_color = body.u32()?;
    let border_style = match body.u32()? & 0xff {
        0 => TextBorder::None,
        2 => TextBorder::Dotted,
        _ => TextBorder::Solid,
    };
    let formatting_at = data.len() - body.0.len();
    // The nested renderer only interprets commands when its format flag is set.
    let formatting = body.u32()? != 0;
    let mut ratios = [0; 6];
    for slot in DIALOG_SLOTS {
        let value = f64::from_le_bytes(body.take(8)?.try_into().ok()?);
        // Project percentages for the dialog. Preserve the actual binary
        // coefficients when the corresponding spinner has not changed.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let percent = (value * 100.0).round_ties_even() as u16;
        ratios[slot] = percent;
    }
    body.take(2 + 2 * 4 + 2 + 2 * 8)?;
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
        text_format: native_format(&text, formatting && mode != PYTHON_SCRIPT),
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
            border: border_style != TextBorder::None,
            border_style,
            ratios,
            supports_popup: revision > 0x50,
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

pub(super) struct TextBody<'a>(pub(super) &'a [u8]);

impl<'a> TextBody<'a> {
    fn take(&mut self, len: usize) -> Option<&'a [u8]> {
        let (prefix, remaining) = self.0.split_at_checked(len)?;
        self.0 = remaining;
        Some(prefix)
    }

    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    pub(super) fn short_string(&mut self) -> Option<String> {
        let len = usize::from(self.take(1)?[0]);
        if len == 0 {
            return Some(String::new());
        }
        let bytes = self.take(len)?.strip_suffix(&[0])?;
        Some(bytes.iter().copied().map(ansi_char).collect())
    }

    pub(super) fn wide_string(&mut self) -> Option<String> {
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

    pub(super) fn lines(&mut self, wide: bool) -> Option<(String, Vec<i32>)> {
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

pub(super) use tiara_formats::windows_1252::{ansi_byte, ansi_char};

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
    let python = native.mode == PYTHON_SCRIPT;
    let spice = native.mode == SPICE_COMMAND;
    let parameters = native.mode == GLOBAL_PARAMETERS
        && note.text_format.is_plain()
        && crate::global_parameters::is_native_parameter_text(&note.text);
    if note.kind != NoteKind::Text
        || note.marker.is_some()
        || (python && (!note.is_python_script() || !note.text_format.is_plain()))
        || (spice && !note.is_spice_command_text())
        || (parameters && !note.is_parameter_text())
        || (!python && !spice && !parameters && !note.purpose.is_plain())
        || note.appearance.is_some()
        || native.sub_grid != original.native.sub_grid
        || native.symbol_font != original.native.symbol_font
        || native.supports_popup != original.native.supports_popup
        || native.border != (native.border_style != TextBorder::None)
    {
        return Err(Error::NativeWriteUnsupported);
    }
    let mut record = template.clone();
    if note.at != original.at {
        record.data[..4].copy_from_slice(&anchor_bytes(note.at, native.sub_grid)?);
    }
    let editable = (matches!(original.native.mode, 0 | 3) && matches!(native.mode, 0 | 3))
        || (python && original.native.mode == PYTHON_SCRIPT)
        || (parameters
            && original.native.mode == GLOBAL_PARAMETERS
            && original.text_format.is_plain()
            && crate::global_parameters::is_native_parameter_text(&original.text))
        || (spice
            && original.native.mode == SPICE_COMMAND
            && original.text_format.is_plain()
            && note.text_format.is_plain());
    if native != &original.native {
        if !editable {
            return Err(Error::NativeWriteUnsupported);
        }
        rewrite_appearance(&mut record.data, &original, native)?;
    }
    let changed_font = native.font_family != original.native.font_family;
    let family_bytes = original.lines.start - 12 - font_offset(original.revision);
    if note.text != original.text
        || note.text_format != original.text_format
        || native.line_attributes != original.native.line_attributes
    {
        if !editable || native.line_attributes.len() != note.text.split('\n').count() {
            return Err(Error::NativeWriteUnsupported);
        }
        rewrite_lines(&mut record, original, note, native)?;
    }
    if changed_font {
        // Promoting a legacy string to UTF-16 can also insert an object index.
        let start = font_offset(read_u16(&record.data, 4).ok_or_else(corrupt)?);
        let encoded = short_string(&native.font_family).ok_or(Error::NativeWriteUnsupported)?;
        record.data.splice(start..start + family_bytes, encoded);
    }
    Ok(record)
}

fn rewrite_appearance(
    data: &mut [u8],
    original: &Decoded,
    native: &NativeText,
) -> Result<(), Error> {
    let old = &original.native;
    let flag = original.formatting_at;
    if native.mode != old.mode {
        if !old.supports_popup {
            return Err(Error::NativeWriteUnsupported);
        }
        data[original.lines.end] = native.mode;
    }
    if old.background != native.background {
        data[flag - 12..flag - 8]
            .copy_from_slice(&u32::from(native.background.is_some()).to_le_bytes());
        if let Some(color) = native.background {
            data[flag - 8..flag - 4].copy_from_slice(&color.to_le_bytes());
        }
    }
    if old.border_style != native.border_style {
        data[flag - 4..flag].copy_from_slice(&border_code(native.border_style).to_le_bytes());
    }
    for (index, slot) in DIALOG_SLOTS.into_iter().enumerate() {
        if old.ratios[slot] != native.ratios[slot] {
            let at = flag + 4 + index * 8;
            let ratio = f64::from(native.ratios[slot]) / 100.0;
            data[at..at + 8].copy_from_slice(&ratio.to_le_bytes());
        }
    }
    for (field, value) in data[original.lines.start - 12..original.lines.start]
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip([native.font_color, native.font_size, native.font_style])
    {
        field.copy_from_slice(&value.to_le_bytes());
    }
    Ok(())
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

pub(super) fn legacy_lines(text: &str, attributes: &[i32]) -> Option<Vec<u8>> {
    let count = u32::try_from(attributes.len()).ok()?;
    let mut bytes = count.to_le_bytes().to_vec();
    for (line, attribute) in text.split('\n').zip(attributes) {
        bytes.extend(short_string(line)?);
        bytes.extend(attribute.to_le_bytes());
    }
    Some(bytes)
}

pub(super) fn short_string(value: &str) -> Option<Vec<u8>> {
    let mut bytes = vec![0];
    for ch in value.chars() {
        bytes.push(ansi_byte(ch)?);
    }
    bytes.push(0);
    bytes[0] = u8::try_from(bytes.len() - 1).ok()?;
    Some(bytes)
}

pub(super) fn append_wide_string(bytes: &mut Vec<u8>, text: &str) -> Result<(), Error> {
    let count =
        u32::try_from(text.encode_utf16().count()).map_err(|_| Error::NativeWriteUnsupported)?;
    bytes.extend(count.to_le_bytes());
    bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    Ok(())
}

pub(super) fn unicode_lines(text: &str, attributes: &[i32]) -> Result<Vec<u8>, Error> {
    let count = u32::try_from(attributes.len()).map_err(|_| Error::NativeWriteUnsupported)?;
    let mut bytes = count.to_le_bytes().to_vec();
    for (line, attribute) in text.split('\n').zip(attributes) {
        append_wide_string(&mut bytes, line)?;
        bytes.extend(attribute.to_le_bytes());
    }
    Ok(bytes)
}

const fn border_code(border: TextBorder) -> u32 {
    match border {
        TextBorder::None => 0,
        TextBorder::Solid => 1,
        TextBorder::Dotted => 2,
    }
}

fn default_text(text: &str) -> Result<NativeText, Error> {
    let properties = TextAppearance::native_default()
        .properties
        .ok_or_else(corrupt)?;
    Ok(NativeText {
        sub_grid: [0; 2],
        font_family: properties.font_family,
        font_color: properties.font_color,
        font_size: properties.font_size,
        font_style: properties.font_style,
        symbol_font: "Symbol".into(),
        mode: 0,
        background: Some(0x00ff_ffff),
        border: true,
        border_style: TextBorder::Solid,
        ratios: properties.ratios,
        supports_popup: true,
        line_attributes: vec![0; text.split('\n').count()],
    })
}

// FUN_01a61fe0 writes the same TText body in a schematic and in the
// standalone editor. Only the schematic provides an outer anchor and name.
fn write_body(
    data: &mut Vec<u8>,
    anchor: [u8; 4],
    text: &str,
    format: TextFormat,
    native: &NativeText,
) -> Result<(), Error> {
    data.extend([0, 0, 1]); // object index and independent position flag
    data.extend(anchor);
    data.extend([0; 32]); // four axis-relative positions
    data.extend(12_u16.to_le_bytes());
    data.extend(u16::MAX.to_le_bytes()); // axis reference
    data.extend(short_string(&native.font_family).ok_or(Error::NativeWriteUnsupported)?);
    for value in [native.font_color, native.font_size, native.font_style] {
        data.extend(value.to_le_bytes());
    }
    data.extend(unicode_lines(text, &native.line_attributes)?);
    data.push(native.mode);
    data.extend(encode_obss_string(&native.symbol_font));
    let formatting = !matches!(native.mode, PYTHON_SCRIPT | SPICE_COMMAND)
        && (format == TextFormat::Tina || native_format(text, true) == TextFormat::Plain);
    for value in [
        u32::from(native.background.is_some()),
        native.background.unwrap_or(0x00ff_ffff),
        border_code(native.border_style),
        u32::from(formatting),
    ] {
        data.extend(value.to_le_bytes());
    }
    // The writer stores overlaps first, followed by sizes, fraction and special spacing.
    for slot in DIALOG_SLOTS {
        data.extend((f64::from(native.ratios[slot]) / 100.0).to_le_bytes());
    }
    data.extend(2_u16.to_le_bytes());
    data.extend([0xff; 10]); // default text colors and secondary axis reference
    data.extend([0; 16]); // secondary position
    data.extend(0_u32.to_le_bytes()); // empty auxiliary UTF-16 string
    Ok(())
}

/// Encode the complete Equation Editor document, independent of the plain
/// text selection. The clipboard stream has one OBSS system-text record.
///
/// # Errors
/// Rejects empty or malformed equations and unrepresentable type settings.
pub fn encode_equation_clipboard(text: &str, properties: TextProperties) -> Result<Vec<u8>, Error> {
    if text.is_empty() {
        return Err(Error::Corrupt("No equation to copy.".into()));
    }
    crate::equation_text::parse(text).map_err(|why| Error::Corrupt(why.to_string()))?;
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut native = default_text(&text)?;
    let appearance = TextAppearance {
        properties: Some(properties),
        ..TextAppearance::default()
    };
    appearance.validate(Some(&native))?;
    appearance.apply(&mut native);

    // View Copy (FUN_01463ea0) serializes a free-standing object through
    // FUN_01d33380. FUN_01a60e10/20 select the tag and stream revision.
    let mut data = tiara_obss::MAGIC.to_vec();
    data.extend(0_u32.to_le_bytes());
    data.extend(0x0408_u16.to_le_bytes());
    data.extend(TEXT_REVISION.to_le_bytes());
    let size_at = data.len();
    data.extend([0; 4]);
    write_body(&mut data, [0; 4], &text, TextFormat::Tina, &native)?;
    let size =
        u32::try_from(data.len() - size_at - 4).map_err(|_| Error::NativeWriteUnsupported)?;
    data[size_at..size_at + 4].copy_from_slice(&size.to_le_bytes());
    data.extend(tiara_obss::END_TAG.to_le_bytes());
    data.extend([0; 6]);
    Ok(data)
}

/// The schematic text constructor and nested `TText` writer initialize the
/// current record with an independent position and default appearance.
pub fn create(
    at: Point,
    text: &str,
    format: TextFormat,
) -> Result<(NativeRecord, NativeText), Error> {
    let native = default_text(text)?;
    create_record(at, text, format, native)
}

pub fn parameter_note(at: Point, text: &str) -> Result<(NativeRecord, NativeText), Error> {
    let mut native = default_text(text)?;
    native.mode = GLOBAL_PARAMETERS;
    native.font_family = "Tahoma".into();
    native.font_color = 0x0080_8000;
    create_record(at, text, TextFormat::Plain, native)
}

pub fn spice_note(at: Point, text: &str) -> Result<(NativeRecord, NativeText), Error> {
    let mut native = default_text(text)?;
    native.mode = SPICE_COMMAND;
    create_record(at, text, TextFormat::Plain, native)
}

pub fn python_script(
    at: Point,
    text: &str,
    appearance: TextAppearance,
) -> Result<(NativeRecord, NativeText), Error> {
    let mut native = default_text(text)?;
    appearance.validate(Some(&native))?;
    appearance.apply(&mut native);
    native.mode = PYTHON_SCRIPT;
    create_record(at, text, TextFormat::Plain, native)
}

fn create_record(
    at: Point,
    text: &str,
    format: TextFormat,
    native: NativeText,
) -> Result<(NativeRecord, NativeText), Error> {
    let anchor = anchor_bytes(at, native.sub_grid)?;
    let mut data = anchor.to_vec();
    data.extend(TEXT_REVISION.to_le_bytes());
    write_body(&mut data, anchor, text, format, &native)?;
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

#[cfg(test)]
mod equation_clipboard_tests {
    use super::*;
    use std::io::Cursor;

    fn properties() -> TextProperties {
        TextProperties {
            font_family: "André".into(),
            font_size: 17,
            font_color: 0x0012_3456,
            font_style: 3,
            ratios: [81, 11, 72, 22, 32, 45],
        }
    }

    #[test]
    fn standalone_equation_has_one_free_object_and_no_schematic_envelope()
    -> Result<(), Box<dyn std::error::Error>> {
        let source = "R = 5 Ω\r\nI = \\f(V,R)";
        let bytes = encode_equation_clipboard(source, properties())?;
        let mut stream = tiara_obss::Container::open(Cursor::new(&bytes))?;
        let records = stream.records()?;
        assert_eq!(records.len(), 2);
        assert_eq!((records[0].tag, records[0].sub), (0x0408, 0x70));
        assert!(records[1].ends_the_file());
        assert_eq!(records[1].next(), u64::try_from(bytes.len())?);
        let body = stream.read(records[0])?;
        assert_eq!(body[..3], [0, 0, 1]);
        assert_eq!(&body[39..43], &[12, 0, 255, 255]);
        assert_eq!(&body[43..50], b"\x06Andr\xe9\x00");
        let ratios_at = body.len() - (6 * 8 + 2 + 8 + 2 + 16 + 4);
        for (index, percent) in [11, 22, 81, 72, 32, 45].into_iter().enumerate() {
            let start = ratios_at + index * 8;
            assert_eq!(
                body[start..start + 8],
                (f64::from(percent) / 100.).to_le_bytes()
            );
        }
        // The native schematic reader consumes the same body after an anchor
        // and a revision. The outer identity belongs only to a sheet.
        let mut data = vec![0; 4];
        data.extend(records[0].sub.to_le_bytes());
        data.extend(body);
        data.extend(encode_obss_string("Example"));
        let note = decode(&NativeRecord {
            tag: TAG,
            version: 0x102,
            data,
        })?
        .ok_or("missing text")?;
        assert_eq!(note.text, source.replace("\r\n", "\n"));
        assert_eq!(note.text_format, TextFormat::Tina);
        assert_eq!(note.native.font_family, properties().font_family);
        assert_eq!(note.native.font_size, properties().font_size);
        assert_eq!(note.native.font_style, properties().font_style);
        assert_eq!(note.native.font_color, properties().font_color);
        assert_eq!(note.native.line_attributes, [0, 0]);
        assert_eq!(note.native.background, None);
        assert_eq!(note.native.border_style, TextBorder::None);
        Ok(())
    }

    #[test]
    fn standalone_equation_rejects_unrepresentable_source_or_style() {
        for source in ["", "R\0", "\\f(X,"] {
            assert!(encode_equation_clipboard(source, properties()).is_err());
        }
        let mut style = properties();
        style.font_family = "漢字".into();
        assert!(encode_equation_clipboard("R", style).is_err());
        let mut style = properties();
        style.ratios[0] = 0;
        assert!(encode_equation_clipboard("R", style).is_err());
    }
}
