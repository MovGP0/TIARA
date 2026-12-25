//! Circuit-owned fields of the native F282 frequency-analysis setup record.

use super::{AcDiagram, Document, NativeRecord, Sheet, ac_views, saved_analysis_record};

pub(super) const TAG: u16 = 0xf282;
const CURRENT_REVISION: u16 = 0x15;

/// Frequency range, total sample count, and spacing stored by the native circuit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AcTransferSetup {
    pub start: f64,
    pub stop: f64,
    pub points: u16,
    pub logarithmic: bool,
}

impl Default for AcTransferSetup {
    fn default() -> Self {
        Self {
            start: 10.0,
            stop: 1e6,
            points: 100,
            logarithmic: true,
        }
    }
}

impl AcTransferSetup {
    /// Validates values representable by the native AC Transfer dialog.
    /// # Errors
    /// Names missing points and invalid or unsupported frequency bounds.
    pub fn validate(self) -> Result<(), String> {
        if self.points == 0 {
            return Err(
                "The native AC Transfer Number of points must be greater than zero.".into(),
            );
        }
        if !self.start.is_finite() || self.start <= 0.0 {
            return Err(
                "The native AC Transfer Start frequency must be finite and greater than zero."
                    .into(),
            );
        }
        if !self.stop.is_finite() || self.stop <= self.start || self.stop > 1e50 {
            return Err("The native AC Transfer End frequency must be greater than Start frequency and at most 1e50 Hz.".into());
        }
        Ok(())
    }
}

/// Reads the native circuit or macro's saved AC transfer sweep.
/// # Errors
/// Reports an unavailable native source or an invalid saved setup.
pub fn ac_transfer_setup(document: &Document) -> Result<Option<AcTransferSetup>, String> {
    saved_analysis_record(document, TAG, "AC Transfer")?
        .map(read)
        .transpose()
}

/// A checked AC setup edit that can be applied after successful analysis.
#[derive(Debug)]
pub struct AcTransferSetupEdit(Vec<NativeRecord>);

impl AcTransferSetupEdit {
    /// Applies this change after the caller has confirmed that the source is current.
    pub fn apply(&self, sheet: &mut Sheet) {
        sheet.set_native_analysis_records(self.0.iter().cloned());
    }
}

/// Prepares a native AC transfer edit without changing the circuit.
/// # Errors
/// Reports unrepresentable values and saved records that cannot be changed safely.
pub fn prepare_ac_transfer_setup(
    document: &Document,
    setup: AcTransferSetup,
    diagrams: &[AcDiagram],
) -> Result<Option<AcTransferSetupEdit>, String> {
    let records: Vec<_> = prepare_sweep(document, setup)?
        .into_iter()
        .chain(ac_views::prepare_diagrams(document, diagrams)?)
        .collect();
    Ok((!records.is_empty()).then_some(AcTransferSetupEdit(records)))
}

fn prepare_sweep(
    document: &Document,
    setup: AcTransferSetup,
) -> Result<Option<NativeRecord>, String> {
    setup.validate()?;
    let original = saved_analysis_record(document, TAG, "AC Transfer")?;
    let mut record = if let Some(record) = original {
        if read(record)? == setup {
            return Ok(None);
        }
        if !setup.logarithmic && layout(record)?.spacing.is_none() {
            upgrade(record)
        } else {
            record.clone()
        }
    } else if setup == AcTransferSetup::default() {
        return Ok(None);
    } else {
        default_record()
    };
    let layout = layout(&record)?;
    record.data[..2].copy_from_slice(&setup.points.to_le_bytes());
    record.data[layout.start..layout.start + 8].copy_from_slice(&setup.start.to_le_bytes());
    record.data[layout.stop..layout.stop + 8].copy_from_slice(&setup.stop.to_le_bytes());
    if let Some(index) = layout.spacing {
        record.data[index] = u8::from(setup.logarithmic);
    }
    Ok(Some(record))
}

struct Layout {
    start: usize,
    stop: usize,
    spacing: Option<usize>,
}

fn layout(record: &NativeRecord) -> Result<Layout, String> {
    // FUN_014a96d0 overlays the older layouts on the initialized options.
    let (size, start, stop, spacing) = match record.version {
        0x10 => (26, 2, 10, None),
        0x11 => (44, 4, 20, None),
        0x12 => (63, 6, 30, None),
        0x13 => (64, 6, 30, Some(63)),
        0x14 => (83, 8, 40, Some(81)),
        CURRENT_REVISION => (91, 8, 40, Some(89)),
        revision => {
            return Err(format!(
                "Unsupported native AC Transfer setup revision 0x{revision:04X}."
            ));
        }
    };
    if record.data.len() != size {
        return Err(format!(
            "Invalid native AC Transfer setup length for revision 0x{:04X}.",
            record.version
        ));
    }
    Ok(Layout {
        start,
        stop,
        spacing,
    })
}

fn read(record: &NativeRecord) -> Result<AcTransferSetup, String> {
    let layout = layout(record)?;
    let data = &record.data;
    let frequency = |offset| {
        data.get(offset..offset + 8)
            .and_then(|bytes| bytes.try_into().ok())
            .map(f64::from_le_bytes)
            .ok_or("The native AC Transfer frequency is missing.")
    };
    let logarithmic = match layout.spacing.map_or(1, |index| data[index]) {
        0 => false,
        1 => true,
        value => return Err(format!("Unsupported saved AC Transfer spacing {value}.")),
    };
    let setup = AcTransferSetup {
        start: frequency(layout.start)?,
        stop: frequency(layout.stop)?,
        points: u16::from_le_bytes([data[0], data[1]]),
        logarithmic,
    };
    setup.validate()?;
    Ok(setup)
}

fn default_record() -> NativeRecord {
    // The full stock v16 setup is shared by the default sweep and its
    // sibling frequency analyses, as saved in 4011 Oscillator.TSC.
    let mut data = Vec::with_capacity(91);
    for count in [100_u16; 4] {
        data.extend(count.to_le_bytes());
    }
    for value in [10.0_f64, 1.0, 1e6, 0.0, 1e6, 1e6, 1e9, 0.001, 1000.0, 1.0] {
        data.extend(value.to_le_bytes());
    }
    data.extend([1, 1, 1]);
    NativeRecord {
        tag: TAG,
        version: CURRENT_REVISION,
        data,
    }
}

fn upgrade(legacy: &NativeRecord) -> NativeRecord {
    if legacy.version == 0x12 {
        let mut record = legacy.clone();
        record.version = 0x13;
        record.data.push(1);
        return record;
    }
    // The reader assigns each saved span to the corresponding initialized
    // option. Carry those exact bytes across when a spacing field is needed.
    let spans: &[(usize, usize, usize)] = if legacy.version == 0x10 {
        &[(0, 0, 2), (2, 8, 8), (10, 40, 8), (18, 72, 8)]
    } else {
        &[(0, 0, 4), (4, 8, 16), (20, 40, 16), (36, 72, 8)]
    };
    let mut current = default_record();
    for &(from, to, length) in spans {
        current.data[to..to + length].copy_from_slice(&legacy.data[from..from + length]);
    }
    current
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schematic_file::{checked, decode, decode_container, encode_container};

    const BODE: &[AcDiagram] = &[AcDiagram::Bode];

    fn example(name: &str) -> Vec<u8> {
        std::fs::read(
            std::path::Path::new(env!("TIARA_TEST_FIXTURES"))
                .to_path_buf()
                .join(name),
        )
        .unwrap()
    }

    #[test]
    fn reads_distinct_sweeps_from_fixture_circuits() {
        for (name, points, start, stop) in [
            ("analog/rlc.tsc", 40, 10_000.0, 1_000_000.0),
            ("analog/rc.tsc", 20, 1.0, 10_000.0),
            ("analog/tap.tsc", 20, 100.0, 1_000_000.0),
        ] {
            let source = example(name);
            let document = decode(&source).unwrap();
            assert_eq!(
                ac_transfer_setup(&document),
                Ok(Some(AcTransferSetup {
                    start,
                    stop,
                    points,
                    logarithmic: true
                })),
                "{name}"
            );
            assert_eq!(checked::encode(&document).unwrap().0, source);
        }
    }

    #[test]
    fn replaces_only_the_four_owned_fields_in_the_saved_record() {
        let source = example("analog/rc.tsc");
        let document = decode(&source).unwrap();
        let expected = AcTransferSetup {
            start: 17.0,
            stop: 55_000.0,
            points: 151,
            logarithmic: false,
        };
        let edit = prepare_ac_transfer_setup(&document, expected, BODE)
            .unwrap()
            .unwrap();
        let mut sheet = Sheet::holding(document);
        edit.apply(&mut sheet);
        let (encoded, _) = checked::encode(sheet.document()).unwrap();
        let reopened = decode(&encoded).unwrap();
        assert_eq!(ac_transfer_setup(&reopened), Ok(Some(expected)));
        assert!(
            prepare_ac_transfer_setup(&reopened, expected, BODE)
                .unwrap()
                .is_none()
        );

        let mut original = decode_container(&source).unwrap();
        let data = &mut original
            .records
            .iter_mut()
            .find(|r| r.tag == TAG)
            .unwrap()
            .data;
        data[0..2].copy_from_slice(&151_u16.to_le_bytes());
        data[8..16].copy_from_slice(&17.0_f64.to_le_bytes());
        data[40..48].copy_from_slice(&55_000.0_f64.to_le_bytes());
        data[89] = 0;
        assert_eq!(
            decode_container(&encoded).unwrap().records,
            original.records
        );
    }

    #[test]
    fn upgrades_legacy_spacing_and_preserves_its_saved_neighbor_fields() {
        let source = example("analog/legacy.tsc");
        let original = decode_container(&source).unwrap();
        let legacy = original.records.iter().find(|r| r.tag == TAG).unwrap();
        assert_eq!(legacy.version, 0x12);
        let document = decode(&source).unwrap();
        let mut setup = ac_transfer_setup(&document).unwrap().unwrap();
        assert!(setup.logarithmic);
        setup.logarithmic = false;
        let edit = prepare_ac_transfer_setup(&document, setup, BODE)
            .unwrap()
            .unwrap();
        let record = &edit.0[0];
        assert_eq!(read(record), Ok(setup));
        assert_eq!(record.version, 0x13);
        assert_eq!(&record.data[..63], &legacy.data);
        assert_eq!(record.data[63], 0);
    }

    #[test]
    fn supports_absence_and_refuses_ambiguous_or_malformed_saved_sweeps() {
        let mut container = decode_container(&example("analog/rc.tsc")).unwrap();
        let index = container.records.iter().position(|r| r.tag == TAG).unwrap();
        let mut record = container.records.remove(index);
        let native = |container: &super::super::NativeContainer| {
            decode(&encode_container(container).unwrap()).unwrap()
        };
        let document = native(&container);
        assert_eq!(ac_transfer_setup(&document), Ok(None));
        assert!(
            prepare_ac_transfer_setup(&document, AcTransferSetup::default(), BODE)
                .unwrap()
                .is_none()
        );
        let setup = AcTransferSetup {
            points: 9,
            ..AcTransferSetup::default()
        };
        let mut sheet = Sheet::holding(document);
        prepare_ac_transfer_setup(sheet.document(), setup, BODE)
            .unwrap()
            .unwrap()
            .apply(&mut sheet);
        let (encoded, _) = checked::encode(sheet.document()).unwrap();
        assert_eq!(
            ac_transfer_setup(&decode(&encoded).unwrap()),
            Ok(Some(setup))
        );

        record.data[89] = 3;
        container.records.insert(index, record.clone());
        let document = native(&container);
        assert!(
            ac_transfer_setup(&document)
                .unwrap_err()
                .contains("spacing 3")
        );
        assert!(prepare_ac_transfer_setup(&document, setup, BODE).is_err());
        container.records.insert(index, record);
        assert!(
            ac_transfer_setup(&native(&container))
                .unwrap_err()
                .contains("multiple")
        );
    }
}
