//! Analysis parameter records and native analysis preflight.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use tiara_format_analysis_parameters as prm;

use super::{
    EMBEDDED_CIRCUIT_TAG, Error, FIRST_ANALYSIS_TAG, FIRST_COMPONENT_TAG, NativeRecord,
    decode_component, header, latin1, read_u16, read_u32,
};

const TEXT_TAG: u16 = 0x0106;
pub(super) const SPICE_COMMAND_NOTE: u8 = 4;
pub(super) const ANALYSIS_MODE_TAG: u16 = 0xf280;
pub(super) const ANALYSIS_PARAMETERS_TAG: u16 = prm::TAG;
pub(super) const DESIGN_PARAMETERS_TAG: u16 = 0xf401;
const VARIATIONS: &str =
    "Saved native circuit variations are not supported for a DC operating point.";

pub const NATIVE_CONFIGURATION_SIZE: usize = prm::CONFIGURATION_SIZE;
const MAX_TIMESTEP_OFFSET: usize = 22 * 8;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NativeAnalysisParameterRecord {
    #[serde(
        serialize_with = "serialize_configuration",
        deserialize_with = "deserialize_configuration"
    )]
    pub configuration: [u8; NATIVE_CONFIGURATION_SIZE],
    pub comment: String,
}

fn serialize_configuration<S: Serializer>(
    configuration: &[u8; NATIVE_CONFIGURATION_SIZE],
    serializer: S,
) -> Result<S::Ok, S::Error> {
    configuration.as_slice().serialize(serializer)
}

fn deserialize_configuration<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<[u8; NATIVE_CONFIGURATION_SIZE], D::Error> {
    Vec::<u8>::deserialize(deserializer)?
        .try_into()
        .map_err(|bytes: Vec<u8>| {
            serde::de::Error::invalid_length(bytes.len(), &"400 analysis parameter bytes")
        })
}

impl NativeAnalysisParameterRecord {
    pub(crate) fn shunt_conductance(&self) -> f64 {
        numerical_value(&self.configuration, 29 * 8).unwrap_or_default()
    }

    pub(crate) fn transient_max_step(&self) -> Option<f64> {
        numerical_value(&self.configuration, MAX_TIMESTEP_OFFSET)
    }
}

impl Default for NativeAnalysisParameterRecord {
    fn default() -> Self {
        Self {
            configuration: [0; NATIVE_CONFIGURATION_SIZE],
            comment: String::new(),
        }
    }
}

#[derive(Debug, Default)]
pub struct Settings {
    pub shunt_conductance: f64,
    pub transient_max_step: Option<f64>,
}

#[cfg(test)]
pub(super) fn read_settings(records: &[NativeRecord]) -> Result<Settings, String> {
    read_run_settings(records, false)
}

pub(super) fn read_run_settings<'a>(
    records: impl IntoIterator<Item = &'a NativeRecord>,
    allow_parameter_steps: bool,
) -> Result<Settings, String> {
    let mut numerical = None;
    for record in records {
        match record.tag {
            EMBEDDED_CIRCUIT_TAG => validate_header(record)?,
            TEXT_TAG => validate_text(record)?,
            ANALYSIS_MODE_TAG => {
                let mode = analysis_mode(record)?;
                if mode != 2 || !allow_parameter_steps {
                    validate_single_mode(mode)?;
                }
            }
            ANALYSIS_PARAMETERS_TAG => {
                if numerical.is_some() {
                    return Err(
                        "The circuit contains multiple native analysis parameter records.".into(),
                    );
                }
                numerical = Some(read_numerical_parameters(record)?);
            }
            DESIGN_PARAMETERS_TAG => {
                validate_design_parameters(record)?;
            }
            tag if (FIRST_COMPONENT_TAG..FIRST_ANALYSIS_TAG).contains(&tag)
                && decode_component(tag, record.version, &record.data).is_none() =>
            {
                return Err(Error::UnsupportedComponentHeader(tag, record.version).to_string());
            }
            _ => {}
        }
    }
    Ok(numerical.unwrap_or_default())
}

fn validate_text(record: &NativeRecord) -> Result<(), String> {
    // FUN_0149d770's pre-0x101 path has no SPICE command subtype.
    if record.version < 0x101 {
        return Ok(());
    }
    if record.version > 0x102 {
        return Err(unsupported_revision(record, "schematic text"));
    }
    let invalid = || malformed(record, "schematic text");
    let revision = read_u16(&record.data, 4).ok_or_else(invalid)?;
    // FUN_01a61410 only recognizes interpreter and global-parameter markers
    // in the legacy layouts. The subtype byte appears after revision 0x50.
    if revision <= 0x50 {
        return Ok(());
    }
    if revision > 0x70 {
        return Err(format!(
            "Unsupported native text layout revision 0x{revision:04X}."
        ));
    }
    // After position, layout and font attributes come the UTF-16 paragraphs.
    // Each paragraph also stores a four-byte formatting index.
    let (paragraphs, mut data) = record
        .data
        .get(49..)
        .and_then(short_string)
        .and_then(|(_, data)| data.get(12..))
        .and_then(count)
        .ok_or_else(invalid)?;
    for _ in 0..paragraphs {
        data = after_counted_text(data, 2)
            .and_then(|data| data.get(4..))
            .ok_or_else(invalid)?;
    }
    let (&subtype, font) = data.split_first().ok_or_else(invalid)?;
    short_string(font).ok_or_else(invalid)?;
    if subtype == SPICE_COMMAND_NOTE && paragraphs != 0 {
        return Err("The circuit contains a saved SPICE command note. Review it in the SPICE Command Editor and choose Execute.".into());
    }
    Ok(())
}

fn configuration_payload(record: &NativeRecord) -> Result<(&[u8], &[u8]), String> {
    if prm::configuration_size(record.version).is_none() {
        return Err(unsupported_revision(record, "analysis parameters"));
    }
    prm::split_payload(record.version, &record.data)
        .map_err(|_| malformed(record, "analysis parameters"))
}

pub(super) fn configuration(
    record: Option<&NativeRecord>,
    defaults: &NativeAnalysisParameterRecord,
) -> Result<NativeAnalysisParameterRecord, String> {
    let Some(record) = record else {
        return Ok(defaults.clone());
    };
    let (data, comment) = configuration_payload(record)?;
    let mut configuration = defaults.configuration;
    // The pre-0x15 readers copy several spans to non-contiguous destinations.
    let spans: &[(usize, usize, usize)] = match record.version {
        0x10 => &[(0, 0, 8), (0x50, 0x80, 0x28), (0x78, 0xb8, 0x28)],
        0x11 => &[(0, 0, 8), (0x58, 0x80, 0x28), (0x80, 0xb8, 0x28)],
        0x12 => &[(0, 0, 8), (0x70, 0x80, 0x28), (0x98, 0xb8, 0x28)],
        0x13 => &[(0, 0, 8), (0x10, 0x18, 0x90), (0xa0, 0xb8, 0x28)],
        0x14 => &[(0, 0, 0xa8), (0xa8, 0xb8, 0x28)],
        0x15..=0x17 => &[(0, 0, 0xe0)],
        _ => &[(0, 0, data.len())],
    };
    for &(source, destination, length) in spans {
        configuration[destination..destination + length]
            .copy_from_slice(&data[source..source + length]);
    }
    if record.version < 0x17 {
        for offset in [0xa0, 0xe0] {
            configuration[offset..offset + 8]
                .copy_from_slice(&defaults.configuration[offset..offset + 8]);
        }
        if record.version < 0x16 {
            configuration[0x98..0xa0].copy_from_slice(&defaults.configuration[0x98..0xa0]);
        }
    }
    if (0x16..0x21).contains(&record.version)
        && numerical_value(&configuration, 0x100).unwrap_or_default() != 0.0
    {
        let value = numerical_value(&configuration, 0x98).unwrap_or_default();
        configuration[0x98..0xa0].copy_from_slice(&(2.0 * value).round_ties_even().to_le_bytes());
    }
    if record.version < 0x1a {
        configuration[0xf8..0x108].fill(0);
    }
    if record.version < 0x22 {
        let source_step = numerical_value(&configuration, 0x60).unwrap_or_default();
        if (source_step * 10000.0).round_ties_even().to_bits() == 1.0_f64.to_bits() {
            configuration[0x60..0x68].copy_from_slice(&0x3e11_2e0b_e826_d695_u64.to_le_bytes());
        }
    }
    // FUN_014ab7b0 always resets table smoothing, even for full-width
    // 0x23/0x24 payloads. The adjacent two fields only reset if invalid.
    for offset in [0x150, 0x158, 0x160] {
        if offset == 0x150 || numerical_value(&configuration, offset).unwrap_or_default() <= 0.0 {
            configuration[offset..offset + 8]
                .copy_from_slice(&defaults.configuration[offset..offset + 8]);
        }
    }
    let comment = if record.version == 0x24 {
        let units: Vec<_> = comment
            .as_chunks::<2>()
            .0
            .iter()
            .map(|unit| u16::from_le_bytes([unit[0], unit[1]]))
            .collect();
        String::from_utf16(&units).map_err(|_| malformed(record, "analysis parameter comment"))?
    } else {
        latin1(comment)
    };
    Ok(NativeAnalysisParameterRecord {
        configuration,
        comment,
    })
}

pub(super) fn encode_configuration(
    parameters: &NativeAnalysisParameterRecord,
    defaults: &NativeAnalysisParameterRecord,
) -> Result<NativeRecord, String> {
    // FUN_014a3f70 writes 50 binary64 slots followed by a counted UTF-16 comment.
    let payload = prm::Parameters {
        revision: 0x24,
        configuration: parameters.configuration.to_vec(),
        comment: parameters.comment.clone(),
    };
    let record = NativeRecord {
        tag: ANALYSIS_PARAMETERS_TAG,
        version: payload.revision,
        data: prm::encode_payload(&payload, &prm::AsciiText)
            .map_err(|_| "The Analysis Parameters description is too long.")?,
    };
    if parameters.configuration[0x150..0x158] != defaults.configuration[0x150..0x158] {
        return Err("Native circuits reset Table smoothing on reopen. Restore the default or save your value in a text preset.".into());
    }
    if configuration(Some(&record), defaults)?.configuration != parameters.configuration {
        return Err("The native record would reset one or more Analysis Parameters on reopen. Check Table smoothing, TR minimum PWL time step, and Harmonic balance initial guess mode.".into());
    }
    Ok(record)
}

pub(super) fn ambient(record: &NativeRecord) -> Result<f64, String> {
    let (data, _) = configuration_payload(record)?;
    let celsius =
        numerical_value(data, 0).ok_or_else(|| malformed(record, "analysis parameters"))?;
    if !celsius.is_finite() || celsius <= -273.15 {
        return Err(format!(
            "Saved Temperature of environment ({celsius} °C) must be finite and above absolute zero."
        ));
    }
    Ok(celsius)
}

fn read_numerical_parameters(record: &NativeRecord) -> Result<Settings, String> {
    ambient(record)?;
    let (data, _) = configuration_payload(record)?;
    let invalid = || malformed(record, "analysis parameters");
    // The parameter grid at FUN_01152760 and FUN_01153160 uses consecutive
    // binary64 slots. The older overlays do not store shunt or initial
    // conditions until those slots appear in the saved prefix.
    let gmin_offset = match record.version {
        0x10..=0x12 => None,
        0x13 => Some(32),
        _ => Some(5 * 8),
    };
    if let Some(offset) = gmin_offset {
        let gmin = numerical_value(data, offset).ok_or_else(invalid)?;
        // GMIN is a conductance across pn junctions. The supported native
        // linear models contain no junction to which it applies.
        if !gmin.is_finite() || gmin < 0.0 {
            return Err(format!("Saved GMIN is not a valid conductance ({gmin} S)."));
        }
    }
    let shunt_conductance = numerical_value(data, 29 * 8).unwrap_or_default();
    if !shunt_conductance.is_finite() || shunt_conductance < 0.0 {
        return Err(format!(
            "Saved Shunt conductance is not valid ({shunt_conductance} S)."
        ));
    }
    let use_initial_conditions = numerical_value(data, 40 * 8).unwrap_or_default();
    if use_initial_conditions != 0.0 {
        return Err(
            "Saved Operating point with initial conditions is not supported for native DC.".into(),
        );
    }
    // At 0x14 and earlier FUN_014ab7b0 leaves this slot at its default.
    // The byte at the same offset in those records belongs to another slot.
    let transient_max_step = if record.version >= 0x15 {
        Some(numerical_value(data, MAX_TIMESTEP_OFFSET).ok_or_else(invalid)?)
    } else {
        None
    };
    Ok(Settings {
        shunt_conductance,
        transient_max_step,
    })
}

fn numerical_value(data: &[u8], offset: usize) -> Option<f64> {
    Some(f64::from_le_bytes(
        data.get(offset..offset + 8)?.try_into().ok()?,
    ))
}

pub(super) fn analysis_mode(record: &NativeRecord) -> Result<u8, String> {
    // FUN_014a8730 loads the mode from the first byte in these revisions.
    // Earlier revisions use two fields and different mode numbers.
    let length = match record.version {
        0x11 => 18,
        0x12 => 34,
        0x13 => 35,
        0x14 => 38,
        0x15 => 44,
        0x16 => 45,
        0x17 => 53,
        0x18 => 56,
        0x19 => 57,
        _ => return Err(unsupported_revision(record, "analysis mode")),
    };
    if record.data.len() != length {
        return Err(malformed(record, "analysis mode"));
    }
    Ok(record.data[0])
}

fn validate_single_mode(mode: u8) -> Result<(), String> {
    // The native reader also normalizes the obsolete mode 5 to Single.
    let meaning = match mode {
        0 | 5 => return Ok(()),
        1 => "Temperature stepping",
        2 => "Parameter stepping",
        3 => "Worst Case",
        4 => "Monte Carlo",
        other => {
            return Err(format!(
                "Saved native analysis mode {other} is not supported."
            ));
        }
    };
    Err(format!(
        "Saved native analysis mode {meaning} requires a multiple-case analysis."
    ))
}

pub(super) fn validate_header(record: &NativeRecord) -> Result<(), String> {
    if header::has_multiple_variations(record) {
        return Err(VARIATIONS.into());
    }
    let header = header::read(record)?;
    if header.variations {
        return Err(VARIATIONS.into());
    }
    Ok(())
}

/// Checks the Design Tool data and reports whether it contains any list entries.
/// Design procedures run on the Design Tool's explicit Run action. Ordinary
/// analysis reads the circuit values and global assignments already saved by it.
pub(super) fn validate_design_parameters(record: &NativeRecord) -> Result<bool, String> {
    if !(0x10..=0x15).contains(&record.version) {
        return Err(unsupported_revision(record, "design parameters"));
    }
    // FUN_014749d0 reads two lists, a versioned title and an optional third
    // list. The v16 manual's Design Tool example identifies the first two
    // lists as its procedure/output and its input values with limits.
    let invalid = || malformed(record, "design parameters");
    let wide = record.version >= 0x15;
    let (procedure, remaining) = design_list(&record.data, wide).ok_or_else(invalid)?;
    let (inputs, mut remaining) = design_list(remaining, wide).ok_or_else(invalid)?;
    let mut has_entries = procedure || inputs;
    remaining = match record.version {
        0x10 => remaining,
        0x11 | 0x12 => short_string(remaining).ok_or_else(invalid)?.1,
        _ => after_counted_text(remaining, 2).ok_or_else(invalid)?,
    };
    if record.version >= 0x12 {
        remaining = remaining.get(1..).ok_or_else(invalid)?;
    }
    if record.version >= 0x14 {
        let (additional, tail) = design_list(remaining, true).ok_or_else(invalid)?;
        has_entries |= additional;
        remaining = tail;
    }
    if record.version >= 0x15 {
        remaining = after_counted_text(remaining, 2).ok_or_else(invalid)?;
    }
    if !remaining.is_empty() {
        return Err(invalid());
    }
    Ok(has_entries)
}

fn design_list(data: &[u8], wide: bool) -> Option<(bool, &[u8])> {
    let (entries, mut remaining) = count(data)?;
    for _ in 0..entries {
        remaining = if wide {
            after_counted_text(remaining, 2)?
        } else {
            short_string(remaining)?.1
        };
        // FUN_01d32040 and FUN_01d32430 both read a signed object index.
        remaining = remaining.get(4..)?;
    }
    Some((entries != 0, remaining))
}

fn count(data: &[u8]) -> Option<(usize, &[u8])> {
    let count = usize::try_from(read_u32(data, 0)?).ok()?;
    Some((count, data.get(4..)?))
}

fn short_string(data: &[u8]) -> Option<(&[u8], &[u8])> {
    let (length, rest) = data.split_first()?;
    let (text, rest) = rest.split_at_checked(usize::from(*length))?;
    Some((text.strip_suffix(&[0])?, rest))
}

fn after_counted_text(data: &[u8], bytes_per_unit: usize) -> Option<&[u8]> {
    let (units, remaining) = count(data)?;
    remaining.get(units.checked_mul(bytes_per_unit)?..)
}

fn unsupported_revision(record: &NativeRecord, name: &str) -> String {
    format!(
        "Unsupported native {name} revision 0x{:04X}.",
        record.version
    )
}

fn malformed(record: &NativeRecord, name: &str) -> String {
    format!("Incomplete native {name} record 0x{:04X}.", record.tag)
}
