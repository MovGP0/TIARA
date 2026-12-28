//! Native records for newly placed stock components.

use super::{Error, encode_obss_string, properties, read_obss_string, sources, speaker};
use crate::stock_components::VOLTMETER_TAG;
use crate::stock_components::{CHARGED_CAPACITOR_TAG, ENERGY_STORING_INDUCTOR_TAG, NODESET_1_TAG};

pub(super) const VERSION: u16 = 0x47;
pub(super) const LEGACY_VERSION: u16 = 0x46;
// Preserve the nominal text limit of stock parts authored by TIARA.
pub(super) const NOMINAL_TEXT_LIMIT: usize = 16;

pub(super) const fn footprint(tag: u16) -> Option<&'static str> {
    match tag {
        VOLTMETER_TAG => Some("Vmet (VM)"),
        0x020a => Some("TIARA_RESISTOR_R"),
        0x020b | CHARGED_CAPACITOR_TAG => Some("TIARA_CAPACITOR_DEFAULTC"),
        0x020c | ENERGY_STORING_INDUCTOR_TAG => Some("TIARA_INDUCTOR_L"),
        0x020e => Some("TIARA (IS)"),
        0x020f => Some("TIARA (VS)"),
        0x0210 => Some("TIARA (IG)"),
        0x0211 => Some("TIARA (VG)"),
        NODESET_1_TAG | speaker::TAG => Some(""),
        _ => None,
    }
}

// Only the common passive classes have a known default package owner.
pub const fn passive_owner(tag: u16) -> Option<&'static str> {
    match tag {
        0x020a => Some("R"),
        0x020b => Some("C"),
        0x020c => Some("L"),
        _ => None,
    }
}

pub(super) fn is_legacy(tag: u16, version: u16, body: &[u8]) -> bool {
    // Earlier TIARA writers put a bare nominal string into the padded body
    // instead of writing a native property envelope.
    version == LEGACY_VERSION
        && owned_header_end(tag, body).is_some_and(|at| body.get(at..at + 6) == Some(&[0; 6]))
}

pub(super) fn is_owned(tag: u16, version: u16, body: &[u8]) -> bool {
    matches!(version, LEGACY_VERSION | VERSION)
        && (owned_header_end(tag, body).is_some()
            || (version == VERSION
                && body
                    .get(6..)
                    .is_some_and(|s| s.starts_with(b"\x19T_TIARA_"))
                && passive_owner(tag).is_some_and(|owner| {
                    properties::package(version, body)
                        .is_some_and(|p| p.id.component == owner && p.id.unit == 1)
                })))
}

fn owned_header_end(tag: u16, body: &[u8]) -> Option<usize> {
    if !body.get(6..)?.starts_with(b"\x19T_TIARA_") {
        return None;
    }
    let mut at = 32; // Immediately after the counted TIARA identifier.
    let name = read_obss_string(body, &mut at).ok()?;
    (Some(name.as_str()) == footprint(tag)).then_some(at)
}

// Changing Module Name (including to NOPCB) replaces the original stock
// placeholder. Retain the empty nominal convention for a verified TIARA ID
// without treating that identity alone as proof of a package owner.
pub(super) fn uses_stock_nominal(tag: u16, version: u16, body: &[u8]) -> bool {
    is_owned(tag, version, body)
        || (version == VERSION
            && footprint(tag).is_some()
            && body.get(6..32).is_some_and(|id| {
                id.starts_with(b"\x19T_TIARA_")
                    && id[9..25].iter().all(u8::is_ascii_hexdigit)
                    && id[25] == 0
            }))
}

pub(super) const fn initial_value(tag: u16, value: &str) -> &str {
    if !value.is_empty() {
        return value;
    }
    match tag {
        CHARGED_CAPACITOR_TAG => "100n",
        ENERGY_STORING_INDUCTOR_TAG => "1m",
        NODESET_1_TAG => "0",
        speaker::TAG => "8",
        _ if sources::is_source(tag) => "0",
        _ => value,
    }
}

pub(super) fn default_signal() -> Vec<u8> {
    // Both stock generators start with a unit step of amplitude 1 at time 0.
    let mut bytes = vec![sources::GeneratorSignalKind::UnitStep as u8];
    // Signal fields store all binary numbers ahead of the counted expressions.
    bytes.extend(1.0_f64.to_le_bytes());
    bytes.extend(0.0_f64.to_le_bytes());
    append_default_expression(&mut bytes, 1);
    append_default_expression(&mut bytes, 0);
    bytes
}

pub(super) fn ground_body() -> Vec<u8> {
    // FUN_017bdde0 omits Ground's caption block. FUN_01cf4ad0 opens
    // the common body with direction, mirror and two 16-bit fields.
    let mut bytes = vec![0, 0, 1, 0, 0, 0];
    bytes.extend(encode_obss_string("")); // Allocated with the other new record identities.
    bytes.extend(encode_obss_string("NOPCB (GND)"));
    append_component_metadata(&mut bytes, u8::MAX);
    // Ground has no nominal or secondary properties.
    bytes
}

pub(super) fn body(
    tag: u16,
    identity: &str,
    direction: u8,
    mirrored: bool,
    value: &str,
    evaluate: impl FnOnce(&str) -> Result<f64, String>,
    signal: Option<&[u8]>,
) -> Result<Vec<u8>, Error> {
    if value.len() > NOMINAL_TEXT_LIMIT || !value.is_ascii() || value.contains(['\0', '\r', '\n']) {
        return Err(Error::NativeWriteUnsupported);
    }
    let footprint = footprint(tag).ok_or(Error::NativeWriteUnsupported)?;
    let nodeset = tag == NODESET_1_TAG;
    let component_flags = if nodeset { 1 } else { 2 };
    let mut bytes = vec![direction, u8::from(mirrored), component_flags, 0, 0, 0];
    bytes.extend(encode_obss_string(identity));
    bytes.extend(encode_obss_string(footprint));
    // The footprint index is present even when both property-name tables are
    // empty. Use the unassigned index for the new schematic-only records.
    let model_index = if matches!(
        tag,
        NODESET_1_TAG | CHARGED_CAPACITOR_TAG | ENERGY_STORING_INDUCTOR_TAG | speaker::TAG
    ) {
        u8::MAX
    } else {
        0
    };
    append_component_metadata(&mut bytes, model_index);
    if tag == VOLTMETER_TAG {
        // Class 0x206, revision 0x47, as in Noise Filtering in Diagram Wndow.TSC.
        // The probe has a display trailer and no editable nominal property.
        if !value.is_empty() {
            return Err(Error::NativeWriteUnsupported);
        }
        bytes.extend([1, 1, 0, 0, 0, 0]);
        return Ok(bytes);
    }
    bytes.push(1); // Nominal property state.
    if value.is_empty() {
        // Preserve an intentionally unvalued draft using an explicit empty expression.
        bytes.extend(properties::EMPTY_EXPRESSION_FIELD);
    } else {
        let nominal = bytes.len();
        append_number(&mut bytes, 0, None);
        properties::replace(VERSION, &mut bytes, nominal, value, evaluate).map_err(value_error)?;
    }
    if sources::is_source(tag) {
        append_source(&mut bytes, tag, signal);
    } else if tag == speaker::TAG {
        bytes.extend([0, 0]); // I/O property state, no audio output.
    } else if !nodeset {
        append_passive(&mut bytes, tag);
    }
    Ok(bytes)
}

pub(super) fn append_component_metadata(bytes: &mut Vec<u8>, model_index: u8) {
    // FUN_01cf7770 reads flags, two empty name tables and optional metadata.
    bytes.extend([0, 0, 0xff, 0xff, 0, 0]);
    bytes.extend(0_u16.to_le_bytes()); // First property-index list.
    bytes.extend(0_u32.to_le_bytes());
    bytes.push(0);
    bytes.extend(1_u32.to_le_bytes());
    bytes.push(model_index);
    bytes.extend(0_u32.to_le_bytes());
    bytes.extend([0; 21]);
    bytes.extend(encode_obss_string(""));
    bytes.extend(0_u32.to_le_bytes());
    bytes.extend(0_u16.to_le_bytes()); // Extended property-index list.
    bytes.extend(encode_obss_string(""));
    bytes.extend([0, 0]); // Reserved field and active component flag.
    bytes.extend(0_u32.to_le_bytes()); // Empty UTF-16 metadata.
}

pub(super) fn value_error(error: Error) -> Error {
    match error {
        Error::NativeValueExpression(_) => Error::NativeWriteUnsupported,
        error => error,
    }
}

pub(super) fn append_number(bytes: &mut Vec<u8>, number: u8, option: Option<u8>) {
    bytes.extend(f64::from(number).to_le_bytes());
    bytes.extend(option);
    append_default_expression(bytes, number);
}

fn append_default_expression(bytes: &mut Vec<u8>, number: u8) {
    // TINA evaluates the persisted expression even for stock secondary properties.
    let text = number.to_string();
    let length = u16::try_from(text.len() + 1).unwrap_or_default();
    bytes.extend(length.to_le_bytes());
    bytes.extend(text.bytes());
    bytes.push(0);
}

fn append_passive(bytes: &mut Vec<u8>, tag: u16) {
    bytes.extend(0_f32.to_le_bytes()); // Nominal tolerance percentage.
    bytes.push(0); // Default distribution.
    match tag {
        CHARGED_CAPACITOR_TAG | ENERGY_STORING_INDUCTOR_TAG => {
            append_passive_field(bytes, 0, Some(0)); // Initial voltage or current.
            bytes.extend([0, 0]); // Fault state and mode.
            return;
        }
        0x020a => append_passive_field(bytes, 1, None), // Maximum power.
        0x020b => {
            append_passive_field(bytes, 0, Some(1)); // Infinite parallel resistance.
            append_passive_field(bytes, 0, Some(0)); // Initial voltage.
        }
        0x020c => {
            append_passive_field(bytes, 0, None); // Series resistance.
            append_passive_field(bytes, 0, Some(0)); // Initial current.
        }
        _ => unreachable!("only supported passive tags have stock property records"),
    }
    bytes.extend([0, 0]); // Temperature mode.
    let coefficients = if tag == 0x020a { 4 } else { 3 };
    for _ in 0..coefficients {
        append_passive_field(bytes, 0, None);
    }
    append_passive_field(bytes, 100, None);
    if tag != 0x020a {
        append_passive_field(bytes, if tag == 0x020b { 1 } else { 10 }, None);
    }
    bytes.extend([0, 0]); // Fault state and mode.
}

fn append_passive_field(bytes: &mut Vec<u8>, number: u8, option: Option<u8>) {
    bytes.push(0);
    append_number(bytes, number, option);
}

fn append_source(bytes: &mut Vec<u8>, tag: u16, signal: Option<&[u8]>) {
    let generator = sources::is_generator(tag);
    if generator {
        bytes.push(0); // Signal property state.
        if let Some(signal) = signal {
            bytes.extend_from_slice(signal);
        } else {
            bytes.extend(default_signal());
        }
    }
    bytes.push(0); // Internal resistance property state.
    let current_source = matches!(tag, 0x020e | 0x0210);
    append_number(bytes, 0, current_source.then_some(1));
    bytes.extend([0, 0]); // Input mode.
    if generator {
        bytes.extend([0, 0]); // Display signal setting.
    }
    bytes.extend([0, 0]); // Fault state and mode.
}
