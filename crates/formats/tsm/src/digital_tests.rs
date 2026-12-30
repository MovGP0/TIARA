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
fn bus_output_keeps_its_group_and_requires_a_bus_aware_reader() -> TestResult {
    let path = Path::new(env!("TIARA_TEST_FIXTURES")).join("digital/bus-output.tsc");
    let circuit = schematic_file::read(&path)?;
    let bindings = |doc: &Document| digital::bus_outputs(doc, &tiara_circuit::netlist::nets(doc));
    let expected = bindings(&circuit)?;
    assert_eq!(expected.len(), 1);
    let bytes = export(circuit)?;
    assert_eq!(bindings(&Tsm.import(&bytes)?.circuit)?, expected);
    let mut json: Value = serde_json::from_slice(&bytes)?;
    assert_eq!(json["version"], 55);
    json["version"] = 54.into();
    assert!(Tsm.import(&serde_json::to_vec(&json)?).is_err());
    Ok(())
}

#[test]
fn sn74190_round_trip_preserves_terminal_identity_and_model_version() -> TestResult {
    let path = Path::new(env!("TIARA_TEST_FIXTURES")).join("digital/sn74190-bus.tsc");
    let circuit = schematic_file::read(&path)?;
    let index = circuit
        .parts()
        .iter()
        .position(|p| p.label == "U1")
        .unwrap();
    let part = &circuit.parts()[index];
    let bytes = export(circuit.clone())?;
    let reopened = Tsm.import(&bytes)?.circuit;
    assert_eq!(
        digital::devices(&reopened)?[&part.id],
        digital::Device::Sn74190
    );
    assert_eq!(reopened.parts()[index].pins, part.pins);
    assert_eq!(
        reopened.parts()[index].native_package(),
        part.native_package()
    );
    let mut record: Value = serde_json::from_slice(&bytes)?;
    assert_eq!(record["version"], 56);
    let device = record["digitalModels"]
        .as_array()
        .unwrap()
        .iter()
        .position(|model| model["class"] == digital::SN74190)
        .unwrap();
    assert_eq!(
        record["digitalModels"][device]["model"],
        json!({"type":"sn74190"})
    );
    record["version"] = 55.into();
    assert!(Tsm.import(&serde_json::to_vec(&record)?).is_err());
    // Older writers kept the package and class, without this device model.
    // Recover the sheet without granting a working counter to an old class.
    let mut legacy = record.clone();
    legacy["digitalModels"]
        .as_array_mut()
        .unwrap()
        .remove(device);
    let old = Tsm.import(&serde_json::to_vec(&legacy)?)?;
    assert!(digital::devices(&old.circuit).is_err());
    record["version"] = 56.into();
    record["digitalModels"][device]["model"] = json!({"type":"busOutput"});
    assert!(Tsm.import(&serde_json::to_vec(&record)?).is_err());
    record["digitalModels"][device]["model"] = json!({"type":"sn74190"});
    record["circuit"]["parts"][index]["pins"][0]["name"] = "16".into();
    assert!(Tsm.import(&serde_json::to_vec(&record)?).is_err());
    Ok(())
}

#[test]
fn nested_half_adders_preserve_gate_models_and_pulse_rows() -> TestResult {
    for name in ["digital/adder.tsc", "digital/adder-wide.tsc"] {
        let circuit = schematic_file::read(&Path::new(env!("TIARA_TEST_FIXTURES")).join(name))?;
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
fn two_pin_source_drafts_preserve_ground_and_drive_pin_identity() -> TestResult {
    use tiara_circuit::schematic_document::Pin;
    let pins = vec![
        Pin::new("2", Point::new(0, -2)),
        Pin::new("1", Point::new(0, 2)),
    ];
    let mut record = signals()?;
    for i in [0, 1] {
        record["circuit"]["parts"][i]["pins"] = json!(pins);
    }
    let loaded = Tsm.import(&serde_json::to_vec(&record)?)?;
    let before = digital::devices(&loaded.circuit)?;
    let saved = export(loaded.circuit)?;
    let restored = Tsm.import(&saved)?;
    for part in &restored.circuit.parts()[..2] {
        assert_eq!(part.pins, pins);
    }
    assert_eq!(digital::devices(&restored.circuit)?, before);
    Ok(())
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
    let source = Path::new(env!("TIARA_TEST_FIXTURES")).join("digital/shift.tsc");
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

#[test]
fn jk_identity_is_separate_from_d_storage_and_older_omissions() -> TestResult {
    let examples = Path::new(env!("TIARA_TEST_FIXTURES")).join("digital");
    for (name, old_version, count) in [("flip-flops.tsc", 16, 2), ("synchronous.tsc", 15, 4)] {
        let doc = schematic_file::read(&examples.join(name))?;
        let bindings = |document: &Document| {
            document
                .parts()
                .iter()
                .map(|part| (part.id, document.digital_binding(part)))
                .collect::<Vec<_>>()
        };
        let devices = bindings(&doc);
        let mut sheet = Sheet::default();
        let id = sheet.place("Macro", Point::new(0, 0));
        assert!(sheet.set_macro_body(id, doc));
        let bytes = export(sheet.project_document())?;
        let restored = Tsm.import(&bytes)?;
        assert_eq!(
            bindings(restored.circuit.macro_body(id).ok_or("missing scope")?),
            devices
        );
        let mut value: Value = serde_json::from_slice(&bytes)?;
        let current = if old_version == 16 { 18 } else { 17 };
        assert_eq!(value["version"], current);
        let records = value["digitalModels"].as_array().ok_or("missing records")?;
        let i = records
            .iter()
            .position(|r| r["class"] == 0x05f7)
            .ok_or("JK")?;
        assert_eq!(
            records[i]["model"],
            json!({"type":"jkFlipFlop","data":{"number":"SN74LS112"}})
        );
        for model in [
            json!({"type":"jkFlipFlop","data":{"number":"SN7474"}}),
            json!({"type":"dFlipFlop","data":{"number":"SN7474"}}),
        ] {
            let mut bad = value.clone();
            bad["digitalModels"][i]["model"] = model;
            assert!(Tsm.import(&serde_json::to_vec(&bad)?).is_err());
        }
        value["version"] = old_version.into();
        // Pre-v17 drafts recorded the LS NAND as unavailable.
        for r in value["digitalModels"]
            .as_array_mut()
            .ok_or("missing records")?
        {
            if r["model"]["data"]["number"] == "SN74LS00" {
                r["model"] = json!({"type":"unavailable"});
            }
        }
        assert!(Tsm.import(&serde_json::to_vec(&value)?).is_err());
        value["digitalModels"]
            .as_array_mut()
            .ok_or("missing records")?
            .retain(|r| r["class"] != 0x05f7 && r["class"] != 0x05f0);
        let legacy = Tsm.import(&serde_json::to_vec(&value)?)?;
        let saved: Value = serde_json::from_slice(&export(legacy.circuit)?)?;
        assert_eq!(saved["version"], current);
        let saved_records = saved["digitalModels"].as_array().ok_or("missing records")?;
        assert_eq!(
            saved_records
                .iter()
                .filter(|r| r["class"] == 0x05f7 && r["model"]["type"] == "unavailable")
                .count(),
            count
        );
        if old_version == 16 {
            assert!(
                saved_records
                    .iter()
                    .any(|r| r["model"]["type"] == "dFlipFlop")
            );
        }
    }
    Ok(())
}

#[test]
fn ls_nand_uses_the_new_reader_and_cannot_downgrade_to_standard_ttl() -> TestResult {
    let mut record = signals()?;
    record["digitalModels"][2]["model"]["data"]["number"] = json!("SN74LS00");
    assert!(Tsm.import(&serde_json::to_vec(&record)?).is_err());
    record["version"] = json!(17);
    let model = Tsm.import(&serde_json::to_vec(&record)?)?;
    let saved: Value = serde_json::from_slice(&export(model.circuit)?)?;
    assert_eq!(saved["version"], 17);
    assert_eq!(
        saved["digitalModels"][2]["model"],
        record["digitalModels"][2]["model"]
    );
    Ok(())
}

#[test]
fn latch_requires_version_18_and_a_matching_model_in_nested_sheets() -> TestResult {
    let path = Path::new(env!("TIARA_TEST_FIXTURES")).join("digital/flip-flops.tsc");
    let mut sheet = Sheet::default();
    let id = sheet.place("Macro", Point::new(0, 0));
    assert!(sheet.set_macro_body(id, schematic_file::read(&path)?));
    let mut record: Value = serde_json::from_slice(&export(sheet.project_document())?)?;
    assert_eq!(record["version"], 18);
    let i = record["digitalModels"]
        .as_array()
        .ok_or("missing records")?
        .iter()
        .position(|r| r["class"] == 0x05f0)
        .ok_or("missing latch")?;
    let latch = &record["digitalModels"][i];
    let path = latch["path"].clone();
    assert_eq!(
        latch["model"],
        json!({"type":"latch","data":{"number":"SN74100"}})
    );
    for model in [
        json!({"type":"latch","data":{"number":"SN7474"}}),
        json!({"type":"dFlipFlop","data":{"number":"SN7474"}}),
    ] {
        let mut bad = record.clone();
        bad["digitalModels"][i]["model"] = model;
        assert!(Tsm.import(&serde_json::to_vec(&bad)?).is_err());
    }
    record["version"] = json!(17);
    assert!(Tsm.import(&serde_json::to_vec(&record)?).is_err());
    record["digitalModels"]
        .as_array_mut()
        .ok_or("missing records")?
        .remove(i);
    let old = Tsm.import(&serde_json::to_vec(&record)?)?;
    let upgraded: Value = serde_json::from_slice(&export(old.circuit)?)?;
    assert_eq!(upgraded["version"], 18);
    let binding = upgraded["digitalModels"]
        .as_array()
        .ok_or("missing records")?
        .iter()
        .find(|r| r["path"] == path)
        .ok_or("missing unavailable latch")?;
    assert_eq!(binding["model"], json!({"type":"unavailable"}));
    Ok(())
}

#[test]
fn one_terminal_sources_require_matching_classes_and_version_19() -> TestResult {
    use tiara_circuit::schematic_file::digital::{
        DIGITAL_HIGH, LOGIC_INDICATOR, SINGLE_CLOCK, SINGLE_PULSE,
    };
    let path = Path::new(env!("TIARA_TEST_FIXTURES")).join("digital/counter.tsc");
    let doc = schematic_file::read(&path)?;
    let devices = tiara_circuit::schematic_file::digital::devices(&doc)?;
    let bytes = export(doc)?;
    let restored = Tsm.import(&bytes)?;
    assert_eq!(
        tiara_circuit::schematic_file::digital::devices(&restored.circuit)?,
        devices
    );
    let mut record: Value = serde_json::from_slice(&bytes)?;
    assert_eq!(record["version"], 19);
    let records = record["digitalModels"]
        .as_array()
        .ok_or("missing records")?;
    for (class, kind, wrong) in [
        (SINGLE_PULSE, "pulse", "digitalHigh"),
        (SINGLE_CLOCK, "clock", "logicIndicator"),
        (DIGITAL_HIGH, "digitalHigh", "logicIndicator"),
        (LOGIC_INDICATOR, "logicIndicator", "digitalHigh"),
    ] {
        let i = records
            .iter()
            .position(|r| r["class"] == class)
            .ok_or("missing class")?;
        assert_eq!(records[i]["model"]["type"], kind);
        let mut bad = record.clone();
        bad["digitalModels"][i]["model"] = json!({"type":wrong});
        assert!(Tsm.import(&serde_json::to_vec(&bad)?).is_err());
    }
    record["version"] = json!(16);
    assert!(Tsm.import(&serde_json::to_vec(&record)?).is_err());
    // The old draft writer recorded the four unrecognized D models and
    // left out the one-terminal devices entirely. Never infer either.
    let rows = record["digitalModels"].as_array_mut().ok_or("records")?;
    rows.retain(|r| r["class"] == 0x05f8);
    for row in rows {
        row["model"] = json!({"type":"unavailable"});
    }
    let old = Tsm.import(&serde_json::to_vec(&record)?)?;
    let upgraded: Value = serde_json::from_slice(&export(old.circuit)?)?;
    let models = upgraded["digitalModels"]
        .as_array()
        .ok_or("missing upgraded models")?;
    assert_eq!(models.len(), devices.len());
    assert!(models.iter().all(|r| r["model"]["type"] == "unavailable"));
    Ok(())
}

#[test]
fn version_36_gates_and_jk_models_retain_identity_and_delay_overrides() -> TestResult {
    for (number, class) in [
        ("SN74136", 0x05fa),
        ("SN74HCT05", 0x05ea),
        ("SN74HCT00", 0x05ee),
        ("SN74HCT04", 0x05ea),
        ("SN74HCT08", 0x05eb),
        ("SN74HCT32", 0x05ec),
        ("SN74ALS04", 0x05ea),
        ("40106", 0x05ea),
        ("4069", 0x05ea),
        ("4001", 0x05f2),
        ("4081", 0x05eb),
        ("SN74HC112", 0x05f7),
        ("SN7476", 0x05f7),
    ] {
        let mut record = signals()?;
        record["circuit"]["native_classes"][2][1] = json!(class);
        record["digitalModels"][2]["class"] = json!(class);
        record["digitalModels"][2]["model"]["data"]["number"] = json!(number);
        if class == 0x05f7 {
            record["digitalModels"][2]["model"]["type"] = json!("jkFlipFlop");
            record["digitalModels"][2]["model"]["data"]["delays"] = json!([1e-9, 20e-9]);
        }
        record["version"] = json!(35);
        assert!(
            Tsm.import(&serde_json::to_vec(&record)?).is_err(),
            "{number}"
        );
        record["version"] = json!(36);
        let model = Tsm.import(&serde_json::to_vec(&record)?)?;
        let saved: Value = serde_json::from_slice(&export(model.circuit)?)?;
        assert_eq!(saved["version"], 36);
        assert_eq!(saved["digitalModels"][2], record["digitalModels"][2]);
        if class == 0x05f7 {
            let mut bad = record.clone();
            bad["digitalModels"][2]["model"]["data"]["delays"] = json!([-1e-9, 20e-9]);
            assert!(Tsm.import(&serde_json::to_vec(&bad)?).is_err());
        }
        record["circuit"]["native_classes"][2][1] = json!(0x05f4);
        record["digitalModels"][2]["class"] = json!(0x05f4);
        assert!(Tsm.import(&serde_json::to_vec(&record)?).is_err());
    }
    Ok(())
}

#[test]
fn version_20_gate_numbers_cannot_change_classes_or_be_backdated() -> TestResult {
    for (number, class) in [
        ("SN74HC00", 0x05ee),
        ("SN74HC02", 0x05f2),
        ("SN74HC04", 0x05ea),
        ("SN74HC08", 0x05eb),
        ("SN74HC10", 0x05f4),
        ("SN74HC11", 0x05f3),
        ("SN74HC20", 0x05f9),
        ("SN74HC21", 0x0aee),
        ("SN74HC32", 0x05ec),
        ("SN74HC86", 0x05fa),
        ("SN74LS04", 0x05ea),
        ("SN74LS08", 0x05eb),
        ("SN7421", 0x0aee),
    ] {
        let mut record = signals()?;
        record["circuit"]["native_classes"][2][1] = json!(class);
        record["digitalModels"][2]["class"] = json!(class);
        record["digitalModels"][2]["model"]["data"]["number"] = json!(number);
        record["version"] = json!(19);
        assert!(
            Tsm.import(&serde_json::to_vec(&record)?).is_err(),
            "{number}"
        );
        record["version"] = json!(20);
        let model = Tsm.import(&serde_json::to_vec(&record)?)?;
        let saved: Value = serde_json::from_slice(&export(model.circuit)?)?;
        assert_eq!(saved["version"], 20);
        assert_eq!(saved["digitalModels"][2], record["digitalModels"][2]);
        let wrong = if class == 0x05ee { 0x05f4 } else { 0x05ee };
        record["circuit"]["native_classes"][2][1] = json!(wrong);
        record["digitalModels"][2]["class"] = json!(wrong);
        assert!(
            Tsm.import(&serde_json::to_vec(&record)?).is_err(),
            "{number}"
        );
    }
    Ok(())
}

#[test]
fn native_hc_gates_keep_their_identity_but_old_unavailable_gates_stay_unknown() -> TestResult {
    let path = Path::new(env!("TIARA_TEST_FIXTURES")).join("digital/adder-hc.tsc");
    let doc = schematic_file::read(&path)?;
    let devices = digital::devices(&doc)?;
    assert_eq!(devices.len(), 7);
    let mut outer = Sheet::default();
    let id = outer.place("Macro", Point::new(0, 0));
    assert!(outer.set_macro_body(id, doc));
    let bytes = export(outer.project_document())?;
    let restored = Tsm.import(&bytes)?;
    assert_eq!(
        digital::devices(restored.circuit.macro_body(id).ok_or("missing macro")?)?,
        devices
    );
    let mut legacy: Value = serde_json::from_slice(&bytes)?;
    assert_eq!(legacy["version"], 21);
    let at = legacy["digitalModels"]
        .as_array()
        .ok_or("missing models")?
        .iter()
        .position(|r| r["class"] == digital::DIGITAL_SUPPLY)
        .ok_or("missing supply")?;
    let supply = &legacy["digitalModels"][at];
    assert_eq!(
        supply["model"],
        json!({"type":"digitalSupply","data":{"volts":12.0}})
    );
    for bad in [
        json!({"type":"digitalHigh"}),
        json!({"type":"digitalSupply","data":{"volts":-1.0}}),
        json!({"type":"digitalSupply","data":{"volts":0.0}}),
    ] {
        let mut wrong = legacy.clone();
        wrong["digitalModels"][at]["model"] = bad;
        assert!(Tsm.import(&serde_json::to_vec(&wrong)?).is_err());
    }
    legacy["version"] = json!(20);
    assert!(Tsm.import(&serde_json::to_vec(&legacy)?).is_err());
    let mut missing = legacy["digitalModels"]
        .as_array_mut()
        .ok_or("missing models")?
        .remove(at);
    // The omitted record provides no proof of the native grid origin.
    missing
        .as_object_mut()
        .ok_or("missing object")?
        .remove("grid");
    missing["model"] = json!({"type":"unavailable"});
    let prior = Tsm.import(&serde_json::to_vec(&legacy)?)?;
    let upgraded: Value = serde_json::from_slice(&export(prior.circuit)?)?;
    assert_eq!(upgraded["digitalModels"][at], missing);
    legacy["version"] = json!(15);
    let mut replaced = 0;
    for row in legacy["digitalModels"]
        .as_array_mut()
        .ok_or("missing models")?
    {
        if row["model"]["type"] == "gate" {
            row["model"] = json!({"type":"unavailable"});
            replaced += 1;
        }
    }
    assert_eq!(replaced, 4);
    let restored = Tsm.import(&serde_json::to_vec(&legacy)?)?;
    assert!(digital::devices(restored.circuit.macro_body(id).ok_or("missing macro")?).is_err());
    let saved: Value = serde_json::from_slice(&export(restored.circuit)?)?;
    assert_eq!(saved["version"], 21);
    legacy["digitalModels"]
        .as_array_mut()
        .ok_or("missing models")?
        .insert(at, missing);
    assert_eq!(saved["digitalModels"], legacy["digitalModels"]);
    Ok(())
}

#[test]
fn tsm_22_preserves_only_verified_references_on_single_pin_sources() -> TestResult {
    let path = Path::new(env!("TIARA_TEST_FIXTURES")).join("digital/counter.tsc");
    let mut record: Value = serde_json::from_slice(&export(schematic_file::read(&path)?)?)?;
    assert_eq!(record["version"], 19);
    for kind in ["clock", "pulse"] {
        let at = record["digitalModels"]
            .as_array()
            .ok_or("models")?
            .iter()
            .position(|r| r["model"]["type"] == kind)
            .ok_or("source")?;
        for name in ["GND", "Gnd", "DGND"] {
            let mut named = record.clone();
            named["digitalModels"][at]["model"]["data"]["reference"] = json!(name);
            assert!(Tsm.import(&serde_json::to_vec(&named)?).is_err());
            named["version"] = json!(22);
            let restored = Tsm.import(&serde_json::to_vec(&named)?)?;
            let saved: Value = serde_json::from_slice(&export(restored.circuit)?)?;
            assert_eq!(saved["version"], 22);
            assert_eq!(saved["digitalModels"], named["digitalModels"]);
        }
        for bad in ["", "GND ", "VCC", "GND\0"] {
            record["version"] = json!(22);
            record["digitalModels"][at]["model"]["data"]["reference"] = json!(bad);
            assert!(Tsm.import(&serde_json::to_vec(&record)?).is_err());
        }
        record["version"] = json!(19);
        record["digitalModels"][at]["model"]["data"]
            .as_object_mut()
            .ok_or("source fields")?
            .remove("reference");
    }
    for i in [0, 1] {
        let mut two_pin = signals()?;
        two_pin["version"] = json!(22);
        two_pin["digitalModels"][i]["model"]["data"]["reference"] = json!("GND");
        assert!(Tsm.import(&serde_json::to_vec(&two_pin)?).is_err());
    }
    Ok(())
}

#[test]
fn tsm_23_retains_coincident_rows_and_rejects_backdating_or_repetition() -> TestResult {
    for name in ["coincident-42.tsc", "coincident-44.tsc"] {
        let path = Path::new(env!("TIARA_TEST_FIXTURES"))
            .join("digital")
            .join(name);
        let source = export(schematic_file::read(&path)?)?;
        let mut record: Value = serde_json::from_slice(&source)?;
        assert_eq!(record["version"], 23);
        let saved: Value = serde_json::from_slice(&export(Tsm.import(&source)?.circuit)?)?;
        assert_eq!(saved["digitalModels"], record["digitalModels"]);
        let index = record["digitalModels"]
            .as_array()
            .ok_or("missing models")?
            .iter()
            .position(|row| row["model"]["type"] == "pulse")
            .ok_or("missing source")?;
        assert_eq!(
            record["digitalModels"][index]["model"]["data"]["rows"],
            json!([[0.0, 1], [1e-8, 0], [1e-8, 1]])
        );
        record["version"] = json!(19);
        assert!(Tsm.import(&serde_json::to_vec(&record)?).is_err());
        record["version"] = json!(23);
        record["digitalModels"][index]["model"]["data"]["repeatFrom"] = json!(1);
        assert!(Tsm.import(&serde_json::to_vec(&record)?).is_err());
    }
    Ok(())
}

#[test]
fn tsm_24_preserves_both_alternate_indicator_options_and_symbol_class() -> TestResult {
    let path = Path::new(env!("TIARA_TEST_FIXTURES")).join("digital/indicators.tsc");
    // Keep this fixture limited to the classes available in TSM 24.
    let doc = schematic_file::read(&path)?;
    let mut sheet = Sheet::holding(doc.clone());
    for part in doc.parts() {
        if doc.native_component_class(part.id) == Some(digital::HIGH_LOW_SWITCH) {
            sheet.select(part.id, true);
        }
    }
    sheet.delete_selection();
    let bytes = export(sheet.project_document())?;
    let mut record: Value = serde_json::from_slice(&bytes)?;
    assert_eq!(record["version"], 24);
    let restored = Tsm.import(&bytes)?.circuit;
    let saved: Value = serde_json::from_slice(&export(restored)?)?;
    assert_eq!(record["digitalModels"], saved["digitalModels"]);
    let indices = record["digitalModels"]
        .as_array()
        .ok_or("models")?
        .iter()
        .enumerate()
        .filter_map(|(i, row)| (row["class"] == 0x0662).then_some(i))
        .collect::<Vec<_>>();
    assert_eq!(indices.len(), 2);
    for (&i, option) in indices.iter().zip([false, true]) {
        assert_eq!(
            record["digitalModels"][i]["model"],
            json!({"type":"logicIndicator2","data":{"option":option}})
        );
        for model in [
            json!({"type":"logicIndicator"}),
            json!({"type":"logicIndicator2","data":{"option":2}}),
        ] {
            let mut bad = record.clone();
            bad["digitalModels"][i]["model"] = model;
            assert!(Tsm.import(&serde_json::to_vec(&bad)?).is_err());
        }
    }
    record["version"] = json!(23);
    assert!(Tsm.import(&serde_json::to_vec(&record)?).is_err());
    let models = record["digitalModels"].as_array_mut().ok_or("models")?;
    models.retain(|row| row["class"] != 0x0662);
    record["version"] = json!(15);
    let upgraded: Value =
        serde_json::from_slice(&export(Tsm.import(&serde_json::to_vec(&record)?)?.circuit)?)?;
    let missing = upgraded["digitalModels"]
        .as_array()
        .ok_or("upgraded")?
        .iter()
        .filter(|row| row["class"] == 0x0662 && row["model"]["type"] == "unavailable")
        .count();
    assert_eq!(missing, 2);
    Ok(())
}

#[test]
fn tsm_37_retains_the_0661_indicator_display_setting() -> TestResult {
    for option in [false, true] {
        let mut record = signals()?;
        record["circuit"]["native_classes"][2][1] = json!(0x0661);
        record["digitalModels"][2]["class"] = json!(0x0661);
        record["digitalModels"][2]["model"] =
            json!({"type":"logicIndicatorDisplay","data":{"option":option,"display":2}});
        record["version"] = json!(37);
        let imported = Tsm.import(&serde_json::to_vec(&record)?)?;
        let saved: Value = serde_json::from_slice(&export(imported.circuit)?)?;
        assert_eq!(saved["version"], 37);
        assert_eq!(saved["digitalModels"][2], record["digitalModels"][2]);
        let mut bad = record.clone();
        bad["version"] = json!(36);
        assert!(Tsm.import(&serde_json::to_vec(&bad)?).is_err());
        bad = record.clone();
        bad["digitalModels"][2]["model"]["data"]["display"] = json!(3);
        assert!(Tsm.import(&serde_json::to_vec(&bad)?).is_err());
        record["circuit"]["native_classes"][2][1] = json!(0x0662);
        record["digitalModels"][2]["class"] = json!(0x0662);
        assert!(Tsm.import(&serde_json::to_vec(&record)?).is_err());
    }
    Ok(())
}

#[test]
fn tsm_25_preserves_switch_state_and_voltages_and_never_guesses_old_states() -> TestResult {
    for (name, high) in [("gates.tsc", true), ("indicators.tsc", false)] {
        let path = Path::new(env!("TIARA_TEST_FIXTURES"))
            .join("digital")
            .join(name);
        let bytes = export(schematic_file::read(&path)?)?;
        let mut record: Value = serde_json::from_slice(&bytes)?;
        assert_eq!(record["version"], 25);
        let saved: Value = serde_json::from_slice(&export(Tsm.import(&bytes)?.circuit)?)?;
        assert_eq!(saved["digitalModels"], record["digitalModels"]);
        let indices = record["digitalModels"]
            .as_array()
            .ok_or("models")?
            .iter()
            .enumerate()
            .filter_map(|(i, row)| (row["class"] == 0x2b01).then_some(i))
            .collect::<Vec<_>>();
        assert_eq!(indices.len(), 2);
        for i in indices {
            assert_eq!(
                record["digitalModels"][i]["model"],
                json!({"type":"highLowSwitch","data":{"high":high,"highVolts":5.0,"lowVolts":0.0}})
            );
            for bad in [
                json!({"type":"digitalHigh"}),
                json!({"type":"highLowSwitch","data":{"high":high,"highVolts":0.0,"lowVolts":1.0}}),
            ] {
                let mut changed = record.clone();
                changed["digitalModels"][i]["model"] = bad;
                assert!(Tsm.import(&serde_json::to_vec(&changed)?).is_err());
            }
        }
        record["version"] = json!(24);
        assert!(Tsm.import(&serde_json::to_vec(&record)?).is_err());
        record["digitalModels"]
            .as_array_mut()
            .ok_or("models")?
            .retain(|row| row["class"] != 0x2b01);
        let older = Tsm.import(&serde_json::to_vec(&record)?)?.circuit;
        let upgraded: Value = serde_json::from_slice(&export(older)?)?;
        assert_eq!(
            upgraded["digitalModels"]
                .as_array()
                .ok_or("models")?
                .iter()
                .filter(|row| row["class"] == 0x2b01 && row["model"]["type"] == "unavailable")
                .count(),
            2
        );
    }
    Ok(())
}

#[test]
fn fixed_low_survives_tsm_and_requires_the_new_reader() -> TestResult {
    use tiara_circuit::schematic_file::digital::{self, Device};
    let path = Path::new(env!("TIARA_TEST_FIXTURES")).join("digital/adder-low.tsc");
    let doc = schematic_file::read(&path)?;
    let devices = digital::devices(&doc)?;
    assert!(devices.values().any(|d| *d == Device::DigitalLow));
    let bytes = export(doc)?;
    let restored = Tsm.import(&bytes)?;
    assert_eq!(digital::devices(&restored.circuit)?, devices);
    let mut record: Value = serde_json::from_slice(&bytes)?;
    assert_eq!(record["version"], 34);
    record["version"] = json!(33);
    assert!(Tsm.import(&serde_json::to_vec(&record)?).is_err());
    record["version"] = json!(34);
    let low = record["digitalModels"]
        .as_array_mut()
        .ok_or("missing records")?
        .iter_mut()
        .find(|r| r["class"] == digital::DIGITAL_LOW)
        .ok_or("missing low")?;
    low["model"] = json!({"type":"digitalHigh"});
    assert!(Tsm.import(&serde_json::to_vec(&record)?).is_err());
    Ok(())
}

#[test]
fn fpga_pin_assignments_keep_their_package_group_and_pin_across_drafts() -> TestResult {
    for (name, count) in [("board-adder.tsc", 4), ("board-gates.tsc", 5)] {
        let path = Path::new(env!("TIARA_TEST_FIXTURES"))
            .join("digital")
            .join(name);
        let doc = schematic_file::read(&path)?;
        let devices = digital::devices(&doc)?;
        let pins = devices
            .values()
            .filter(|d| matches!(d, digital::Device::FpgaPin(_)));
        assert_eq!(pins.count(), count);
        let bytes = export(doc)?;
        let restored = Tsm.import(&bytes)?.circuit;
        assert_eq!(digital::devices(&restored)?, devices);
        let mut record: Value = serde_json::from_slice(&bytes)?;
        assert_eq!(record["version"], 35);
        record["version"] = json!(34);
        assert!(Tsm.import(&serde_json::to_vec(&record)?).is_err());
        record["version"] = json!(35);
        let row = record["digitalModels"]
            .as_array_mut()
            .ok_or("missing records")?
            .iter_mut()
            .find(|row| row["class"] == digital::FPGA_PIN)
            .ok_or("missing pin")?;
        assert_eq!(row["model"]["data"], json!({"package":0,"group":1,"pin":0}));
        row["model"]["data"]["package"] = json!(4);
        assert!(Tsm.import(&serde_json::to_vec(&record)?).is_err());
    }
    Ok(())
}
