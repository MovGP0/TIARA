use crate::{Export, Import, Macro, Tsm};
use serde_json::{Value, json};
use tiara_circuit::{
    package::{PackageId, PackageSelection, PadPermutation},
    schematic_document::{Point, Sheet},
};

fn fixture() -> Result<Value, Box<dyn std::error::Error>> {
    let mut inner = Sheet::default();
    let nested = inner.place("R", Point::new(0, 0));
    let mut data = serde_json::to_value(inner.project_document())?;
    data["native_classes"] = json!([[nested, 0x020a]]);
    let mut outer = Sheet::default();
    let top = outer.place("R", Point::new(0, 0));
    let id = outer.place("Macro", Point::new(10, 5));
    assert!(outer.set_macro_body(id, serde_json::from_value(data)?));
    let mut circuit = serde_json::to_value(outer.project_document())?;
    circuit["native_classes"] = json!([[top, 0x020a]]);
    Ok(json!({
        "format":"TIARA macro", "version":14, "circuit":circuit,
        "packageSelections":[
            {"path":[top], "class":0x020a, "component":"Demo","footprint":"Case1","unit":1},
            {"path":[id,nested], "class":0x020a, "component":"Demo","footprint":"Case2","unit":2,
                "permutations":[[["1","2"],["2","1"]],[["1","1"],["2","2"]]]}
        ]
    }))
}

#[test]
fn nested_selections_survive_even_when_sheet_local_numbers_repeat()
-> Result<(), Box<dyn std::error::Error>> {
    let source = fixture()?;
    let model = Tsm.import(&serde_json::to_vec(&source)?)?;
    let mut bytes = Vec::new();
    Tsm.export(&model, &mut bytes)?;
    let reloaded = Tsm.import(&bytes)?;
    let root = &reloaded.circuit;
    let body = root.macro_body(root.parts()[1].id).ok_or("missing sheet")?;
    assert_eq!(root.parts()[0].id, body.parts()[0].id);
    assert_eq!(
        root.parts()[0]
            .native_package()
            .ok_or("missing selection")?
            .footprint,
        "Case1"
    );
    let expected = PackageSelection {
        id: PackageId {
            component: "Demo".into(),
            footprint: "Case2".into(),
            unit: 2,
        },
        permutations: vec![
            PadPermutation {
                sources: [("1".into(), "2".into()), ("2".into(), "1".into())].into(),
            },
            PadPermutation {
                sources: [("1".into(), "1".into()), ("2".into(), "2".into())].into(),
            },
        ],
    };
    assert_eq!(body.parts()[0].native_package_selection(), Some(&expected));
    assert!(root.same_contents(&model.circuit));
    let json: Value = serde_json::from_slice(&bytes)?;
    assert_eq!(json["version"], 14);
    assert_eq!(json["packageSelections"], source["packageSelections"]);
    assert!(
        json["circuit"]["parts"][0]
            .get("packageSelection")
            .is_none()
    );
    Ok(())
}

#[test]
fn nested_selection_alone_requires_version_fourteen() -> Result<(), Box<dyn std::error::Error>> {
    let mut json = fixture()?;
    json["packageSelections"]
        .as_array_mut()
        .ok_or("no selections")?
        .remove(0);
    let model = Tsm.import(&serde_json::to_vec(&json)?)?;
    let mut bytes = Vec::new();
    Tsm.export(&model, &mut bytes)?;
    assert_eq!(serde_json::from_slice::<Value>(&bytes)?["version"], 14);
    for version in [4, 13] {
        json["version"] = version.into();
        assert!(Tsm.import(&serde_json::to_vec(&json)?).is_err());
    }
    Ok(())
}

#[test]
fn rejects_stale_owners_duplicate_locations_and_invalid_swaps()
-> Result<(), Box<dyn std::error::Error>> {
    let json = fixture()?;
    let invalid = [
        ("path", json!([])),
        ("path", json!([999])),
        ("class", json!(0x020b)),
        ("unit", json!(0)),
        ("footprint", json!("NOPCB")),
        ("component", json!("invalid(")),
        ("permutations", json!([[]])),
        ("permutations", json!([[["1", "1"], ["1", "1"]]])),
        ("permutations", json!([[["1", "2"], ["2", "2"]]])),
        ("permutations", json!([[["1", "2"], ["3", "1"]]])),
        ("packagePads", json!([["untrusted"]])),
    ];
    for index in 0..2 {
        for (field, value) in &invalid {
            let mut changed = json.clone();
            changed["packageSelections"][index][*field] = value.clone();
            assert!(
                Tsm.import(&serde_json::to_vec(&changed)?).is_err(),
                "{field} at {index}"
            );
        }
    }
    let mut duplicate = json.clone();
    duplicate["packageSelections"][1] = json["packageSelections"][0].clone();
    assert!(Tsm.import(&serde_json::to_vec(&duplicate)?).is_err());
    for scope in ["/circuit", "/circuit/macro_bodies/0/1"] {
        let mut changed = json.clone();
        let body = changed.pointer_mut(scope).ok_or("missing body")?;
        body["parts"][0]["kind"] = json!("C");
        assert!(Tsm.import(&serde_json::to_vec(&changed)?).is_err());
        let mut missing = json.clone();
        missing
            .pointer_mut(scope)
            .and_then(Value::as_object_mut)
            .ok_or("missing circuit")?
            .remove("native_classes");
        assert!(Tsm.import(&serde_json::to_vec(&missing)?).is_err());
    }
    Ok(())
}

#[test]
fn footprint_edits_keep_other_macro_instances_and_swaps_intact()
-> Result<(), Box<dyn std::error::Error>> {
    use tiara_circuit::schematic_document::FootprintChange;
    let mut model = Tsm.import(&serde_json::to_vec(&fixture()?)?)?;
    let id = model.circuit.parts()[0].id;
    let scope = model.circuit.parts()[1].id;
    let edit = |previous: &str| FootprintChange {
        id,
        previous: previous.into(),
        footprint: "SMD".into(),
    };
    let mut sheet = Sheet::holding(model.circuit);
    sheet.set_footprints(&[edit("Case1")])?;
    model.circuit = sheet.project_document();
    let mut bytes = vec![];
    Tsm.export(&model, &mut bytes)?;
    let saved = Tsm.import(&bytes)?.circuit;
    assert_eq!(saved.footprints().next().ok_or("row")?.footprint, "SMD");
    let mut nested = Sheet::holding(saved.macro_body(scope).ok_or("body")?.clone());
    assert!(nested.set_footprints(&[edit("Case2")]).is_err());
    assert_eq!(
        nested
            .document()
            .footprints()
            .next()
            .ok_or("nested")?
            .footprint,
        "Case2"
    );
    assert_eq!(
        nested.document().parts()[0]
            .native_package_selection()
            .ok_or("selection")?
            .permutations
            .len(),
        2
    );
    Ok(())
}

#[test]
fn native_resistor_without_package_still_exports_version_four()
-> Result<(), Box<dyn std::error::Error>> {
    let mut sheet = Sheet::default();
    let resistor = sheet.place("R", Point::new(0, 0));
    let mut data = serde_json::to_value(sheet.project_document())?;
    data["native_classes"] = serde_json::json!([[resistor, 0x020a]]);
    let model = Macro {
        circuit: serde_json::from_value(data)?,
        ..Macro::default()
    };
    let mut bytes = Vec::new();
    Tsm.export(&model, &mut bytes)?;
    let json: serde_json::Value = serde_json::from_slice(&bytes)?;
    assert_eq!(json["version"], 4);
    assert!(json.get("packageSelections").is_none());
    let reloaded = Tsm.import(&bytes)?;
    assert!(
        reloaded.circuit.parts()[0]
            .native_package_selection()
            .is_none()
    );
    assert!(reloaded.circuit.same_contents(&model.circuit));
    Ok(())
}

#[test]
fn older_probe_selections_keep_caption_derived_kinds_without_inventing_pins()
-> Result<(), Box<dyn std::error::Error>> {
    for (class, kind) in [(0x0222, "Out"), (0x0223, "I"), (0x0256, "TSC-0256")] {
        let mut source = fixture()?;
        source["circuit"]["native_classes"][0][1] = json!(class);
        source["circuit"]["parts"][0]["kind"] = json!(kind);
        source["packageSelections"][0]["class"] = json!(class);
        let model = Tsm.import(&serde_json::to_vec(&source)?)?;
        let part = &model.circuit.parts()[0];
        assert_eq!(part.kind, kind);
        assert!(part.pins.is_empty());
        assert_eq!(
            part.native_package().ok_or("lost package")?.footprint,
            "Case1"
        );
    }
    Ok(())
}
