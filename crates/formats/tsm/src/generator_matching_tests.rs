use super::{Error, Macro, Tsm, decode};
use serde_json::{Value, json};
use tiara_circuit::schematic_document::{Point, Sheet};
use tiara_format_ports::Export;

fn encoded(sheet: &Sheet) -> Result<Value, Box<dyn std::error::Error>> {
    let mut bytes = Vec::new();
    Tsm.export(
        &Macro {
            circuit: sheet.project_document(),
            ..Macro::default()
        },
        &mut bytes,
    )?;
    Ok(serde_json::from_slice(&bytes)?)
}

#[test]
fn generator_matching_uses_version_39_only_when_enabled() -> Result<(), Box<dyn std::error::Error>>
{
    let mut sheet = Sheet::default();
    sheet.place("R", Point::new(1, 2));
    let original = encoded(&sheet)?;
    assert_eq!(original["version"], 1);
    assert!(original["circuit"].get("generator_matching").is_none());
    let old = decode(&serde_json::to_vec(&original)?)?;
    assert!(!old.circuit.generator_matching());

    sheet.set_generator_matching(true)?;
    let saved = encoded(&sheet)?;
    assert_eq!(saved["version"], 39);
    assert_eq!(saved["circuit"]["generator_matching"], true);
    let mut reopened = Sheet::holding(decode(&serde_json::to_vec(&saved)?)?.circuit);
    assert!(reopened.generator_matching());
    assert!(reopened.document().same_contents(sheet.document()));
    assert!(!reopened.is_modified());
    assert!(!reopened.can_undo());
    reopened.set_generator_matching(false)?;
    assert_eq!(encoded(&reopened)?, original);
    reopened.undo();
    assert!(!reopened.is_modified());
    assert_eq!(encoded(&reopened)?, saved);
    Ok(())
}

#[test]
fn generator_matching_refuses_wrong_types_and_misdeclared_versions()
-> Result<(), Box<dyn std::error::Error>> {
    let mut sheet = Sheet::default();
    sheet.set_generator_matching(true)?;
    let mut saved = encoded(&sheet)?;
    saved["version"] = json!(38);
    assert_eq!(decode(&serde_json::to_vec(&saved)?), Err(Error::NotAMacro));
    saved["version"] = json!(39);
    for value in [json!(false), json!("yes"), json!(1), Value::Null] {
        saved["circuit"]["generator_matching"] = value;
        assert_eq!(decode(&serde_json::to_vec(&saved)?), Err(Error::NotAMacro));
    }
    Ok(())
}
