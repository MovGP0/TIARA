//! The embedded device in an installed native Spice Macro (OBSS tag 0x0109).
//!
//! `FUN_017690a0` reads two short strings, description, parameters and pins,
//! two flags, then a u16 shape version and the device via its DDB reader.
//! Versions 0x17..=0x21 are supported here. The macro circuit is not imported.

use std::io::Read;
use std::path::{Component, Path, PathBuf};

use crate::ddb_device;
use crate::obss::Container;
use crate::symbol_library::{SymbolDrawing, drawing_from_device};
use tiara_obss::read_string_bytes;

/// Resolves a relative macro reference under the external installation.
#[must_use]
pub fn file_in(root: &Path, relative: &str) -> Option<PathBuf> {
    let normalized = relative.replace('\\', "/");
    if normalized.contains(':') || normalized.chars().any(char::is_control) {
        return None;
    }
    let path = Path::new(&normalized);
    if !path
        .components()
        .all(|component| matches!(component, Component::Normal(_)))
        || !path
            .components()
            .next()?
            .as_os_str()
            .eq_ignore_ascii_case("MACROLIB")
        || !path.extension()?.eq_ignore_ascii_case("tsm")
    {
        return None;
    }
    Some(root.join(path))
}

/// Loads only the embedded symbol, using the existing bounded DDB decoder.
#[must_use]
pub fn read(path: &Path) -> Option<SymbolDrawing> {
    let source = decoded_source(&std::fs::read(path).ok()?)?;
    let mut container = Container::open(std::io::Cursor::new(source)).ok()?;
    let records = container.records().ok()?;
    let mut macros = records
        .into_iter()
        .filter(|record| matches!(record.tag, 0x0108 | 0x0109));
    let record = macros.next()?;
    let minimum = if record.tag == 0x0108 { 0x15 } else { 0x17 };
    if macros.next().is_some() || !(minimum..=0x21).contains(&record.sub) {
        return None;
    }
    let data = container.read(record).ok()?;
    let (device, _, _) = prefix(&data, record.tag, record.sub, record.data_at)?;
    Some(drawing_from_device(&device))
}

/// Common macro fields through the embedded DDB, followed by the
/// type-specific data. Keep track of explicit pin declarations separately.
pub(crate) fn prefix(
    data: &[u8],
    tag: u16,
    revision: u16,
    offset: u64,
) -> Option<(ddb_device::Device, bool, &[u8])> {
    let mut at = 0;
    read_string_bytes(data, &mut at).ok()?;
    read_string_bytes(data, &mut at).ok()?;
    let thresholds = if tag == 0x0108 {
        [(0x16, 1), (0x16, 2), (0x15, 1)]
    } else {
        [(0x18, 1), (0x18, 2), (0x17, 1)]
    };
    let mut declared = false;
    for (index, (threshold, width)) in thresholds.into_iter().enumerate() {
        let field = if revision < threshold {
            read_string_bytes(data, &mut at).ok()?
        } else {
            let length = u32::from_le_bytes(data.get(at..at.checked_add(4)?)?.try_into().ok()?);
            let start = at.checked_add(4)?;
            at = start.checked_add(usize::try_from(length).ok()?.checked_mul(width)?)?;
            data.get(start..at)?
        };
        if index == 2 {
            declared = field.iter().any(|&b| b != 0);
        }
    }
    at = at.checked_add(2)?;
    let version = u16::from_le_bytes(data.get(at..at.checked_add(2)?)?.try_into().ok()?);
    if !(0x100..=0x105).contains(&version) {
        return None;
    }
    at = at.checked_add(2)?;
    let (device, used) = ddb_device::read_device_prefix(
        data.get(at..)?,
        version,
        offset.checked_add(u64::try_from(at).ok()?)?,
    )
    .ok()?;
    Some((device, declared, data.get(at.checked_add(used)?..)?))
}

fn decoded_source(source: &[u8]) -> Option<Vec<u8>> {
    if source.get(..7)? != crate::obss::MAGIC || source.get(11..13)? != 2_u16.to_le_bytes() {
        return None;
    }
    let size = usize::try_from(u32::from_le_bytes(source.get(15..19)?.try_into().ok()?)).ok()?;
    let end = 19_usize.checked_add(size)?;
    let description = source.get(19..end)?;
    let flags = u32::from_le_bytes(
        description
            .get(description.len().checked_sub(4)?..)?
            .try_into()
            .ok()?,
    );
    if flags & 1 == 0 {
        return Some(source.to_vec());
    }
    let mut decoded = Vec::new();
    // The same descriptor flag and zlib transport as native circuit files.
    // Bound the expansion before the OBSS and DDB length checks run.
    flate2::read::ZlibDecoder::new(source.get(end..)?)
        .take(64 * 1024 * 1024 + 1)
        .read_to_end(&mut decoded)
        .ok()?;
    if decoded.len() > 64 * 1024 * 1024 {
        return None;
    }
    let mut result = source.get(..end)?.to_vec();
    result.extend(decoded);
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_macro_references_cannot_escape_the_installation() {
        for relative in [
            "../private.tsm",
            "MACROLIB/../../private.tsm",
            "C:\\private.tsm",
            "\\\\server\\private.tsm",
            "/private.tsm",
            "MACROLIB/bad.dll",
        ] {
            assert!(
                file_in(Path::new("installation"), relative).is_none(),
                "{relative}"
            );
        }
        assert_eq!(
            file_in(Path::new("installation"), "MACROLIB/Sensor/PIR sensor.TSM"),
            Some(Path::new("installation").join("MACROLIB/Sensor/PIR sensor.TSM"))
        );
    }
}
