//! AC Transfer diagram selections in the native F407 configuration XML.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

use super::{Document, NativeRecord, saved_analysis_record};

pub(super) const TAG: u16 = 0xf407;
const VERSION: u16 = 0x10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AcDiagram {
    Amplitude,
    Phase,
    Bode,
    Nyquist,
    GroupDelay,
}

// FUN_00f07ca0 and FUN_00f07e10 bind the checkboxes in bit order.
const DIAGRAMS: [AcDiagram; 5] = [
    AcDiagram::Amplitude,
    AcDiagram::Phase,
    AcDiagram::Bode,
    AcDiagram::Nyquist,
    AcDiagram::GroupDelay,
];

/// Reads the native circuit's stored AC diagram selection, if present.
/// # Errors
/// Reports an unavailable native source or an invalid configuration record.
pub fn ac_transfer_diagrams(document: &Document) -> Result<Option<Vec<AcDiagram>>, String> {
    let Some(record) = saved_analysis_record(document, TAG, "configuration")? else {
        return Ok(None);
    };
    let xml = read_xml(record)?;
    let parsed = parse_xml(&xml)?;
    let codes = read_codes(config(&parsed)?.attribute("acview"))?;
    Ok(Some(
        codes
            .into_iter()
            .filter_map(|index| DIAGRAMS.get(usize::from(index)).copied())
            .collect(),
    ))
}

pub(super) fn prepare_diagrams(
    document: &Document,
    diagrams: &[AcDiagram],
) -> Result<Option<NativeRecord>, String> {
    let chosen: BTreeSet<_> = (0_u8..5)
        .filter(|index| diagrams.contains(&DIAGRAMS[usize::from(*index)]))
        .collect();
    let original = saved_analysis_record(document, TAG, "configuration")?;
    if original.is_none() && chosen == BTreeSet::from([2]) {
        return Ok(None);
    }
    let mut xml = if let Some(record) = original {
        read_xml(record)?
    } else {
        // These flags have no inherited fallback in FUN_014ac700. Keep
        // their stock selections when introducing a configuration record.
        concat!(
            r#"<storage><config acview="2," acnetworkszyhview="0," "#,
            r#"acnetworkreflectionview="8," acnetworktransmissionview="0," "#,
            r#"noiseview="2," fourierview="0,"/></storage>"#
        )
        .to_owned()
    };
    let parsed = parse_xml(&xml)?;
    let config = config(&parsed)?;
    let attribute = config.attribute_node("acview");
    let prior = read_codes(attribute.map(|value| value.value()))?;
    let updated: BTreeSet<_> = chosen
        .into_iter()
        .chain(prior.iter().copied().filter(|index| *index >= 5))
        .collect();
    if updated == prior {
        return Ok(None);
    }
    let mut value = String::new();
    for index in updated {
        let _ = write!(value, "{index},");
    }
    if let Some(attribute) = attribute {
        // Replace only the attribute payload, retaining quote style and all
        // unrelated XML lexemes, including entity spelling and whitespace.
        xml.replace_range(attribute.range_value(), &value);
    } else {
        let at = config.range().start + "<config".len();
        xml.insert_str(at, &format!(r#" acview="{value}""#));
    }
    let units: Vec<_> = xml.encode_utf16().collect();
    let count =
        u32::try_from(units.len()).map_err(|_| "The native AC configuration is too large.")?;
    let mut data = count.to_le_bytes().to_vec();
    data.extend(units.into_iter().flat_map(u16::to_le_bytes));
    Ok(Some(NativeRecord {
        tag: TAG,
        version: VERSION,
        data,
    }))
}

fn read_xml(record: &NativeRecord) -> Result<String, String> {
    if record.version != VERSION {
        return Err(format!(
            "Unsupported native configuration revision 0x{:04X}.",
            record.version
        ));
    }
    let invalid = || "Invalid counted UTF-16 in the native configuration record.".to_owned();
    let (length, data) = record.data.split_first_chunk::<4>().ok_or_else(invalid)?;
    let units = u32::from_le_bytes(*length) as usize;
    if units.checked_mul(2) != Some(data.len()) {
        return Err(invalid());
    }
    let text: Vec<_> = data
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .collect();
    String::from_utf16(&text).map_err(|_| invalid())
}

fn parse_xml(xml: &str) -> Result<roxmltree::Document<'_>, String> {
    roxmltree::Document::parse(xml)
        .map_err(|error| format!("Invalid native configuration XML: {error}"))
}

fn config<'a, 'text>(
    xml: &'a roxmltree::Document<'text>,
) -> Result<roxmltree::Node<'a, 'text>, String> {
    let root = xml.root_element();
    let mut configs = root
        .children()
        .filter(|node| node.has_tag_name("config") && node.tag_name().namespace().is_none());
    let config = configs.next();
    if root.has_tag_name("storage") && configs.next().is_none() {
        config.ok_or_else(|| "The native configuration is missing /storage/config.".into())
    } else {
        Err("The native configuration has an ambiguous /storage/config path.".into())
    }
}

fn read_codes(value: Option<&str>) -> Result<BTreeSet<u8>, String> {
    value
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|token| !token.is_empty())
        .map(|token| {
            token
                .parse()
                .map_err(|_| format!("Invalid native AC diagram index {token:?}."))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schematic_document::Sheet;
    use crate::schematic_file::{checked, decode, decode_container};

    fn example(name: &str) -> Vec<u8> {
        std::fs::read(
            std::path::Path::new(env!("TIARA_EXAMPLES"))
                .to_path_buf()
                .join(name),
        )
        .unwrap()
    }

    #[test]
    fn ac_transfer_diagrams_are_read_from_original_configuration_records() {
        for (name, diagrams) in [
            ("RC.TSC", None),
            ("VDIVIDE.TSC", Some(vec![AcDiagram::Bode])),
            (
                "Design Tool/TLS4120 Analytic Solutions using Python.TSC",
                Some(vec![AcDiagram::Amplitude, AcDiagram::Bode]),
            ),
        ] {
            let source = example(name);
            assert_eq!(
                ac_transfer_diagrams(&decode(&source).unwrap()),
                Ok(diagrams)
            );
        }
    }

    #[test]
    fn ac_transfer_diagram_update_retains_the_other_xml_bytes_and_native_records() {
        let source = example("VDIVIDE.TSC");
        let original = decode_container(&source).unwrap();
        let document = decode(&source).unwrap();
        let mut sheet = Sheet::holding(document);
        let diagrams = [
            AcDiagram::Amplitude,
            AcDiagram::Phase,
            AcDiagram::GroupDelay,
        ];
        let sweep = super::super::ac_transfer_setup(sheet.document())
            .unwrap()
            .unwrap();
        let edit = super::super::prepare_ac_transfer_setup(sheet.document(), sweep, &diagrams)
            .unwrap()
            .unwrap();
        edit.apply(&mut sheet);
        let (encoded, _) = checked::encode(sheet.document()).unwrap();
        let changed = decode_container(&encoded).unwrap();
        assert_eq!(
            ac_transfer_diagrams(&decode(&encoded).unwrap()),
            Ok(Some(diagrams.to_vec()))
        );
        assert_eq!(changed.records.len(), original.records.len());
        for (after, before) in changed.records.iter().zip(&original.records) {
            assert_eq!(after.tag, before.tag);
            if before.tag == TAG {
                assert_eq!(
                    read_xml(after).unwrap(),
                    read_xml(before)
                        .unwrap()
                        .replacen(r#"acview="2,""#, r#"acview="0,1,4,""#, 1)
                );
            } else {
                assert_eq!(after, before);
            }
        }
    }
}
