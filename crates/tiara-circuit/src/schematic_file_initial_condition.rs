//! The scalar voltage of a native single-node startup condition or hint.

use super::properties::{NominalValue, SavedScalar, scalar_offset};
use crate::global_parameters::Bindings;
use crate::stock_components::{INITIAL_CONDITION_1_TAG, NODESET_1_TAG};

const LAYOUT: &str = "its native startup voltage property layout is incomplete or unsupported";

pub(super) const fn is_single_node_voltage(tag: u16) -> bool {
    matches!(tag, INITIAL_CONDITION_1_TAG | NODESET_1_TAG)
}

pub(super) fn nominal_offset(tag: u16, version: u16, body: &[u8]) -> Option<usize> {
    let first = match tag {
        INITIAL_CONDITION_1_TAG => 0x39,
        NODESET_1_TAG => 0x36,
        _ => return None,
    };
    if !(first..=0x47).contains(&version) {
        return None;
    }
    scalar_offset(version, body)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Model(SavedScalar);

impl Model {
    pub(crate) fn value(&self, current_text: &str, bindings: &Bindings) -> Result<f64, String> {
        self.0.value_with(current_text, bindings)
    }
}

pub(super) fn read_model(tag: u16, version: u16, body: &[u8]) -> Result<Model, &'static str> {
    let at = nominal_offset(tag, version, body).ok_or(LAYOUT)?;
    if body[at - 1] > 1 {
        return Err("its startup voltage property has an unsupported state");
    }
    let (value, _, rest) = NominalValue::read_scalar(version, &body[at..], false).ok_or(LAYOUT)?;
    if !rest.is_empty() {
        return Err(LAYOUT);
    }
    Ok(Model(SavedScalar::from_property(&value)))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::schematic_file::{self, NativeLinearModel};

    #[test]
    fn shipped_initial_condition_1_records_read_the_scalar_across_revisions() {
        let examples = Path::new(env!("TIARA_EXAMPLES")).to_path_buf();
        let bindings = Bindings::new(&[]).unwrap();
        for (relative, expected, preset) in [
            (
                "Texas Instruments/SMPS/UCC28C42/UCC28C42_STEADY.TSC",
                1,
                2.5,
            ),
            ("Texas Instruments/SMPS/TPS61253/TPS61253_TRANS.TSC", 1, 0.0),
            ("GaN Transistors/TI/LMG3410 converter.TSC", 2, 0.0),
        ] {
            let document = schematic_file::read(&examples.join(relative)).unwrap();
            let mut found = 0;
            for part in document.parts().iter().filter(|part| {
                document.native_component_class(part.id) == Some(INITIAL_CONDITION_1_TAG)
            }) {
                assert_eq!(part.kind, "InitialCondition1");
                let NativeLinearModel::InitialVoltage(model) =
                    part.native_linear_model.as_ref().unwrap().as_ref().unwrap()
                else {
                    panic!("{} should have an initial-condition model", part.label);
                };
                assert!(
                    (model.value(&part.value, &bindings).unwrap() - preset).abs() < 1e-12,
                    "{relative} {}",
                    part.label
                );
                found += 1;
            }
            assert_eq!(found, expected, "{relative}");
        }
    }

    #[test]
    fn shipped_nodeset_records_read_their_number_and_expression_across_revisions() {
        let examples = Path::new(env!("TIARA_EXAMPLES")).to_path_buf();
        let bindings = Bindings::new(&[]).unwrap();
        for (relative, label, expected) in [
            (
                "Texas Instruments/Control Loop/PI Temp Control_Input.TSC",
                "NS1",
                2.5,
            ),
            (
                "Texas Instruments/SMPS/TPS40200/TPS40200 3.3v Buck Converter Avg.TSC",
                "NS_OUT",
                3.3,
            ),
            (
                "Texas Instruments/SMPS/TPS54283/TPS54283_AVG_3P3V.TSC",
                "NS1",
                0.5,
            ),
            (
                "Texas Instruments/SMPS/LM22677/LM22677-ADJ_AVG.TSC",
                "NS1",
                1.285,
            ),
            ("1st Steps/TPS40200_AVG.TSC", "NS_COMP", 0.7),
        ] {
            let document = schematic_file::read(&examples.join(relative)).unwrap();
            let part = document
                .parts()
                .iter()
                .find(|part| {
                    document.native_component_class(part.id) == Some(NODESET_1_TAG)
                        && part.label == label
                })
                .unwrap();
            assert_eq!(part.kind, "Nodeset1");
            let NativeLinearModel::InitialVoltage(model) =
                part.native_linear_model.as_ref().unwrap().as_ref().unwrap()
            else {
                panic!("{relative}: {label} should have a Nodeset model");
            };
            assert!((model.value(&part.value, &bindings).unwrap() - expected).abs() < 1e-12);
            if label == "NS_COMP" {
                assert_eq!(part.value, "700m");
            }
        }
    }
}
