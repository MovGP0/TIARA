use crate::{Macro, Tsm, decode};
use serde_json::{Value, json};
use tiara_circuit::schematic_document::{Sheet, design::DesignProcedure};
use tiara_format_ports::Export;

#[test]
fn design_tool_is_persistent_but_inert_and_requires_a_capable_reader()
-> Result<(), Box<dyn std::error::Error>> {
    let mut sheet = Sheet::default();
    let design = DesignProcedure {
        title: "Draft".into(),
        code: "missing:=1/0".into(),
        ..DesignProcedure::default()
    };
    sheet.apply_design(design.clone(), false)?;
    let model = Macro {
        circuit: sheet.project_document(),
        ..Macro::default()
    };
    let mut bytes = Vec::new();
    Tsm.export(&model, &mut bytes)?;
    let mut record: Value = serde_json::from_slice(&bytes)?;
    assert_eq!(record["version"], 58);
    assert_eq!(decode(&bytes)?.circuit.design_procedure()?, Some(design));
    record["version"] = json!(57);
    assert!(decode(&serde_json::to_vec(&record)?).is_err());
    Ok(())
}
