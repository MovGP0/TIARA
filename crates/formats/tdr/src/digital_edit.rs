//! Native digital curve settings. `FUN_01AD5480` stages a number-system index
//! and checks names in provider order. `FUN_01CCA160` walks those contacts
//! backwards for display and includes every contact when the list is empty.
use std::collections::BTreeSet;
use std::io;

use super::encoding::short_text;
use super::{
    Archive, ChartCurve, CurveSourceKind, DIGITAL_CURVE, DigitalBus, Object, Record, digital_time,
    encode, invalid, obss,
};

fn validate_numbers(numbers: u8) -> io::Result<()> {
    if numbers > 3 {
        return Err(invalid(format!(
            "Unsupported TDR bus number system {numbers}."
        )));
    }
    Ok(())
}

fn validate_members(curve: &ChartCurve<'_>, members: &[String]) -> io::Result<()> {
    if curve.source.kind != CurveSourceKind::DigitalBus {
        return Err(invalid(format!(
            "TDR curve {} is not a digital bus.",
            curve.id
        )));
    }
    validate_numbers(curve.bus_numbers.unwrap_or_default())?;
    super::digital_bus::check_width(members.len())?;
    let mut names = BTreeSet::new();
    for name in members {
        // The native renderer parses Delphi CommaText. Its dialog writes
        // unquoted names, so delimiters or repeated names cannot round-trip.
        if name.is_empty()
            || name.contains([',', '"'])
            || name.chars().any(|c| c.is_control() || c.is_whitespace())
            || !names.insert(name.to_lowercase())
        {
            return Err(invalid("Ambiguous TDR bus member name."));
        }
    }
    Ok(())
}

fn selector_error() -> io::Error {
    invalid("Unknown or duplicate name in TDR bus member filter.")
}

impl ChartCurve<'_> {
    /// Checked contacts in provider order, using Latin-1 legacy text.
    /// No checks means no filtering. An absent curve setting inherits
    /// the provider selector, while an explicit empty one overrides it.
    ///
    /// # Errors
    /// Rejects unsupported or ambiguous bus settings, including scalar lanes.
    pub fn checked_members(&self, bus: &DigitalBus) -> io::Result<Vec<bool>> {
        self.checked_members_with(bus, |bytes| bytes.iter().copied().map(char::from).collect())
    }

    /// Like `Self::checked_members` with the original archive's code page.
    ///
    /// # Errors
    /// Rejects unsupported or ambiguous bus settings, including scalar lanes.
    pub fn checked_members_with(
        &self,
        bus: &DigitalBus,
        decode: impl FnOnce(&[u8]) -> String,
    ) -> io::Result<Vec<bool>> {
        validate_members(self, &bus.members)?;
        let text = decode(self.member_selector.unwrap_or(&bus.selector));
        let mut selected = vec![false; bus.members.len()];
        for name in text.split_terminator(',') {
            let index = bus
                .members
                .iter()
                .position(|member| member == name)
                .ok_or_else(selector_error)?;
            if std::mem::replace(&mut selected[index], true) {
                return Err(selector_error());
            }
        }
        Ok(selected)
    }
}

/// Save the number system and member checks of one digital bus in Latin-1.
/// `checked` follows provider order. An empty selection shows all bits.
///
/// # Errors
/// Rejects invalid targets, unsupported settings and unrepresentable names.
pub fn encode_bus(
    archive: &Archive<'_>,
    curve: u32,
    numbers: u8,
    checked: &[bool],
) -> io::Result<Vec<u8>> {
    encode_bus_with(archive, curve, numbers, checked, |text| {
        text.chars()
            .map(|ch| u8::try_from(ch).map_err(invalid))
            .collect()
    })
}

/// Like `encode_bus` using a lossless legacy encoder for each contact name.
/// The provider and its original held states and timestamps stay untouched.
///
/// # Errors
/// Rejects malformed curves, unsupported settings and unrepresentable filters.
pub fn encode_bus_with(
    archive: &Archive<'_>,
    curve: u32,
    numbers: u8,
    checked: &[bool],
    encode_text: impl Fn(&str) -> io::Result<Vec<u8>>,
) -> io::Result<Vec<u8>> {
    validate_numbers(numbers)?;
    let pages = archive.chart_pages()?;
    let target = pages
        .iter()
        .flat_map(|p| &p.coordinates)
        .flat_map(|g| &g.curves)
        .find(|c| c.id == curve)
        .ok_or_else(|| invalid(format!("Missing TDR curve {curve}.")))?;
    if target.source.kind != CurveSourceKind::DigitalBus {
        return Err(invalid(format!("TDR curve {curve} is not a digital bus.")));
    }
    let provider = archive
        .objects
        .iter()
        .find(|o| o.kind.id() == Some(target.source.provider_id))
        .ok_or_else(|| invalid("Missing TDR bus provider."))?;
    let channel = target.source.channel;
    let (bus, data) = provider.bus_data(channel)?;
    validate_members(target, &bus.members)?;
    let mut previous = f64::NEG_INFINITY;
    for event in data.chunks_exact(8 + bus.members.len()) {
        digital_time(event, &mut previous, channel)?;
    }
    let old = target.member_selector.unwrap_or(&bus.selector);
    let selector = replacement(&bus.members, old, checked, encode_text)?;
    let mut objects = archive
        .objects
        .iter()
        .map(|object| Object {
            kind: object.kind,
            records: object.records.clone(),
        })
        .collect::<Vec<_>>();
    let record = objects
        .iter_mut()
        .find(|o| o.kind.id() == Some(curve))
        .and_then(|o| o.records.first_mut())
        .filter(|r| r.tag == DIGITAL_CURVE)
        .ok_or_else(|| invalid("Missing TDR digital curve record."))?;
    let (revision, payload) = rewrite(*record, numbers, &selector)?;
    record.revision = revision;
    record.payload = &payload;
    encode(&Archive {
        header: archive.header,
        container_revision: archive.container_revision,
        objects,
    })
}

fn replacement(
    members: &[String],
    old: &[u8],
    checked: &[bool],
    encode_text: impl Fn(&str) -> io::Result<Vec<u8>>,
) -> io::Result<Vec<u8>> {
    if checked.len() != members.len() {
        return Err(invalid("The TDR bus checklist must include every member."));
    }
    let mut pending = BTreeSet::new();
    if !old.is_empty() {
        for name in old.strip_suffix(b",").unwrap_or(old).split(|b| *b == b',') {
            if name.is_empty() || !pending.insert(name) {
                return Err(selector_error());
            }
        }
    }
    let mut selector = Vec::new();
    let mut changed = false;
    for (name, &selected) in members.iter().zip(checked) {
        if pending.is_empty() && !selected {
            continue;
        }
        let bytes = match encode_text(name) {
            Ok(bytes) => bytes,
            Err(_) if !selected => continue,
            Err(error) => return Err(error),
        };
        if bytes.is_empty() || bytes.contains(&b',') || bytes.contains(&0) {
            return Err(invalid("Invalid encoded TDR bus member name."));
        }
        changed |= pending.remove(bytes.as_slice()) != selected;
        if selected {
            selector.extend(bytes);
            selector.push(b',');
        }
    }
    if !pending.is_empty() {
        return Err(selector_error());
    }
    Ok(if changed { selector } else { old.to_vec() })
}

// FUN_01AB95E0 and FUN_01AB9A40 read/write settings after the two axis
// references. Revisions after 0x20 have further data following the filter.
fn rewrite(record: Record<'_>, numbers: u8, selector: &[u8]) -> io::Result<(u16, Vec<u8>)> {
    let mut payload = record.payload.to_vec();
    if record.revision == 0x10 {
        if payload.len() != 40 {
            return Err(invalid("Unexpected legacy TDR bus curve data."));
        }
        payload.push(numbers);
        payload.extend(short_text(selector)?);
        return Ok((0x20, payload));
    }
    let mut end = 41;
    let original = obss::read_string_bytes(record.payload, &mut end).map_err(invalid)?;
    payload[40] = numbers;
    if original != selector {
        payload.splice(41..end, short_text(selector)?);
    }
    Ok((record.revision, payload))
}
