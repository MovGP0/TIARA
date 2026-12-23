use crate::{Export, Import, Macro, Tsm};
use serde_json::{Value, json};
use std::path::Path;
use tiara_circuit::{
    schematic_document::{Document, Point, Sheet},
    schematic_file::{self, digital},
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn export(circuit: Document) -> Result<Vec<u8>, crate::Error> {
    let mut bytes = Vec::new();
    Tsm.export(
        &Macro {
            circuit,
            ..Macro::default()
        },
        &mut bytes,
    )?;
    Ok(bytes)
}

#[test]
fn nested_half_adders_preserve_gate_models_and_pulse_rows() -> TestResult {
    for name in ["HALF_ADD.TSC", "1st Steps/HALF_ADD.TSC"] {
        let circuit = schematic_file::read(&Path::new(env!("TIARA_EXAMPLES")).join(name))?;
        let expected = digital::devices(&circuit)?;
        assert_eq!(expected.len(), 6);
        let mut outer = Sheet::default();
        let id = outer.place("Macro", Point::new(0, 0));
        assert!(outer.set_macro_body(id, circuit));
        let bytes = export(outer.project_document())?;
        let loaded = Tsm.import(&bytes)?;
        let inner = loaded.circuit.macro_body(id).ok_or("missing macro")?;
        assert_eq!(digital::devices(inner)?, expected);
        let mut json: Value = serde_json::from_slice(&bytes)?;
        assert_eq!(json["version"], 15);
        json["version"] = 14.into();
        assert!(Tsm.import(&serde_json::to_vec(&json)?).is_err());
    }
    Ok(())
}

fn signals() -> Result<Value, serde_json::Error> {
    let mut sheet = Sheet::default();
    let pulse = sheet.place("PSG", Point::new(0, 0));
    let clock = sheet.place("Clock", Point::new(10, 0));
    let gate = sheet.place("U", Point::new(20, 0));
    let mut circuit = serde_json::to_value(sheet.project_document())?;
    circuit["native_classes"] = json!([[pulse, 0x05ed], [clock, 0x05ff], [gate, 0x05ee]]);
    Ok(json!({
        "format":"TIARA macro", "version":15, "circuit":circuit,
        "digitalModels":[
            {"path":[pulse],"class":0x05ed,"grid":[0,0],"model":{"type":"pulse","data":{
                "rows":[[0,0],[0,1],[0.001,2],[0.002,3]],"repeatFrom":2
            }}},
            {"path":[clock],"class":0x05ff,"grid":[10,0],"model":{"type":"clock","data":{
                "frequencyHz":1000.0,"duty":0.4,"odd":1,"even":0,"start":0.0,"stop":1.0,"before":3,"after":2
            }}},
            {"path":[gate],"class":0x05ee,"grid":[20,0],"model":{"type":"gate","data":{"number":"SN7400"}}}
        ]
    }))
}

#[test]
fn four_level_sources_keep_exact_schedule_and_repeat_point() -> TestResult {
    let json = signals()?;
    let model = Tsm.import(&serde_json::to_vec(&json)?)?;
    let original = digital::devices(&model.circuit)?;
    let reloaded = Tsm.import(&export(model.circuit)?)?;
    assert_eq!(digital::devices(&reloaded.circuit)?, original);
    let pulse = reloaded.circuit.parts()[0]
        .native_pulse_sequence()
        .ok_or("missing pulse")?;
    assert_eq!(pulse.repeat_from, 2);
    assert_eq!(
        pulse
            .rows
            .iter()
            .map(|(_, level)| *level)
            .collect::<Vec<_>>(),
        digital::PulseLevel::ALL
    );
    Ok(())
}

#[test]
fn invalid_models_and_missing_or_stale_owners_are_rejected() -> TestResult {
    let source = signals()?;
    for (field, bad) in [
        ("/0/model/data/repeatFrom", json!(4)),
        ("/0/model/data/rows/2/1", json!(4)),
        ("/0/model/data/rows/2/0", json!(0.002)),
        ("/1/model/data/frequencyHz", json!(-1)),
        ("/1/model/data/duty", json!(1)),
        ("/1/model/data/stop", json!(0)),
        ("/1/model/data/before", json!(4)),
        ("/2/path", json!([999])),
        ("/2/model/data/number", json!("SN7408")),
        ("/2/class", json!(0x05eb)),
        ("/2/grid", json!([21, 0])),
        ("/2/model", json!({"type":"contact"})),
        ("/2/model", json!({"type":"unavailable","number":"SN7400"})),
    ] {
        let mut json = source.clone();
        *json["digitalModels"]
            .pointer_mut(field)
            .ok_or("bad test path")? = bad;
        assert!(Tsm.import(&serde_json::to_vec(&json)?).is_err(), "{field}");
    }
    let mut duplicate = source.clone();
    duplicate["digitalModels"][1] = source["digitalModels"][0].clone();
    assert!(Tsm.import(&serde_json::to_vec(&duplicate)?).is_err());
    let mut partial = source;
    partial["digitalModels"]
        .as_array_mut()
        .ok_or("missing list")?
        .pop();
    assert!(Tsm.import(&serde_json::to_vec(&partial)?).is_err());
    Ok(())
}

#[test]
fn unavailable_and_rounded_devices_never_become_ideal_gates() -> TestResult {
    for (field, value, why) in [
        ("model", json!({"type":"unavailable"}), "unavailable"),
        ("grid", Value::Null, "off-grid"),
    ] {
        let mut json = signals()?;
        json["digitalModels"][2][field] = value;
        let model = Tsm.import(&serde_json::to_vec(&json)?)?;
        let reloaded = Tsm.import(&export(model.circuit)?)?;
        assert!(digital::devices(&reloaded.circuit).is_err_and(|e| e.contains(why)));
    }
    Ok(())
}

#[test]
fn shift_register_models_survive_nested_drafts_without_upgrading_legacy_guesses() -> TestResult {
    let source = Path::new(env!("TIARA_EXAMPLES"))
        .join("MEAS/Digital/Digital circuits/TC-01030800 Shift Register.TSC");
    let circuit = schematic_file::read(&source)?;
    let expected = digital::devices(&circuit)?;
    let mut outer = Sheet::default();
    let id = outer.place("Macro", Point::new(0, 0));
    assert!(outer.set_macro_body(id, circuit));
    let bytes = export(outer.project_document())?;
    let restored = Tsm.import(&bytes)?;
    assert_eq!(
        digital::devices(restored.circuit.macro_body(id).ok_or("missing register")?)?,
        expected
    );
    let mut record: Value = serde_json::from_slice(&bytes)?;
    assert_eq!(record["version"], 16);
    let models = record["digitalModels"].as_array_mut().ok_or("models")?;
    let flip = models
        .iter()
        .position(|m| m["class"] == 0x05f8)
        .ok_or("missing storage")?;
    assert_eq!(
        models[flip]["model"],
        json!({"type":"dFlipFlop","data":{"number":"SN74LS74"}})
    );
    let original = models[flip].clone();
    for invalid in [
        json!({"type":"dFlipFlop","data":{"number":"SN7400"}}),
        json!({"type":"gate","data":{"number":"SN7400"}}),
    ] {
        record["digitalModels"][flip]["model"] = invalid;
        assert!(Tsm.import(&serde_json::to_vec(&record)?).is_err());
    }
    record["digitalModels"][flip] = original;
    record["version"] = 15.into();
    assert!(Tsm.import(&serde_json::to_vec(&record)?).is_err());
    record["digitalModels"]
        .as_array_mut()
        .ok_or("models")?
        .retain(|m| m["class"] != 0x05f8);
    let old = Tsm.import(&serde_json::to_vec(&record)?)?;
    assert!(digital::devices(old.circuit.macro_body(id).ok_or("missing register")?).is_err());
    let saved: Value = serde_json::from_slice(&export(old.circuit)?)?;
    assert_eq!(saved["version"], 16);
    assert_eq!(
        saved["digitalModels"]
            .as_array()
            .ok_or("models")?
            .iter()
            .filter(|m| m["model"]["type"] == "unavailable")
            .count(),
        4
    );
    Ok(())
}

#[test]
fn legacy_upgrade_cannot_hide_a_gate_assigned_to_a_flip_flop() -> TestResult {
    let mut record = signals()?;
    // The part is a D flip-flop but the v15 side table still claims NAND.
    record["circuit"]["native_classes"][2][1] = json!(0x05f8);
    assert!(Tsm.import(&serde_json::to_vec(&record)?).is_err());
    Ok(())
}
