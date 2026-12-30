//! Shared native component property layout from `FUN_01cf7770` and `FUN_01cf5c20`.

use std::mem::size_of;
use std::ops::Range;

use super::{Error, latin1, read_u16, read_u32};
use crate::global_parameters::Bindings;

pub(super) const EXPRESSION_VERSION: u16 = 0x43;
// Cached zero followed by a one-byte counted expression containing only NUL.
pub(super) const EMPTY_EXPRESSION_FIELD: [u8; 11] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0];

pub(super) fn scalar_offset(version: u16, header: &[u8]) -> Option<usize> {
    let layout = property_header(version, header)?;
    Some(header.len() - layout.remaining.len())
}

/// Revision 0x42 adder and multiplier records have one state byte per
/// scalar. The common header reader already stepped past the first one.
pub(super) fn control_scalars<const N: usize>(version: u16, body: &[u8]) -> Option<[f64; N]> {
    if version != 0x42 {
        return None;
    }
    let start = scalar_offset(version, body)?.checked_sub(1)?;
    let mut fields = &body[start..];
    let mut values = [0.0; N];
    for (index, value) in values.iter_mut().enumerate() {
        let bytes = fields.strip_prefix(&[u8::from(index == 0)])?;
        let (scalar, _, rest) = NominalValue::read_scalar(version, bytes, false)?;
        *value = scalar.number;
        fields = rest;
    }
    fields.is_empty().then_some(values)
}

/// The byte loaded into component field 0xAC is set by the native Deactivate action.
pub(super) fn inactive(version: u16, header: &[u8]) -> bool {
    version >= 0x47 && property_header(version, header).is_some_and(|layout| layout.inactive)
}

struct Header<'a> {
    remaining: &'a [u8],
    inactive: bool,
    package_start: usize,
    package: &'a [u8],
    parameters: Range<usize>,
    unit: u32,
    swaps: &'a [u8],
}

/// First name-index table (including count), relative to the body after the caption.
/// Check the rest of the envelope too, so a truncated header is never editable.
pub(super) fn parameter_table(version: u16, body: &[u8]) -> Option<Range<usize>> {
    if !(0x24..=super::stock::VERSION).contains(&version) {
        return None;
    }
    Some(property_header(version, body)?.parameters)
}

/// Only expose the short string after verifying the complete common header.
/// Earlier revisions use a fixed-size module field, and macro wrappers have
/// their own payload before the name tables.
pub(super) fn module(tag: u16, version: u16, body: &[u8]) -> Option<super::module_name::Module> {
    if !(0x29..=super::stock::VERSION).contains(&version)
        || !super::parameters::tag_supported(tag)
        || super::stock::is_legacy(tag, version, body)
    {
        return None;
    }
    let layout = property_header(version, body)?;
    super::module_name::Module::read(
        tag,
        version,
        body,
        layout.package,
        layout.unit,
        !layout.swaps.is_empty(),
    )
}

/// `FUN_01cf7770` reads the package field after the optional instance id.
/// A malformed swap table invalidates the entire selection.
pub(super) fn package(version: u16, body: &[u8]) -> Option<crate::package::PackageSelection> {
    if !(0x34..=0x47).contains(&version) {
        return None;
    }
    let layout = property_header(version, body)?;
    let text = std::str::from_utf8(layout.package).ok()?;
    selection(text, layout.unit, layout.swaps)
}

pub(super) fn selection(
    text: &str,
    unit: u32,
    swaps: &[u8],
) -> Option<crate::package::PackageSelection> {
    let (footprint, component) = text.strip_suffix(')')?.split_once(" (")?;
    let selection = crate::package::PackageSelection {
        id: crate::package::PackageId {
            component: component.to_owned(),
            footprint: footprint.to_owned(),
            unit,
        },
        permutations: permutations(swaps)?,
    };
    selection.validate().ok()?;
    Some(selection)
}

/// Preserve the complete property envelope including opaque swap row trailers.
pub(super) fn write_package(
    record: &mut super::NativeRecord,
    part: &super::Part,
) -> Result<(), Error> {
    let selected = part.native_package_selection();
    // The macro payload separates the name from the unit and swap rows.
    // Never patch through it using the ordinary scalar layout.
    if record.tag == super::MACRO_RECORD_TAG {
        return if part
            .native_macro
            .as_ref()
            .and_then(|m| m.package.as_deref())
            == selected
        {
            Ok(())
        } else {
            Err(Error::NativeWriteUnsupported)
        };
    }
    if part.native_module_name().is_none() && selected.is_none() {
        return Ok(());
    }
    let (_, at) = super::component_label(record.version, &record.data)
        .ok_or(Error::NativeWriteUnsupported)?;
    let body = &record.data[at..];
    if let Some(name) = part.native_module_name() {
        let previous =
            module(record.tag, record.version, body).ok_or(Error::NativeWriteUnsupported)?;
        if !previous.swapped && selected.is_none_or(|s| s.permutations.is_empty()) {
            if previous.name == name {
                return Ok(());
            }
            let layout =
                property_header(record.version, body).ok_or(Error::NativeWriteUnsupported)?;
            let start = at + layout.package_start;
            let end = start + layout.package.len() + 2;
            return previous.write(record, start, end, part, name);
        }
        // A malformed swap table can be retained verbatim during unrelated edits.
        // Only a checked package assignment may replace a swapped module name.
        if previous.name == name && selected.is_none() && package(record.version, body).is_none() {
            return Ok(());
        }
        if selected.is_none_or(|s| s.id.footprint != name) {
            return Err(Error::NativeWriteUnsupported);
        }
    }
    let selection = selected.ok_or(Error::NativeWriteUnsupported)?;
    let old = package(record.version, body);
    if old.as_ref() == Some(selection) {
        return Ok(());
    }
    let layout = property_header(record.version, body).ok_or(Error::NativeWriteUnsupported)?;
    let owner = if let Some(ref previous) = old {
        if previous.permutations != selection.permutations {
            return Err(Error::NativeWriteUnsupported);
        }
        &previous.id.component
    } else {
        if record.version != super::stock::VERSION
            || !super::stock::is_owned(record.tag, record.version, body)
            || layout.unit != 1
            || !layout.swaps.is_empty()
            || !selection.permutations.is_empty()
        {
            return Err(Error::NativeWriteUnsupported);
        }
        super::stock::passive_owner(record.tag).ok_or(Error::NativeWriteUnsupported)?
    };
    let id = &selection.id;
    if owner != id.component || layout.unit != id.unit || selection.validate().is_err() {
        return Err(Error::NativeWriteUnsupported);
    }
    let start = at + layout.package_start;
    let end = start + layout.package.len() + 2;
    let text = format!("{} ({})", id.footprint, id.component);
    record
        .data
        .splice(start..end, super::encode_obss_string(&text));
    Ok(())
}

// FUN_00eaa4b0 reads comma-terminated destination:source pairs. Each
// table row transforms the result of the preceding row. The name-index
// trailer is separate from the pad identifiers.
fn permutations(mut data: &[u8]) -> Option<Vec<crate::package::PadPermutation>> {
    use std::collections::BTreeMap;
    let mut result = Vec::new();
    while !data.is_empty() {
        let (row, rest) = short_string(data)?;
        data = rest.get(4..)?;
        let text = std::str::from_utf8(row).ok()?.strip_suffix(',')?;
        let mut sources = BTreeMap::new();
        for pair in text.split(',') {
            let (to, from) = pair.split_once(':')?;
            if sources.insert(to.to_owned(), from.to_owned()).is_some() {
                return None;
            }
        }
        result.push(crate::package::PadPermutation { sources });
    }
    Some(result)
}

pub(super) fn prefix(version: u16, mut remaining: &[u8]) -> Option<(&[u8], &[u8])> {
    remaining = remaining.get(if version < 0x36 { 3 } else { 6 }..)?;
    if version >= 0x34 {
        remaining = after_short_string(remaining)?;
    }
    let (package, tail) = short_string(remaining)?;
    remaining = tail;
    if version >= 0x35 {
        remaining = remaining.get(1..)?;
    }

    Some((package, remaining))
}

fn property_header(version: u16, body: &[u8]) -> Option<Header<'_>> {
    let (package, tail) = prefix(version, body)?;
    let package_start = body.len() - tail.len() - usize::from(version >= 0x35) - package.len() - 2;
    let mut header = property_tail(version, body.len(), package_start, package, tail)?;
    // Only the ordinary scalar layout starts with a property-state byte.
    header.remaining = header.remaining.get(usize::from(version >= 0x35)..)?;
    Some(header)
}

pub(super) fn macro_tail<'a>(
    version: u16,
    package: &'a [u8],
    tail: &'a [u8],
) -> Option<(bool, Option<crate::package::PackageSelection>)> {
    let layout = property_tail(version, tail.len(), 0, package, tail)?;
    if !layout.remaining.is_empty() {
        return None;
    }
    let selected = std::str::from_utf8(package)
        .ok()
        .and_then(|text| selection(text, layout.unit, layout.swaps));
    Some((layout.inactive, selected))
}

fn property_tail<'a>(
    version: u16,
    length: usize,
    package_start: usize,
    package: &'a [u8],
    mut remaining: &'a [u8],
) -> Option<Header<'a>> {
    // Five fixed flag/index bytes and either eleven legacy entries or a
    // counted list of two-byte entries.
    remaining = remaining.get(5..)?;
    remaining = if version < 0x2a {
        remaining.get(22..)?
    } else {
        after_counted_entries(remaining, 2)?
    };
    let start = length - remaining.len();
    let mut parameters = start..start;
    if version >= 0x24 {
        remaining = after_name_index_table(remaining)?;
        parameters.end = length - remaining.len();
        if version >= 0x35 {
            remaining = remaining.get(1..)?;
        }
    }
    let mut unit = 0;
    if version >= 0x25 {
        unit = read_u32(remaining, 0)?;
        remaining = remaining.get(4..)?;
    }
    let swaps = if version >= 0x34 {
        let table = remaining.get(1..)?;
        remaining = after_name_index_table(table)?;
        table.get(4..table.len() - remaining.len())?
    } else {
        &remaining[..0]
    };
    if version >= 0x27 {
        remaining = remaining.get(21..)?;
    }
    if version >= 0x28 {
        remaining = after_short_string(remaining)?;
    }
    if version >= 0x2b {
        remaining = remaining.get(4..)?;
    }
    if version >= 0x2c {
        remaining = after_counted_entries(remaining, 24)?;
    }
    if version >= 0x40 {
        remaining = after_short_string(remaining)?;
    }
    if version >= 0x46 {
        remaining = remaining.get(1..)?;
    }
    let inactive = if version >= 0x47 {
        let (&inactive, tail) = remaining.split_first()?;
        // FUN_01cf76f0 reads the length in UTF-16 code units.
        let length = usize::try_from(read_u32(tail, 0)?).ok()?;
        remaining = tail.get(4..)?.get(length.checked_mul(2)?..)?;
        inactive != 0
    } else {
        false
    };
    Some(Header {
        remaining,
        inactive,
        package_start,
        package,
        parameters,
        unit,
        swaps,
    })
}

fn after_short_string(data: &[u8]) -> Option<&[u8]> {
    short_string(data).map(|(_, rest)| rest)
}

pub(super) fn short_string(data: &[u8]) -> Option<(&[u8], &[u8])> {
    let (length, rest) = data.split_first()?;
    let (text, rest) = rest.split_at_checked(usize::from(*length))?;
    Some((text.strip_suffix(&[0])?, rest))
}

fn after_counted_entries(data: &[u8], entry_size: usize) -> Option<&[u8]> {
    let count = usize::try_from(super::read_i16(data, 0)?).ok()?;
    data.get(2..)?.get(count.checked_mul(entry_size)?..)
}

fn after_name_index_table(data: &[u8]) -> Option<&[u8]> {
    let count = usize::try_from(read_u32(data, 0)?).ok()?;
    let mut remaining = data.get(4..)?;
    for _ in 0..count {
        remaining = after_short_string(remaining)?.get(4..)?;
    }
    Some(remaining)
}

pub(super) struct NominalValue<'a> {
    pub(super) number: f64,
    expression: Option<&'a [u8]>,
}

impl<'a> NominalValue<'a> {
    /// `FUN_01cf5c20` at 0x01CF5C20 reads the little-endian binary64
    /// property, then its counted ANSI expression beginning at 0x43.
    pub(super) fn read(version: u16, data: &'a [u8]) -> Option<Self> {
        Self::read_scalar(version, data, false).map(|(value, _, _)| value)
    }

    pub(super) fn read_scalar(
        version: u16,
        data: &'a [u8],
        has_option: bool,
    ) -> Option<(Self, Option<u8>, &'a [u8])> {
        let (number, suffix) = data.split_at_checked(size_of::<f64>())?;
        let number = f64::from_le_bytes(number.try_into().ok()?);
        let (option, suffix) = if has_option {
            let (option, tail) = suffix.split_first()?;
            (Some(*option), tail)
        } else {
            (None, suffix)
        };
        let (expression, tail) = if version >= EXPRESSION_VERSION {
            let length = usize::from(read_u16(suffix, 0)?);
            let (text, tail) = suffix.get(2..)?.split_at_checked(length)?;
            if !text.is_empty() {
                text.strip_suffix(&[0])?;
            }
            (Some(text), tail)
        } else {
            (None, suffix)
        };
        Some((Self { number, expression }, option, tail))
    }

    pub(super) fn display_text(&self) -> String {
        self.expression
            .and_then(|text| text.strip_suffix(&[0]))
            .filter(|text| !text.is_empty())
            .map_or_else(|| self.number.to_string(), latin1)
    }

    pub(super) const fn has_explicit_empty_expression(&self) -> bool {
        matches!(self.expression, Some([0]))
    }

    fn span(&self, start: usize) -> Range<usize> {
        let end = start + size_of::<f64>() + self.expression.map_or(0, |text| 2 + text.len());
        start..end
    }
}

/// The cached number paired with the original editable text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedScalar {
    number: [u8; 8],
    text: String,
}

impl SavedScalar {
    pub(super) fn from_property(property: &NominalValue<'_>) -> Self {
        Self {
            number: property.number.to_le_bytes(),
            text: property.display_text(),
        }
    }

    pub(super) fn from_saved_parts(number: [u8; 8], expression: &[u8]) -> Self {
        Self {
            number,
            text: latin1(expression),
        }
    }

    pub(super) fn editable_text(&self) -> String {
        if self.text.is_empty() {
            f64::from_le_bytes(self.number).to_string()
        } else {
            self.text.clone()
        }
    }

    pub(super) fn resolve(&self, bindings: &Bindings) -> Result<f64, String> {
        if self.text.is_empty() {
            let number = f64::from_le_bytes(self.number);
            if number.is_finite() {
                Ok(number)
            } else {
                Err("its saved value must be finite".into())
            }
        } else {
            self.value_with(&self.text, bindings)
        }
    }

    pub(super) fn value(&self, current_text: &str) -> Result<f64, &'static str> {
        let entered = numeric_value(current_text)
            .ok_or("its nominal value needs a supported numeric expression")?;
        let number = if current_text == self.text {
            f64::from_le_bytes(self.number)
        } else {
            entered
        };
        if number.is_finite() {
            Ok(number)
        } else {
            Err("its nominal value must be finite")
        }
    }

    pub(super) fn value_with(
        &self,
        current_text: &str,
        bindings: &Bindings,
    ) -> Result<f64, String> {
        if numeric_value(current_text).is_some() {
            return self.value(current_text).map_err(str::to_owned);
        }
        bindings.evaluate(current_text)
    }
}

pub(super) fn numeric_value(value: &str) -> Option<f64> {
    tiara_formats::numeric_format::parse_engineering_number(value)
        .ok()
        .filter(|number| number.is_finite())
}

pub(super) fn clear_expression(version: u16, data: &mut Vec<u8>, at: usize) -> Result<(), Error> {
    let original = NominalValue::read(version, &data[at..]).ok_or(Error::NativeWriteUnsupported)?;
    if original.expression.is_none() {
        return Err(Error::NativeWriteUnsupported);
    }
    data.splice(original.span(at), EMPTY_EXPRESSION_FIELD);
    Ok(())
}

pub(super) fn replace(
    version: u16,
    data: &mut Vec<u8>,
    at: usize,
    value: &str,
    evaluate: impl FnOnce(&str) -> Result<f64, String>,
) -> Result<(), Error> {
    let original = NominalValue::read(version, &data[at..]).ok_or(Error::NativeWriteUnsupported)?;
    if value.contains(['\0', '\r', '\n']) {
        return Err(Error::NativePassiveValueUnsupported);
    }
    let number = match numeric_value(value) {
        Some(number) => number,
        None if original.expression.is_some() => {
            evaluate(value).map_err(Error::NativeValueExpression)?
        }
        None => return Err(Error::NativePassiveValueUnsupported),
    };
    if original.expression.is_none() && value != number.to_string() {
        return Err(Error::NativePassiveDecimalRequired);
    }
    let mut replacement = number.to_le_bytes().to_vec();
    if original.expression.is_some() {
        let length = u16::try_from(value.len().saturating_add(1))
            .map_err(|_| Error::NativePassiveValueUnsupported)?;
        replacement.extend(length.to_le_bytes());
        replacement.extend(value.bytes());
        replacement.push(0);
    }
    data.splice(original.span(at), replacement);
    Ok(())
}
