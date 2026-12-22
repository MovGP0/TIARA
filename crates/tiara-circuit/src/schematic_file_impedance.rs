//! Native impedance meters store their test frequency as the first scalar.
//! Preserve the remaining meter options and the original pin orientation.

use super::properties::{NominalValue, scalar_offset};
use crate::stock_components::{IMPEDANCE_METER, OHMMETER};

const OHMMETER_TAG: u16 = 0x201 + OHMMETER;
const IMPEDANCE_TAG: u16 = 0x201 + IMPEDANCE_METER;

/// Both native registry classes use the impedance meter property layout.
#[must_use]
pub const fn is_meter(tag: u16) -> bool {
    matches!(tag, OHMMETER_TAG | IMPEDANCE_TAG)
}

pub(super) fn frequency(tag: u16, version: u16, body: &[u8]) -> Option<(usize, NominalValue<'_>)> {
    // Limit writes to layouts verified in IMPPLOT, IMPNPN and Parallel p.
    // In particular, never treat an arbitrary printable suffix as a value.
    let trailer = match (tag, version) {
        (OHMMETER_TAG | IMPEDANCE_TAG, 0x42) => 4,
        (OHMMETER_TAG, 0x46) => 6,
        _ => return None,
    };
    let offset = scalar_offset(version, body)?;
    let (scalar, _, rest) = NominalValue::read_scalar(version, &body[offset..], false)?;
    (rest.len() == trailer && scalar.number.is_finite() && scalar.number > 0.0)
        .then_some((offset, scalar))
}

#[cfg(test)]
mod tests {
    use crate::schematic_file::{
        self, NativeRecord, Sheet, checked, component_label, decode, decode_container,
    };
    use std::path::Path;

    fn example(name: &str) -> Vec<u8> {
        std::fs::read(Path::new(env!("TIARA_EXAMPLES")).to_path_buf().join(name)).unwrap()
    }

    fn meter(bytes: &[u8]) -> NativeRecord {
        decode_container(bytes)
            .unwrap()
            .records
            .into_iter()
            .find(|r| super::is_meter(r.tag))
            .unwrap()
    }

    fn body(record: &NativeRecord) -> &[u8] {
        let (_, start) = component_label(record.version, &record.data).unwrap();
        &record.data[start..]
    }

    #[test]
    fn native_meter_edits_update_the_stored_number_and_preserve_the_options() {
        for (file, offset, original, edit, hz) in [
            ("IMPNPN.TSC", 97, "1000", "50", 50_f64),
            ("IMPPLOT.TSC", 97, "1000", "200000", 200_000.0),
            ("PTC1.TSC", 97, "1000", "120", 120.0),
            ("Optoelectronics/photoresistor1.tsc", 97, "1000", "50", 50.0),
            (
                "Symbolic Analysis/Rbe bipolar.tsc",
                97,
                "1000",
                "100",
                100.0,
            ),
            ("Python/Parallel p.TSC", 106, "1k", "200k", 200_000.0),
        ] {
            let bytes = example(file);
            let record = meter(&bytes);
            let doc = decode(&bytes).unwrap();
            let part = doc
                .parts()
                .iter()
                .find(|p| p.kind == "ImpedanceMeter")
                .unwrap();
            let id = part.id;
            let label = part.label.clone();
            assert_eq!(part.value, original, "{file}");
            assert_eq!(schematic_file::encode(&doc).unwrap(), bytes);
            let mut sheet = Sheet::holding(doc);
            assert!(sheet.set_properties(id, "Meter 2".into(), original.into()));
            let renamed = checked::encode(sheet.document()).unwrap().0;
            assert_eq!(body(&meter(&renamed)), body(&record));
            sheet.undo();
            for name in [label.as_str(), "Renamed meter"] {
                assert!(sheet.set_properties(id, name.into(), edit.into()));
                let edited = checked::encode(sheet.document()).unwrap().0;
                let saved = meter(&edited);
                assert_eq!(component_label(saved.version, &saved.data).unwrap().0, name);
                // Build the expected record independently of the scalar parser.
                let mut expected = body(&record).to_vec();
                expected[offset..offset + 8].copy_from_slice(&hz.to_le_bytes());
                if saved.version == 0x46 {
                    let mut expression = vec![5, 0];
                    expression.extend_from_slice(b"200k\0");
                    expected.splice(offset + 8..offset + 13, expression);
                }
                assert_eq!(body(&saved), expected, "{file}");
                sheet.undo();
                assert_eq!(schematic_file::encode(sheet.document()).unwrap(), bytes);
                sheet.redo();
                assert_eq!(checked::encode(sheet.document()).unwrap().0, edited);
                sheet.undo();
            }
        }
    }

    #[test]
    fn invalid_meter_edits_never_fall_back_to_appending_text() {
        for file in ["IMPPLOT.TSC", "IMPNPN.TSC", "Python/Parallel p.TSC"] {
            let bytes = example(file);
            let record = meter(&bytes);
            let doc = decode(&bytes).unwrap();
            let id = doc
                .parts()
                .iter()
                .find(|p| p.kind == "ImpedanceMeter")
                .unwrap()
                .id;
            let mut sheet = Sheet::holding(doc);
            for invalid in ["0", "-1", "NaN", "inf", "1e9999", "bad"] {
                sheet.set_value(id, invalid);
                assert!(
                    checked::encode(sheet.document()).is_err(),
                    "{file} {invalid}"
                );
                sheet.undo();
            }
            let (_, start) = component_label(record.version, &record.data).unwrap();
            let mut damaged = record.data.clone();
            damaged.pop();
            let before = damaged.clone();
            assert!(
                schematic_file::replace_component_value(
                    record.tag,
                    record.version,
                    &mut damaged,
                    start,
                    "50",
                    |_| unreachable!()
                )
                .is_err()
            );
            assert_eq!(damaged, before);
            assert!(super::frequency(record.tag, 0x47, body(&record)).is_none());
        }
    }
}
