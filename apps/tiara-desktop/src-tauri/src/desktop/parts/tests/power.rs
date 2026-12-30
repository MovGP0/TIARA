use super::*;
use tiara_circuit::device_catalogue::Entry;
use tiara_circuit::{
    netlist,
    schematic_document::{Document, Point, Sheet, WireKind},
    spice_netlist,
};

fn entry(file: &str, name: &str, unit: u16) -> Result<Entry, String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries")
        .join(file);
    let list = files::load(&path, None)?;
    let item = list
        .iter()
        .find(|item| item.name == name)
        .ok_or("missing symbol")?;
    placement(item, unit, 1)
}

pub(super) fn power(name: &str) -> Result<Entry, String> {
    entry("kicad/power.kicad_sym", name, 1)
}

pub(super) fn load(editor: &mut crate::Editor, path: &Path) -> Result<Document, String> {
    editor.save(path)?;
    Ok(tiara_core::macro_file::read(path)
        .map_err(|why| why.to_string())?
        .circuit)
}

#[test]
fn matching_values_join_only_scalar_power_wires() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("rails.tsm");
    let mut editor = crate::Editor::default();
    let vcc = power("VCC")?;
    let flag = power("PWR_FLAG")?;
    let mut points = vec![];
    let mut ids = vec![];
    for (i, symbol) in [&vcc, &vcc, &vcc, &flag, &flag].into_iter().enumerate() {
        let at = Point::new(
            10 + i32::try_from(i).map_err(|why| why.to_string())? * 10,
            10,
        );
        let state = editor.place_model(symbol, at)?;
        ids.push(state.parts[i].id);
        let to = Point::new(at.x, at.y + 3);
        editor.edit(if i == 2 {
            crate::Edit::Bus { from: at, to }
        } else {
            crate::Edit::Wire { from: at, to }
        })?;
        points.push(at);
    }
    let doc = load(&mut editor, &path)?;
    assert_eq!(netlist::nets(&doc).len(), 4);
    assert_eq!(netlist::connected_wires(&doc).len(), 4);
    assert_eq!(
        netlist::net_at(&doc, points[0]).ok_or("lost VCC")?.parts,
        ids[..2]
    );
    assert!(netlist::net_at(&doc, points[2]).ok_or("lost bus")?.is_a_bus);
    assert!(
        spice_netlist::of(&doc, "rails")
            .wanting
            .iter()
            .any(|e| e.contains("scalar wire"))
    );
    editor.edit(crate::Edit::Value {
        id: ids[1].number(),
        value: "Vcc".into(),
    })?;
    assert_eq!(netlist::nets(&load(&mut editor, &path)?).len(), 5);
    editor.edit(crate::Edit::Undo {})?;
    assert_eq!(netlist::nets(&load(&mut editor, &path)?).len(), 4);
    Ok(())
}

#[test]
fn cern_7420_supply_is_independent_of_coincident_inputs() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("gate.tsm");
    for (unit, input) in [(1, "5"), (2, "13")] {
        let gate = entry("cern/SchLib/Standard Logic.kicad_sym", "7420", unit)?;
        let mut editor = crate::Editor::default();
        let state = editor.place_model(&gate, Point::new(40, 40))?;
        let chip = &state.parts[0];
        let id = chip.id;
        assert_eq!(chip.pins.len(), 5);
        assert!(chip.pins.iter().all(|p| p.name != "14" && p.name != "7"));
        assert_eq!(
            chip.catalogue.as_ref().ok_or("identity")?.model_pins.len(),
            7
        );
        let from = chip
            .pin_places()
            .into_iter()
            .find(|(n, _)| *n == input)
            .ok_or("input")?
            .1;
        editor.edit(crate::Edit::Wire {
            from,
            to: Point::new(from.x - 3, from.y),
        })?;
        let doc = load(&mut editor, &path)?;
        assert_eq!(
            netlist::net_at(&doc, from).ok_or("missing input")?.pins,
            [(id, input.to_string())]
        );
        assert!(netlist::loose_pins(&doc).contains(&(id, "14".into())));
        assert!(
            spice_netlist::of(&doc, "unpowered")
                .wanting
                .iter()
                .any(|e| e.contains("14 has no wired VCC"))
        );
        assert!(
            tiara_core::rules_check::loose_pins(&doc)
                .iter()
                .any(|e| e.contains("VCC"))
        );
        let at = Point::new(10, 10);
        editor.place_model(&power("VCC")?, at)?;
        editor.edit(crate::Edit::Wire {
            from: at,
            to: Point::new(10, 15),
        })?;
        let gnd = Point::new(20, 10);
        editor.place_model(&power("GND")?, gnd)?;
        let wired = editor.edit(crate::Edit::Wire {
            from: gnd,
            to: Point::new(20, 15),
        })?;
        let doc = load(&mut editor, &path)?;
        assert_eq!(
            netlist::net_at(&doc, from).ok_or("lost input")?.pins,
            [(id, input.to_string())]
        );
        for (place, pad) in [(at, "14"), (gnd, "7")] {
            assert!(
                netlist::net_at(&doc, place)
                    .ok_or("supply")?
                    .pins
                    .contains(&(id, pad.into()))
            );
            assert!(!netlist::loose_pins(&doc).contains(&(id, pad.into())));
        }
        let reopened = crate::Editor::default().open(&path)?;
        assert_eq!(wired.parts, reopened.parts);
        assert_eq!(wired.symbols, reopened.symbols);
        assert!(netlist::missing_supplies(&doc, &netlist::nets(&doc)).is_empty());
        assert!(
            spice_netlist::of(&doc, "powered")
                .wanting
                .iter()
                .any(|e| e.contains("no verified SPICE binding"))
        );
        let nodes = tiara_core::rules_check::schematic_of(&doc).connectivity_source;
        assert!(
            nodes
                .iter()
                .any(|n| n.grounded && n.pins.iter().any(|p| p.name.ends_with(".7")))
        );
        assert!(nodes.iter().any(|n| !n.grounded
            && n.pins.iter().any(|p| p.name.ends_with(".14")
                && p.electrical_type == tiara_core::electrical_rules::PinElectricalType::Power)));
    }
    Ok(())
}

#[test]
fn timer_supplies_are_scoped_and_unwired_pads_remain_reported() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("timer.tsm");
    let mut editor = crate::Editor::default();
    for unit in 1..=2 {
        let timer = entry("cern/SchLib/Analog & Interface.kicad_sym", "NE556", unit)?;
        editor.place_model(&timer, Point::new(10, 30 * i32::from(unit)))?;
    }
    let doc = load(&mut editor, &path)?;
    let logical = netlist::nets(&doc);
    assert_eq!(logical.len(), 2);
    assert!(
        logical
            .iter()
            .all(|n| n.places.is_empty() && n.pins.len() == 2)
    );
    assert_eq!(netlist::missing_supplies(&doc, &logical).len(), 4);
    assert!(netlist::connected_wires(&doc).is_empty());
    let mut outer = Sheet::default();
    let at = Point::new(10, 10);
    let entry = power("VCC")?;
    let id = outer.place_catalogue(
        entry.identity(),
        at,
        vec![tiara_circuit::schematic_document::Pin::new(
            "1",
            Point::default(),
        )],
    );
    outer.draw_wire(at, Point::new(10, 15), WireKind::Wire);
    let block = outer.place_pinned("Macro", Point::new(30, 10), vec![]);
    assert!(outer.set_macro_body(block, doc));
    let outer = outer.document();
    let body = outer.macro_body(block).ok_or("missing child")?;
    assert_eq!(netlist::nets(body), logical);
    assert_eq!(netlist::net_at(outer, at).ok_or("parent")?.parts, [id]);
    Ok(())
}

#[test]
fn implicit_supply_tampering_is_rejected() -> Result<(), String> {
    let f = Fixture::new()?;
    let mut editor = crate::Editor::default();
    let timer = entry("cern/SchLib/Analog & Interface.kicad_sym", "NE556", 1)?;
    editor.place_model(&timer, Point::new(40, 40))?;
    let path = f.0.join("timer.tsm");
    editor.save(&path)?;
    let record: serde_json::Value =
        serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    assert_eq!(record["version"], 30);
    let base = "/circuit/parts/0/catalogue/symbol/Library/drawing/supplies/0/";
    for (field, val) in [
        ("hidden", serde_json::json!(false)),
        ("name", serde_json::json!("VDD")),
        ("number", serde_json::json!("1")),
        ("electrical", serde_json::json!("input")),
    ] {
        let mut bad = record.clone();
        *bad.pointer_mut(&format!("{base}{field}"))
            .ok_or("missing hidden pin")? = val;
        assert!(tiara_core::macro_file::decode(bad.to_string().as_bytes()).is_err());
    }
    let mut old = record;
    old["version"] = serde_json::json!(29);
    assert!(tiara_core::macro_file::decode(old.to_string().as_bytes()).is_err());
    Ok(())
}

#[test]
fn generated_numbers_and_local_labels_do_not_bind_global_inputs() -> Result<(), String> {
    let f = Fixture::new()?;
    f.write(
        "scope.kicad_sym",
        r#"(kicad_symbol_lib(version 20251024)
        (symbol "Gate"(symbol "Gate_1_1"
            (pin input line(at 0 0 0)(length 2.54)(name "A")(number "1"))
            (pin power_in line(at 0 0 0)(length 0)(hide yes)(name "N1")(number "2"))))
        (symbol "Local"(power local)(property "Value" "N1")(symbol "Local_1_1"
            (pin power_in line(at 0 0 0)(length 0)(name "")(number "1"))))
        (symbol "Global"(power)(property "Value" "N1")(symbol "Global_1_1"
            (pin power_in line(at 0 0 0)(length 0)(hide yes)(name "N1")(number "1")))))"#,
    )?;
    let items = files::load(&f.0.join("scope.kicad_sym"), None)?;
    let symbol = |name: &str| {
        placement(
            items
                .iter()
                .find(|p| p.name == name)
                .ok_or("missing symbol")?,
            1,
            1,
        )
    };
    let mut editor = crate::Editor::default();
    let at = Point::new(10, 10);
    let gate = editor.place_model(&symbol("Gate")?, at)?.parts[0].id;
    editor.place_model(&symbol("Local")?, at)?;
    editor.edit(crate::Edit::Wire {
        from: at,
        to: Point::new(10, 12),
    })?;
    let path = f.0.join("scope.tsm");
    let doc = load(&mut editor, &path)?;
    assert_eq!(netlist::nets(&doc)[0].name(), "N1");
    assert_eq!(netlist::loose_pins(&doc), [(gate, "2".to_owned())]);
    let remote = Point::new(20, 10);
    editor.place_model(&symbol("Global")?, remote)?;
    editor.edit(crate::Edit::Wire {
        from: remote,
        to: Point::new(20, 12),
    })?;
    let doc = load(&mut editor, &path)?;
    assert_eq!(netlist::nets(&doc).len(), 2);
    assert!(
        netlist::net_at(&doc, remote)
            .ok_or("global net")?
            .pins
            .contains(&(gate, "2".into()))
    );
    assert!(netlist::loose_pins(&doc).is_empty());
    Ok(())
}

fn check(document: &Document) -> tiara_core::electrical_rules::CheckReport {
    tiara_core::rules_check::check(
        document,
        &tiara_core::electrical_rules::ElectricalRulesSettings::built_in_defaults(),
    )
}

#[test]
fn missing_and_undriven_supplies_have_distinct_counted_errors() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("supply.tsm");
    let mut editor = crate::Editor::default();
    let gate = entry("cern/SchLib/Standard Logic.kicad_sym", "7420", 1)?;
    let id = editor.place_model(&gate, Point::new(40, 40))?.parts[0].id;
    let missing = check(&load(&mut editor, &path)?);
    assert_eq!(missing.packed_result, 1 + 2 * 100);
    assert!(
        missing
            .rows
            .iter()
            .any(|r| r.message.contains("pad 14 has no wired VCC supply")
                && r.metadata.as_deref() == Some("error"))
    );
    assert!(
        missing
            .rows
            .iter()
            .any(|r| r.message.contains("pad 7 has no wired GND supply"))
    );
    assert!(
        missing
            .rows
            .iter()
            .any(|r| r.message.contains("2 errors, 0 warnings"))
    );
    let vcc = Point::new(10, 10);
    for (name, at) in [
        ("VCC", vcc),
        ("GND", Point::new(20, 10)),
        ("PWR_FLAG", Point::new(30, 10)),
    ] {
        editor.place_model(&power(name)?, at)?;
        editor.edit(crate::Edit::Wire {
            from: at,
            to: Point::new(at.x, at.y + 4),
        })?;
    }
    let report = check(&load(&mut editor, &path)?);
    let no_drive: Vec<_> = report
        .rows
        .iter()
        .filter(|r| r.message.contains("no power driver"))
        .collect();
    assert_eq!(no_drive.len(), 1);
    assert!(no_drive[0].message.contains("VCC") && no_drive[0].message.contains("pad 14"));
    assert!(
        no_drive[0]
            .targets
            .iter()
            .any(|t| t.object.0 == u64::from(id.number()))
    );
    assert!(
        !report
            .rows
            .iter()
            .any(|r| r.message.contains("has no wired"))
    );
    editor.place_model(&power("PWR_FLAG")?, Point::new(10, 14))?;
    let flagged = check(&load(&mut editor, &path)?);
    assert!(
        !flagged
            .rows
            .iter()
            .any(|r| r.message.contains("no power driver"))
    );
    Ok(())
}

#[test]
fn tcr2ee_regulators_share_the_ic_prefix_and_sot553_pinout() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Regulator_Linear.kicad_sym");
    let items = files::load(&path, None)?;
    let mut matched = std::collections::BTreeSet::new();
    for item in &items {
        if !item.name.starts_with("TCR2EE") {
            continue;
        }
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(item.name.clone());
        };
        let name = &item.name;
        assert!(matched.insert(name.as_str()), "{name}");
        assert_eq!(symbol.field("Reference"), "U", "{name}");
        assert_eq!(symbol.field("Value"), name, "{name}");
        assert_eq!(
            symbol.field("Footprint"),
            "Package_TO_SOT_SMD:SOT-553",
            "{name}"
        );
        let terminals = [
            ("1", "CTRL", "input"),
            ("2", "GND", "power_in"),
            ("3", "VIN", "power_in"),
            ("4", "VOUT", "power_out"),
            ("5", "NC", "no_connect"),
        ];
        assert_eq!(symbol.pins.len(), terminals.len(), "{name}");
        for (number, label, role) in terminals {
            let pin = symbol
                .pins
                .iter()
                .find(|pin| pin.number == number)
                .ok_or_else(|| format!("{name} lacks pin {number}"))?;
            assert_eq!(pin.name, label, "{name} pin {number}");
            assert_eq!(pin.electrical, role, "{name} pin {number}");
        }
        placement(item, 1, 1)?;
    }
    assert_eq!(matched.len(), 20);
    Ok(())
}

#[test]
fn tps763_tps769_regulators_follow_ti_sot23_5_terminals() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Regulator_Linear.kicad_sym");
    let items = files::load(&path, None)?;
    let families = [
        (
            "TPS763",
            "150mA",
            "EN",
            ["01", "16", "18", "25", "27", "28", "30", "33", "38", "50"],
        ),
        (
            "TPS769",
            "100mA",
            "~{EN}",
            ["01", "12", "15", "18", "25", "27", "28", "30", "33", "50"],
        ),
    ];
    let expected: std::collections::BTreeSet<String> = families
        .iter()
        .flat_map(|(prefix, _, _, suffixes)| {
            suffixes
                .iter()
                .map(move |suffix| format!("{prefix}{suffix}"))
        })
        .collect();
    assert_eq!(expected.len(), 20);
    let mut matched = std::collections::BTreeSet::new();
    for item in &items {
        let name = &item.name;
        let Some(&(prefix, current, enable, _)) =
            families.iter().find(|family| name.starts_with(family.0))
        else {
            continue;
        };
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.clone());
        };
        assert!(matched.insert(name.clone()), "{name}");
        let suffix = name
            .strip_prefix(prefix)
            .ok_or_else(|| format!("{name} lacks {prefix}"))?;
        let fixed = suffix != "01";
        assert_eq!(symbol.field("Reference"), "U", "{name}");
        assert_eq!(symbol.field("Value"), name, "{name}");
        assert_eq!(
            symbol.field("Footprint"),
            "Package_TO_SOT_SMD:SOT-23-5",
            "{name}"
        );
        let description = symbol.field("Description");
        assert!(description.contains(current), "{name}: {description}");
        assert!(description.contains("SOT-23-5"), "{name}: {description}");
        if fixed {
            let tenths: u32 = suffix.parse().map_err(|error| format!("{name}: {error}"))?;
            let volts = format!("{}.{}V", tenths / 10, tenths % 10);
            assert!(description.contains(&volts), "{name}: {description}");
        } else {
            assert!(
                description.contains("variable") || description.contains("Adjustable"),
                "{name}: {description}"
            );
        }
        let (sense, sense_role) = if fixed {
            ("NC", "no_connect")
        } else {
            ("FB", "input")
        };
        let (input, output) = if prefix == "TPS763" {
            ("VIN", "VOUT")
        } else {
            ("IN", "OUT")
        };
        let terminals = [
            ("1", input, "power_in"),
            ("2", "GND", "power_in"),
            ("3", enable, "input"),
            ("4", sense, sense_role),
            ("5", output, "power_out"),
        ];
        assert_eq!(symbol.pins.len(), terminals.len(), "{name}");
        for (number, label, role) in terminals {
            let pin = symbol
                .pins
                .iter()
                .find(|pin| pin.number == number)
                .ok_or_else(|| format!("{name} lacks pin {number}"))?;
            assert_eq!(pin.name, label, "{name} pin {number}");
            assert_eq!(pin.electrical, role, "{name} pin {number}");
        }
        placement(item, 1, 1)?;
    }
    assert_eq!(matched, expected);
    Ok(())
}

#[test]
fn ld1117_and_ap1117_regulators_keep_pinout_package_and_datasheet() -> Result<(), String> {
    const AP: &str =
        "https://www.diodes.com/datasheet/download/AP1117%20%28Not%20Recommended%29.pdf";
    const ST: &str = "https://www.st.com/resource/en/datasheet/ld1117.pdf";
    const NAMES: [&str; 15] = [
        "AP1117-15",
        "AP1117-18",
        "AP1117-25",
        "AP1117-33",
        "AP1117-50",
        "AP1117-ADJ",
        "LD1117S12TR_SOT223",
        "LD1117S18TR_SOT223",
        "LD1117S25TR_SOT223",
        "LD1117S33TR_SOT223",
        "LD1117S50TR_SOT223",
        "LD1117V",
        "LD1117V18",
        "LD1117V33",
        "LD1117V50",
    ];
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Regulator_Linear.kicad_sym");
    let items = files::load(&path, None)?;
    for name in NAMES {
        let item = items
            .iter()
            .find(|item| item.name == name)
            .ok_or_else(|| format!("missing {name}"))?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.to_owned());
        };
        let adjustable = name == "LD1117V" || name.ends_with("ADJ");
        let (label, first) = if adjustable {
            ("ADJ", "input")
        } else {
            ("GND", "power_in")
        };
        assert_eq!(symbol.pins.len(), 3, "{name}");
        for (number, expected, role) in [
            ("1", label, first),
            ("2", "VO", "power_out"),
            ("3", "VI", "power_in"),
        ] {
            let pin = symbol
                .pins
                .iter()
                .find(|pin| pin.number == number)
                .ok_or_else(|| format!("{name} lacks pin {number}"))?;
            assert_eq!(pin.electrical, role, "{name} pin {number}");
            assert_eq!(pin.name, expected, "{name} pin {number}");
        }
        let package = if name.starts_with("LD1117V") {
            "Package_TO_SOT_THT:TO-220-3_Vertical"
        } else {
            "Package_TO_SOT_SMD:SOT-223-3_TabPin2"
        };
        assert_eq!(symbol.field("Footprint"), package, "{name}");
        let sheet = if name.starts_with("AP") { AP } else { ST };
        assert_eq!(symbol.field("Datasheet"), sheet, "{name}");
        if name == "LD1117V" {
            let description = symbol.field("Description");
            assert!(
                description.contains("Adjustable")
                    && description.contains("1.25V")
                    && !description.contains(" 25V"),
                "{name}: {description}"
            );
        }
        placement(item, 1, 1)?;
    }
    Ok(())
}

#[test]
fn ld1117v_pin_1_needs_power_drive_only_when_fixed() -> Result<(), String> {
    let f = Fixture::new()?;
    for (name, fixed) in [("LD1117V33", true), ("LD1117V", false)] {
        let path = f.0.join(format!("{name}.tsm"));
        let mut editor = crate::Editor::default();
        let reg = entry("kicad/Regulator_Linear.kicad_sym", name, 1)?;
        let placed = editor.place_model(&reg, Point::new(40, 30))?;
        let p = placed.parts.last().ok_or("regulator")?;
        let id = u64::from(p.id.number());
        for (number, at) in p.pin_places() {
            let other = match number {
                "1" => Point::new(at.x, at.y + 4),
                "3" => Point::new(at.x - 4, at.y),
                _ => continue,
            };
            editor.edit(crate::Edit::Wire {
                from: at,
                to: other,
            })?;
            if number == "3" {
                editor.place_model(&power("PWR_FLAG")?, other)?;
            }
        }
        let report = check(&load(&mut editor, &path)?);
        let no_drive: Vec<_> = report
            .rows
            .iter()
            .filter(|r| r.message.contains("no power driver"))
            .collect();
        assert_eq!(no_drive.len(), usize::from(fixed), "{name}");
        assert!(no_drive.iter().all(|r| r.message.contains("pad 1")
            && !r.message.contains("pad 3")
            && r.targets.iter().any(|t| t.object.0 == id)));
    }
    Ok(())
}

// Pin 1 is ADJ on the adjustable variants. Repeated labels are stacked pads.
fn regulator_terminals(name: &str) -> &'static [&'static str] {
    if name.starts_with("AMS1117CS") {
        &["GND", "VO", "VO", "VI", "NC", "VO", "VO", "NC"]
    } else if name.starts_with("LM1117LD-") {
        &["GND", "VI", "VI", "VI", "VO", "VO", "VO", "NC", "VO"]
    } else {
        &["GND", "VO", "VI"]
    }
}

fn check_regulator_footprints(name: &str, pattern: &str, footprint: &str) -> Result<(), String> {
    let filters = FootprintFilters::parse(pattern).map_err(|error| format!("{name}: {error}"))?;
    let (library, default) = footprint
        .split_once(':')
        .ok_or_else(|| format!("{name} lacks a library"))?;
    assert!(
        filters.matches(library, default),
        "{name} rejects {default}"
    );
    if default.starts_with("TO-220-") {
        for orientation in ["Vertical", "Horizontal_TabUp", "Horizontal_TabDown"] {
            assert!(
                filters.matches(library, &format!("TO-220-3_{orientation}")),
                "{name}"
            );
        }
        for bad in ["TO-220-2_Vertical", "TO-220-5_Horizontal_TabDown"] {
            assert!(!filters.matches(library, bad), "{name} accepts {bad}");
        }
    } else if name.starts_with("LM1117LD-") {
        assert!(
            filters.matches(library, "WSON-8-1EP_4x4mm_P0.8mm_EP2.2x3mm_ThermalVias"),
            "{name}"
        );
        assert!(
            !filters.matches(library, "WSON-8-1EP_4x4mm_P0.8mm_EP1.98x3mm"),
            "{name}"
        );
    } else if default == "TO-252-2" {
        assert!(!filters.matches(library, "TO-252-2_TabPin1"), "{name}");
        assert!(!filters.matches(library, "TO-252-3_TabPin4"), "{name}");
    } else if default.starts_with("SOIC-") {
        assert!(
            !filters.matches(library, "SOIC-8-1EP_3.9x4.9mm_P1.27mm_EP2.29x3mm"),
            "{name}"
        );
    } else {
        let (package, _) = default.rsplit_once('-').ok_or(default)?;
        assert!(!filters.matches(library, package), "{name}");
        for suffix in ["2_TabPin1", "3_TabPin4", "5_TabPin3", "6_TabPin3", "6", "8"] {
            let bad = format!("{package}-{suffix}");
            assert!(!filters.matches(library, &bad), "{name} accepts {bad}");
        }
    }
    Ok(())
}

#[test]
fn regulator_filters_match_terminal_counts_and_tab_numbers() -> Result<(), String> {
    const FAMILIES: [&str; 6] = ["AP1117", "LD1117", "AMS1117", "LM1117", "NCP1117", "TLV761"];
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Regulator_Linear.kicad_sym");
    let items = files::load(&path, None)?;
    let mut matched = std::collections::BTreeSet::new();
    for item in &items {
        let name = item.name.as_str();
        if !FAMILIES.iter().any(|family| name.starts_with(family)) {
            continue;
        }
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.to_owned());
        };
        assert!(matched.insert(name), "{name}");
        let terminals = regulator_terminals(name);
        assert_eq!(symbol.pins.len(), terminals.len(), "{name}");
        for (index, label) in terminals.iter().enumerate() {
            let number = (index + 1).to_string();
            let pin = symbol
                .pins
                .iter()
                .find(|pin| pin.number == number)
                .ok_or_else(|| format!("{name} lacks pin {number}"))?;
            let expected = if index == 0
                && (name.contains("-ADJ")
                    || matches!(name, "AMS1117" | "AMS1117CD" | "AMS1117CS" | "LD1117V"))
            {
                "ADJ"
            } else {
                *label
            };
            assert_eq!(pin.name, expected, "{name} pin {number}");
        }
        placement(item, 1, 1)?;
        check_regulator_footprints(
            name,
            symbol.field("ki_fp_filters"),
            symbol.field("Footprint"),
        )?;
        if matches!(name, "AMS1117CD" | "AMS1117CS" | "NCP1117-ADJ_SOT223") {
            let keywords = symbol.field("ki_keywords").to_ascii_lowercase();
            assert!(
                keywords.contains("adjustable")
                    && !keywords.contains("fixed")
                    && !keywords.contains("12v"),
                "{name}: {keywords}"
            );
        }
        if let Some(rest) = name.strip_prefix("NCP1117-")
            && let Some(voltage) = rest.strip_suffix("_TO252")
            && voltage != "ADJ"
        {
            let expected = format!("{voltage}V");
            let keywords = symbol.field("ki_keywords");
            assert!(
                keywords.split_whitespace().any(|token| token == expected),
                "{name}: ki_keywords {keywords:?} lacks exact voltage token {expected}"
            );
        }
        if name.starts_with("TLV761") {
            let description = symbol.field("Description");
            assert!(description.contains("2.5V...18V"), "{name}: {description}");
        }
    }
    assert_eq!(matched.len(), 79);
    Ok(())
}

#[test]
fn regulator_inputs_need_drive_and_outputs_conflict_even_with_a_flag() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("regulator.tsm");
    let mut editor = crate::Editor::default();
    let reg = entry("kicad/Regulator_Linear.kicad_sym", "L7805", 1)?;
    let vcc = power("VCC")?;
    let mut ids = Vec::new();
    for x in [30, 60] {
        let placed = editor.place_model(&reg, Point::new(x, 30))?;
        let p = placed.parts.last().ok_or("regulator")?;
        ids.push(u64::from(p.id.number()));
        for (number, at) in p.pin_places() {
            let other = match number {
                "1" => Point::new(at.x - 4, at.y),
                "2" => Point::new(at.x, at.y + 4),
                "3" => Point::new(at.x + 4, at.y),
                _ => return Err("unexpected L7805 pad".into()),
            };
            editor.edit(crate::Edit::Wire {
                from: at,
                to: other,
            })?;
            match number {
                "1" => {}
                "2" => {
                    editor.place_model(&power("GND")?, other)?;
                }
                _ => {
                    editor.place_model(&vcc, other)?;
                }
            }
        }
        let doc = load(&mut editor, &path)?;
        let report = check(&doc);
        let inputs: Vec<_> = report
            .rows
            .iter()
            .filter(|r| r.message.contains("no power driver"))
            .collect();
        assert_eq!(inputs.len(), ids.len());
        assert!(
            inputs
                .iter()
                .all(|r| r.message.contains("pad 1") && !r.message.contains("pad 2"))
        );
        if ids.len() == 1 {
            assert!(
                !report
                    .rows
                    .iter()
                    .any(|r| r.message.contains("conflicting power"))
            );
            let at = p
                .pin_places()
                .into_iter()
                .find(|(n, _)| *n == "3")
                .ok_or("output")?
                .1;
            let branch = Point::new(at.x + 4, at.y);
            let flag = Point::new(branch.x + 8, branch.y);
            editor.edit(crate::Edit::Wire {
                from: branch,
                to: flag,
            })?;
            editor.place_model(&power("PWR_FLAG")?, flag)?;
        } else {
            let row = report
                .rows
                .iter()
                .find(|r| r.message.contains("VCC has conflicting power outputs"))
                .ok_or("missing output conflict")?;
            assert_eq!(row.metadata.as_deref(), Some("error"));
            assert_eq!(
                row.targets.iter().map(|t| t.object.0).collect::<Vec<_>>(),
                ids
            );
        }
    }
    Ok(())
}

#[test]
fn voltage_sources_require_two_separate_nets_and_macro_ports_are_external() -> Result<(), String> {
    use tiara_circuit::schematic_document::Pin;
    let vcc = power("VCC")?;
    let driven = |sheet: &Sheet| {
        !check(sheet.document())
            .rows
            .iter()
            .any(|r| r.message.contains("no power driver"))
    };
    for kind in ["V", "VS", "VG", "R", "BlockPin"] {
        let mut sheet = Sheet::default();
        let at = Point::new(3, 3);
        let pin = || Pin::new("1", Point::default());
        sheet.place_catalogue(vcc.identity(), at, vec![pin()]);
        sheet.draw_wire(at, Point::new(6, 3), WireKind::Wire);
        assert!(!driven(&sheet));
        if kind == "BlockPin" {
            sheet.place_pinned(kind, at, vec![pin()]);
            assert!(driven(&sheet));
            continue;
        }
        sheet.place_pinned(kind, at, vec![pin(), Pin::new("2", Point::new(0, 6))]);
        assert!(!driven(&sheet));
        sheet.draw_wire(Point::new(3, 9), Point::new(6, 9), WireKind::Wire);
        assert_eq!(driven(&sheet), kind != "R");
        sheet.draw_wire(Point::new(6, 3), Point::new(6, 9), WireKind::Wire);
        assert!(!driven(&sheet));
    }
    Ok(())
}

#[test]
fn automatic_check_counts_supply_errors_once_and_selects_the_correct_instance() -> Result<(), String>
{
    let mut editor = crate::Editor::default();
    editor.change_rules_options(crate::RulesOptions {
        automatic: true,
        show_warnings: false,
        recurse: false,
    });
    let gate = entry("cern/SchLib/Standard Logic.kicad_sym", "7420", 1)?;
    let snapshot = editor.place_model(&gate, Point::new(40, 40))?;
    let id = snapshot.parts[0].id.number();
    let report = snapshot.rules.ok_or("automatic check")?;
    assert!(report.has_issues && report.show_window);
    assert!(report.summary.contains("2 errors"));
    for (pad, rail) in [("14", "VCC"), ("7", "GND")] {
        assert!(!report.rows.iter().any(|r| {
            r.message
                .contains(&format!("pin {pad} is joined to nothing"))
        }));
        let found: Vec<_> = report
            .rows
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                r.message
                    .contains(&format!("pad {pad} has no wired {rail}"))
            })
            .collect();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].1.kind, "error");
        assert_eq!(
            editor
                .select_rules_result(&report.session, found[0].0)?
                .selected,
            [id]
        );
    }
    assert!(
        report
            .rows
            .iter()
            .any(|r| r.message.contains("pin 5 is joined to nothing"))
    );
    Ok(())
}

#[test]
fn recursive_check_keeps_drivers_and_targets_local_to_each_macro_instance() -> Result<(), String> {
    use tiara_core::macro_file;
    let f = Fixture::new()?;
    let path = f.0.join("scopes.tsm");
    let mut child = crate::Editor::default();
    let gate = entry("cern/SchLib/Standard Logic.kicad_sym", "7420", 1)?;
    let id = child.place_model(&gate, Point::new(40, 40))?.parts[0]
        .id
        .number();
    let wire = Point::new(10, 10);
    let flag = Point::new(10, 14);
    let marker = child.place_model(&power("VCC")?, wire)?.parts[1]
        .id
        .number();
    child.edit(crate::Edit::Wire {
        from: wire,
        to: flag,
    })?;
    let mut sheet = Sheet::default();
    let block = sheet.place("Macro", Point::new(10, 10));
    assert!(sheet.set_macro_body(block, load(&mut child, &path)?));
    child.place_model(&power("PWR_FLAG")?, flag)?;
    let supplied = sheet.place("Macro", Point::new(30, 10));
    assert!(sheet.set_macro_body(supplied, load(&mut child, &path)?));
    macro_file::write(
        &path,
        &macro_file::Macro {
            circuit: sheet.project_document(),
            ..macro_file::Macro::default()
        },
    )
    .map_err(|why| why.to_string())?;
    let mut editor = crate::Editor::default();
    editor.open(&path)?;
    assert!(
        !editor
            .check_rules()
            .rows
            .iter()
            .any(|r| r.message.contains("no power driver"))
    );
    editor.change_rules_options(crate::RulesOptions {
        recurse: true,
        ..crate::RulesOptions::default()
    });
    let report = editor.check_rules();
    let found: Vec<_> = report
        .rows
        .iter()
        .enumerate()
        .filter(|(_, row)| row.message.contains("VCC has no power driver"))
        .collect();
    assert_eq!(found.len(), 1);
    let (index, row) = found[0];
    assert_eq!(row.kind, "error");
    assert_eq!(row.path, [block.number()]);
    assert_eq!(row.ids, [id, marker]);
    let selected = editor.select_rules_result(&report.session, index)?;
    assert_eq!(selected.macro_depth, 1);
    assert!(!selected.modified);
    assert_eq!(selected.selected, [id, marker]);
    Ok(())
}

#[test]
fn hidden_supply_stack_uses_the_rail_even_over_a_signal() -> Result<(), String> {
    let f = Fixture::new()?;
    f.write(
        "rails.kicad_sym",
        r#"(kicad_symbol_lib(version 20251024)(symbol "Chip"
      (symbol "Chip_1_1"
        (pin input line(at 0 0 0)(length 2.54)(name "A")(number "1"))
        (pin power_in line(at 0 0 0)(length 0)(hide yes)(name "VCC")(number "[2-4,9]")))))"#,
    )?;
    let items = files::load(&f.0.join("rails.kicad_sym"), None)?;
    let mut editor = crate::Editor::default();
    let from = Point::new(10, 10);
    let chip = editor.place_model(&placement(&items[0], 1, 1)?, from)?;
    let id = chip.parts[0].id;
    let path = f.0.join("rails.tsm");
    editor.edit(crate::Edit::Wire {
        from,
        to: Point::new(10, 15),
    })?;
    let doc = load(&mut editor, &path)?;
    let supply = ["2", "3", "4", "9"].map(|n| (id, n.to_owned()));
    // They form one implicit net, still missing a physical power label.
    let nets = netlist::nets(&doc);
    assert!(
        nets.iter()
            .any(|net| net.places.is_empty() && net.pins == supply)
    );
    assert_eq!(netlist::missing_supplies(&doc, &nets).len(), 4);
    let rail = Point::new(20, 10);
    editor.place_model(&power("VCC")?, rail)?;
    let state = editor.edit(crate::Edit::Wire {
        from: rail,
        to: Point::new(20, 15),
    })?;
    let doc = load(&mut editor, &path)?;
    assert_eq!(
        netlist::net_at(&doc, from).ok_or("signal")?.pins,
        [(id, "1".into())]
    );
    let vcc = netlist::net_at(&doc, rail).ok_or("rail")?;
    assert!(supply.iter().all(|pad| vcc.pins.contains(pad)));
    assert!(netlist::missing_supplies(&doc, &netlist::nets(&doc)).is_empty());
    assert!(netlist::loose_pins(&doc).is_empty());
    assert_eq!(crate::Editor::default().open(&path)?.parts, state.parts);
    Ok(())
}
