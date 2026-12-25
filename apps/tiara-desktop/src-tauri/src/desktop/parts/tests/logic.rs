use super::{Fixture, files, placement};
use std::path::Path;
use tiara_circuit::{library_symbol, schematic_document::Point};
use tiara_parts::drawing::{Drawing, Geometry};

// Function, output shape, number of units and inputs per unit are independent
// of the selected drawing. Recheck both styles after a library-free reload.
#[test]
fn standard_logic_units_keep_their_function_and_connections() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/cern/SchLib/Standard Logic.kicad_sym");
    let items = files::load(&path, None)?;
    let saved = f.0.join("logic.tsm");
    for (mark, shape, units, inputs, names) in [
        ("&", "line", 4, 2, "4081 7408"),
        ("&", "line", 3, 3, "4073 7411"),
        ("&", "line", 2, 4, "4082 7421"),
        ("&", "line", 2, 2, "742G08"),
        ("&", "line", 1, 2, "741G08 NC7S08 NC7S08L6X"),
        ("&", "line", 1, 3, "741G11"),
        ("&", "inverted", 4, 2, "4011 7400"),
        ("&", "inverted", 3, 3, "4023 7410"),
        ("&", "inverted", 2, 4, "4012 7420"),
        ("&", "inverted", 2, 2, "742G00"),
        ("&", "inverted", 1, 2, "741G00 NC7S00L6X"),
        ("&", "inverted", 1, 8, "7430"),
        ("≥1", "line", 4, 2, "4071 7432 7411032"),
        ("≥1", "line", 3, 3, "4075"),
        ("≥1", "line", 2, 4, "4072"),
        ("≥1", "line", 2, 2, "742G32"),
        ("≥1", "line", 1, 2, "741G32 BU4S71G2 NC7S32"),
        ("≥1", "line", 1, 3, "741G332"),
        ("≥1", "inverted", 4, 2, "4001 7402"),
        ("≥1", "inverted", 3, 3, "4025 7427"),
        ("≥1", "inverted", 2, 4, "4002"),
        ("≥1", "inverted", 2, 2, "742G02"),
        ("≥1", "inverted", 1, 2, "741G02 NC7S02"),
        ("≥1", "inverted", 1, 3, "741G27"),
        ("=1", "line", 4, 2, "4030 7486"),
        ("=1", "line", 2, 2, "742G86"),
        ("=1", "line", 1, 2, "741G86"),
        ("=1", "inverted", 4, 2, "4077"),
        ("1", "inverted", 6, 1, "4049 4069 7404"),
        ("1", "line", 2, 1, "NC7WV16"),
    ] {
        for name in names.split_whitespace() {
            let item = items
                .iter()
                .find(|p| p.name == name)
                .ok_or_else(|| format!("Missing {name}"))?;
            for unit in 1..=units {
                let mut original = None;
                for style in [1, 2] {
                    let entry = placement(item, unit, style)?;
                    let mut editor = crate::Editor::default();
                    let state = editor.place_model(&entry, Point::new(40, 40))?;
                    editor.save(&saved)?;
                    let restored = crate::Editor::default().open(&saved)?;
                    assert_eq!(restored.parts, state.parts, "{name} unit {unit}");
                    let part = &restored.parts[0];
                    let body = library_symbol::embedded(part).ok_or("lost gate body")?;
                    assert_eq!(body.style, style);
                    verify_body(body, mark, shape, inputs);
                    let wiring = (&part.pins, &body.pins, &body.supplies);
                    if let Some((pins, pads, power)) = &original {
                        assert_eq!(wiring, (pins, pads, power), "{name} unit {unit}");
                    } else {
                        original =
                            Some((part.pins.clone(), body.pins.clone(), body.supplies.clone()));
                    }
                    if name == "NC7WV16" {
                        let output = if unit == 1 { "6" } else { "4" };
                        verify_output(&saved, output)?;
                    }
                }
            }
        }
    }
    Ok(())
}

fn verify_body(body: &Drawing, mark: &str, shape: &str, inputs: usize) {
    assert_eq!(body.pins.len(), inputs + 1);
    assert_eq!(
        body.pins
            .iter()
            .filter(|pin| pin.electrical == "input")
            .count(),
        inputs
    );
    assert!(
        body.pins
            .iter()
            .any(|pin| pin.electrical == "output" && pin.shape == shape)
    );
    assert!(!body.supplies.is_empty());
    assert!(
        body.supplies
            .iter()
            .all(|p| p.hidden && p.electrical == "power_in")
    );
    let graphics = &body.artwork.graphics;
    if body.style == 1 {
        assert!(
            graphics
                .iter()
                .any(|g| matches!(g.geometry, Geometry::Polyline { .. }))
        );
        return;
    }
    assert!(
        graphics
            .iter()
            .any(|g| matches!(&g.geometry, Geometry::Text { label } if label.value == mark))
    );
    let border = graphics.iter().find_map(|g| match g.geometry {
        Geometry::Rectangle { start, end } => Some((start, end)),
        _ => None,
    });
    let Some(([left, top], [right, bottom])) = border else {
        panic!("missing IEC rectangle")
    };
    for pin in &body.pins {
        let [x, y] = pin.position_nm;
        assert!(y > bottom && y < top);
        if pin.electrical == "input" {
            assert_eq!(x + pin.length_nm, left);
        } else {
            assert_eq!(x - pin.length_nm, right);
        }
    }
}

// Both NC7WV16 outputs can source and sink. Check the classification the
// rules engine actually sees on a wire, including after a draft reload.
fn verify_output(path: &Path, pad: &str) -> Result<(), String> {
    use tiara_core::electrical_rules::PinElectricalType;
    let mut editor = crate::Editor::default();
    let snapshot = editor.open(path)?;
    let from = snapshot.parts[0]
        .pin_places()
        .into_iter()
        .find(|(number, _)| *number == pad)
        .ok_or("missing output")?
        .1;
    editor.edit(crate::Edit::Wire {
        from,
        to: Point::new(from.x + 3, from.y),
    })?;
    editor.save(path)?;
    let doc = tiara_core::macro_file::read(path)
        .map_err(|why| why.to_string())?
        .circuit;
    let check = tiara_core::rules_check::schematic_of(&doc);
    let [node] = check.connectivity_source.as_slice() else {
        return Err("expected one output wire".into());
    };
    let [pin] = node.pins.as_slice() else {
        return Err("expected one output pad".into());
    };
    assert_eq!(pin.electrical_type, PinElectricalType::Output);
    Ok(())
}

// CERN short names point to specific orderable variants. Number the expected
// terminals in package order, including hidden rails and no-connects.
#[test]
fn tinylogic_packages_retain_pin_identity_and_polarity() -> Result<(), String> {
    let single = "NC IN GND OUT VCC";
    let dual = "IN GND IN OUT VCC OUT";
    check_logic_packages(&[
        ("NC7S04", single, "output", "4"),
        ("NC7S05", single, "open_collector", "4"),
        ("NC7S14", single, "output", "4"),
        ("NC7S17", single, "output", ""),
        ("NC7S34", single, "output", ""),
        (
            "NC7S74",
            "CK D ~{Q} GND Q ~{CLR} ~{PR} VCC",
            "output",
            "3 6 7",
        ),
        ("NC7SZ125", "~{OE} A GND Y VCC", "tri_state", "1"),
        ("NC7SZ157", "I1 GND I0 Z VCC S", "output", ""),
        ("NC7SZ175", "CP GND D Q VCC ~{C}", "output", "6"),
        ("NC7SZ66P5X", "A B GND OE VCC", "", ""),
        ("NC7W07", dual, "open_collector", ""),
        ("NC7W14", dual, "output", "4 6"),
        (
            "NC7WZ125",
            "~{OE} A Y GND A Y ~{OE} VCC",
            "tri_state",
            "1 7",
        ),
    ])
}

#[test]
fn single_gate_packages_retain_pin_identity_and_polarity() -> Result<(), String> {
    let single = "NC IN GND OUT VCC";
    check_logic_packages(&[
        ("741G04", single, "output", "4"),
        ("741G05", single, "open_collector", "4"),
        ("741G06", single, "open_collector", "4"),
        ("741G07", single, "open_collector", ""),
        (
            "741G123",
            "~{A} B ~{CLR} GND Q CX CX/RX VCC",
            "output",
            "1 3",
        ),
        ("741G125", "~{G} IN GND OUT VCC", "tri_state", "1"),
        ("741G126", "G IN GND OUT VCC", "tri_state", ""),
        ("741G132", "A B GND Y VCC", "output", "4"),
        (
            "741G139",
            "A B ~{Y3} GND ~{Y2} ~{Y1} ~{Y0} VCC",
            "output",
            "3 5 6 7",
        ),
        ("741G14", single, "output", "4"),
        ("741G17", single, "output", ""),
        ("741G175", "CLK GND D Q VCC ~{CLR}", "output", "6"),
        ("741G17_a", "NC IN GND OUT NC VCC", "output", ""),
        ("741G18", "S GND A 2Y VCC 1Y", "tri_state", ""),
        ("741G19", "A GND ~{E} ~{Y1} VCC ~{Y0}", "output", "3 4 6"),
        ("741G240", "~{OE} A GND Y VCC", "tri_state", "1 4"),
        ("741G373", "LE GND D Q VCC ~{OE}", "tri_state", "6"),
        ("741G38", "A B GND Y VCC", "open_collector", "4"),
        ("741G57", "B GND A Y VCC C", "output", "3"),
        ("741G66", "A B GND C VCC", "", ""),
        (
            "741G74",
            "CP D ~{Q} GND Q ~{RD} ~{SD} VCC",
            "output",
            "3 6 7",
        ),
        (
            "741G74_a",
            "CLK D ~{Q} GND Q ~{CLR} ~{PRE} VCC",
            "output",
            "3 6 7",
        ),
        ("741G80", "D CLK GND ~{Q} VCC", "output", "4"),
        ("741G97", "IN1 GND IN0 Y VCC IN2", "output", ""),
        ("741G98", "IN1 GND IN0 Y VCC IN2", "output", "4"),
        ("741G99", "~{OE} A B GND C D Y VCC", "tri_state", "1"),
    ])
}

#[test]
fn translators_switches_and_multi_gate_packages_keep_channel_assignments() -> Result<(), String> {
    let single = "NC IN GND OUT VCC";
    let dual = "IN GND IN OUT VCC OUT";
    let triple = "IN OUT IN GND OUT IN OUT VCC";
    let hex = "IN OUT IN OUT IN OUT GND OUT IN OUT IN OUT IN VCC";
    check_logic_packages(&[
        ("741T125", "~{G} IN GND OUT VCC", "tri_state", "1"),
        ("741T34_a", "VCCA A GND B VCCB", "output", ""),
        ("741T45", "VCCA GND A B DIR VCCB", "", ""),
        ("741T87", "A B GND Y VCC", "output", "4"),
        ("742G04", dual, "output", "4 6"),
        ("742G07", dual, "open_collector", ""),
        ("742G126", "1OE 1A 2Y GND 2A 1Y 2OE VCC", "tri_state", ""),
        ("742G157", "A B ~{Y} GND Y ~{A}/B ~{G} VCC", "output", "3 7"),
        ("742G17", dual, "output", ""),
        ("742G241", "~{OE} A Y GND A Y OE VCC", "tri_state", "1"),
        ("742G38", "A B Y GND A B Y VCC", "open_collector", "3 7"),
        (
            "742G80",
            "1CLK 1D 2~{Q} GND 2CLK 2D 1~{Q} VCC",
            "output",
            "3 7",
        ),
        ("743G14", triple, "output", "2 5 7"),
        ("743G17", triple, "output", ""),
        ("746G17", hex, "output", ""),
        (
            "746G17_a",
            "1A 1Y 2A 2Y 3A 3Y GND 4Y 4A 5Y 5A 6Y 6A VCC",
            "output",
            "",
        ),
        ("74CB3T1G125", "~{OE} A GND B VCC", "", "1"),
        ("BU4S584G2", single, "output", "4"),
        (
            "NL27WZ125",
            "~{OE} A Y GND A Y ~{OE} VCC",
            "tri_state",
            "1 7",
        ),
        ("NL27WZ17", dual, "output", ""),
        ("TC4S66F", "IN/OUT OUT/IN VSS CONT VDD", "", ""),
        ("TC7S04F", single, "output", "4"),
        ("V1G66", "Y Z GND E VCC", "passive", ""),
        ("V2G66", "Z Y E GND Z Y E VCC", "passive", ""),
    ])
}

#[test]
fn shared_logic_packages_keep_physical_channels_and_exposed_pads() -> Result<(), String> {
    let hex = "IN OUT IN OUT IN OUT GND OUT IN OUT IN OUT IN VCC";
    let cmos = "IN OUT IN OUT IN OUT VSS OUT IN OUT IN OUT IN VDD";
    let nand = "A B ~{O} A B ~{O} GND ~{O} A B ~{O} A B VCC";
    let switch = "Y Z Z Y E E GND Y Z Z Y E E VCC";
    let combined = "1~{OE} 1A 1Y 2~{OE} 2A 2Y GND 3Y 3A 3~{OE} 4Y 4A 4~{OE} VCC";
    let split = "~{G} IN OUT ~{G} IN OUT GND OUT IN ~{G} OUT IN ~{G} VCC";
    let nine = "IN IN IN IN IN IN IN IN IN GND OUT OUT OUT OUT OUT OUT OUT OUT OUT VCC";
    let driver = "A B Y GND Y A B VCC";
    let inv = "2 4 6 8 10 12";
    let open = "open_collector";
    check_logic_packages(&[
        ("40106", cmos, "output", inv),
        (
            "4016",
            "IN/OUT OUT/IN IN/OUT OUT/IN CONTB CONTC VSS IN/OUT OUT/IN OUT/IN IN/OUT CONTD CONTA VDD",
            "passive",
            "",
        ),
        (
            "4041",
            "O1 ~{O1} I1 O2 ~{O2} I2 VSS O3 ~{O3} I3 O4 ~{O4} I4 VDD",
            "output",
            "2 5 9 12",
        ),
        (
            "4050",
            "VDD OUT IN OUT IN OUT IN VSS IN OUT IN OUT NC IN OUT NC",
            "output",
            "",
        ),
        ("4066", switch, "passive", ""),
        ("4066_a", "Y Z Z Y E E VSS Y Z Z Y E E VDD", "passive", ""),
        (
            "4093",
            "IN1 IN2 ~{OUT} ~{OUT} IN1 IN2 VSS IN1 IN2 ~{OUT} ~{OUT} IN1 IN2 VDD",
            "output",
            "3 4 10 11",
        ),
        ("4584", hex, "output", inv),
        (
            "7404BQ",
            "A ~{O} A ~{O} A ~{O} GND ~{O} A ~{O} A ~{O} A VCC EP",
            "output",
            inv,
        ),
        ("7405", hex, open, inv),
        ("7406", hex, open, inv),
        ("7407", hex, open, ""),
        ("7409", "A B Y A B Y GND Y A B Y A B VCC", open, ""),
        ("741005", hex, open, inv),
        ("741035", hex, open, ""),
        ("74125", combined, "tri_state", "1 4 10 13"),
        (
            "74125RGY",
            &format!("{combined} EP"),
            "tri_state",
            "1 4 10 13",
        ),
        (
            "74125RGY_a",
            &format!("{split} EP"),
            "tri_state",
            "1 4 10 13",
        ),
        ("74125_a", split, "tri_state", "1 4 10 13"),
        (
            "74128",
            "Y A B Y A B GND A B Y A B Y VCC",
            "output",
            "1 4 10 13",
        ),
        ("74132", nand, "output", "3 6 8 11"),
        ("7414", hex, "output", inv),
        ("7414ABQ", &format!("{hex} EP"), "output", inv),
        (
            "743037",
            "A B Q GND GND Q A B Q A B VCC VCC A B Q",
            "output",
            "3 6 9 16",
        ),
        ("7438", nand, open, "3 6 8 11"),
        (
            "7486ABQ",
            "A B Y A B Y GND Y A B Y A B VCC EP",
            "output",
            "",
        ),
        ("749151", nine, "output", ""),
        ("749152", nine, "output", "11 12 13 14 15 16 17 18 19"),
        ("75451", driver, open, ""),
        ("75452", driver, open, "3 5"),
        ("75453", driver, open, ""),
        ("75471", driver, open, ""),
        ("75472", driver, open, "3 5"),
        ("SN74HCS05D", hex, open, inv),
        ("SN74LVC07ARGY", &format!("{hex} EP"), open, ""),
    ])
}

// Each row lists the exposed package pads for one independently placeable unit.
fn channel_pads(model: &str) -> &'static [&'static [&'static str]] {
    match model {
        "NC7W07" | "NC7W14" | "742G04" | "742G07" | "742G17" | "NL27WZ17" => {
            &[&["1", "6"], &["3", "4"]]
        }
        "NC7WZ125" | "742G126" | "742G241" | "NL27WZ125" => &[&["1", "2", "6"], &["3", "5", "7"]],
        "742G38" | "742G80" | "V2G66" => &[&["1", "2", "7"], &["3", "5", "6"]],
        "743G14" | "743G17" => &[&["1", "7"], &["3", "5"], &["2", "6"]],
        "4016" | "4066" | "4066_a" => &[
            &["1", "2", "13"],
            &["3", "4", "5"],
            &["6", "8", "9"],
            &["10", "11", "12"],
        ],
        "4041" | "4093" | "7409" | "74125_a" | "74128" | "74132" | "7438" => &[
            &["1", "2", "3"],
            &["4", "5", "6"],
            &["8", "9", "10"],
            &["11", "12", "13"],
        ],
        "74125RGY_a" | "7486ABQ" => &[
            &["1", "2", "3", "15"],
            &["4", "5", "6"],
            &["8", "9", "10"],
            &["11", "12", "13"],
        ],
        "7404BQ" | "7414ABQ" | "SN74LVC07ARGY" => &[
            &["1", "2", "15"],
            &["3", "4"],
            &["5", "6"],
            &["8", "9"],
            &["10", "11"],
            &["12", "13"],
        ],
        "4050" => &[
            &["2", "3"],
            &["4", "5"],
            &["6", "7"],
            &["9", "10"],
            &["11", "12"],
            &["14", "15"],
        ],
        "743037" => &[
            &["1", "2", "3"],
            &["6", "7", "8"],
            &["9", "10", "11"],
            &["14", "15", "16"],
        ],
        "749151" | "749152" => &[
            &["1", "19"],
            &["2", "18"],
            &["3", "17"],
            &["4", "16"],
            &["5", "15"],
            &["6", "14"],
            &["7", "13"],
            &["8", "12"],
            &["9", "11"],
        ],
        "75451" | "75452" | "75453" | "75471" | "75472" => &[&["1", "2", "3"], &["5", "6", "7"]],
        "40106" | "4584" | "7405" | "7406" | "7407" | "741005" | "741035" | "7414"
        | "SN74HCS05D" | "746G17" => &[
            &["1", "2"],
            &["3", "4"],
            &["5", "6"],
            &["8", "9"],
            &["10", "11"],
            &["12", "13"],
        ],
        _ => &[],
    }
}

fn package_role<'a>(model: &str, label: &str, outputs: &'a str) -> &'a str {
    match label {
        "VCC" | "GND" | "VDD" | "VSS" | "VCCA" | "VCCB" => "power_in",
        "NC" => "no_connect",
        "A" | "B" if matches!(model, "NC7SZ66P5X" | "741G66" | "74CB3T1G125") => "passive",
        "A" | "B" if model == "741T45" => "bidirectional",
        "B" if model == "741T34_a" => outputs,
        "EP" | "CX" | "CX/RX" | "IN/OUT" | "OUT/IN" => "passive",
        "O1" | "O2" | "O3" | "O4" | "~{O1}" | "~{O2}" | "~{O3}" | "~{O4}" | "~{O}" | "~{OUT}"
        | "1Y" | "2Y" | "3Y" | "4Y" | "5Y" | "6Y" | "~{Y0}" | "~{Y1}" | "~{Y2}" | "~{Y3}" | "Y"
        | "~{Y}" | "Z" | "OUT" | "Q" | "~{Q}" | "1~{Q}" | "2~{Q}" => outputs,
        _ => "input",
    }
}

fn check_logic_packages(cases: &[(&str, &str, &str, &str)]) -> Result<(), String> {
    let f = Fixture::new()?;
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/cern/SchLib/Standard Logic.kicad_sym");
    let items = files::load(&path, None)?;
    let saved = f.0.join("tinylogic.tsm");
    for &(model, pinout, outputs, bubbles) in cases {
        let hidden_rails = !matches!(
            model,
            "741G123"
                | "741G175"
                | "741G18"
                | "741G19"
                | "741G373"
                | "741G57"
                | "741G66"
                | "741G97"
                | "741G98"
                | "741G99"
                | "741T34_a"
                | "741T45"
                | "742G157"
                | "746G17_a"
                | "74CB3T1G125"
                | "74125"
                | "74125RGY"
        );
        let item = items.iter().find(|p| p.name == model).ok_or(model)?;
        let super::Asset::Symbol(symbol) = &item.asset else {
            return Err(model.into());
        };
        let channels = channel_pads(model);
        let units = u16::try_from(channels.len().max(1)).map_err(|e| e.to_string())?;
        for unit in 1..=units {
            let mut original = None;
            for style in [1, 2] {
                let pins = symbol
                    .pins
                    .iter()
                    .filter(|p| p.style == 0 || p.style == style)
                    .collect::<Vec<_>>();
                assert_eq!(pins.len(), pinout.split_whitespace().count(), "{model}");
                for (idx, label) in pinout.split_whitespace().enumerate() {
                    let pad = (idx + 1).to_string();
                    let p = pins.iter().find(|p| p.number == pad).ok_or(model)?;
                    assert_eq!(p.name, label, "{model} pad {pad}");
                    let role = package_role(model, label, outputs);
                    assert_eq!(p.electrical, role, "{model} pad {pad}");
                    assert_eq!(
                        p.hidden,
                        label == "NC" || hidden_rails && role == "power_in"
                    );
                    if style == 2 {
                        assert_eq!(
                            p.shape == "inverted",
                            bubbles.split_whitespace().any(|number| number == pad),
                            "{model} {pad}"
                        );
                        assert_eq!(
                            p.shape == "clock",
                            matches!(label, "CP" | "CK" | "CLK" | "1CLK" | "2CLK")
                        );
                    }
                }
                let mut editor = crate::Editor::default();
                let state =
                    editor.place_model(&placement(item, unit, style)?, Point::new(80, 80))?;
                editor.save(&saved)?;
                let restored = crate::Editor::default().open(&saved)?;
                assert_eq!(restored.parts, state.parts);
                let part = &restored.parts[0];
                let body = library_symbol::embedded(part).ok_or(model)?;
                assert_eq!(body.style, style);
                assert_eq!(
                    body.supplies.len(),
                    if model == "743037" {
                        4
                    } else if hidden_rails {
                        2
                    } else {
                        0
                    },
                    "{model}"
                );
                let pads = part
                    .pin_places()
                    .into_iter()
                    .map(|(n, at)| (n.to_owned(), at))
                    .collect::<Vec<_>>();
                if let Some(selected) = channels.get(usize::from(unit - 1)) {
                    assert_eq!(pads.len(), selected.len(), "{model} channel {unit}");
                    assert!(
                        pads.iter().all(|(n, _)| selected.contains(&n.as_str())),
                        "{model} channel {unit}"
                    );
                }
                assert_eq!(original.get_or_insert_with(|| pads.clone()), &pads);
            }
        }
    }
    Ok(())
}

#[test]
fn tinylogic_push_pull_can_drive_a_bus_switch_but_not_another_output() -> Result<(), String> {
    use tiara_core::{electrical_rules::ElectricalRulesSettings, rules_check};
    let f = Fixture::new()?;
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/cern/SchLib/Standard Logic.kicad_sym");
    let items = files::load(&path, None)?;
    let saved = f.0.join("tiny-bus.tsm");
    for style in [1, 2] {
        let entry = |name| {
            placement(
                items
                    .iter()
                    .find(|p| p.name == name)
                    .ok_or("missing gate")?,
                1,
                style,
            )
        };
        for (model, pad, conflict) in [("NC7SZ66P5X", "1", false), ("NC7S04", "4", true)] {
            let mut editor = crate::Editor::default();
            editor.place_model(&entry("NC7S34")?, Point::new(60, 60))?;
            let state = editor.place_model(&entry(model)?, Point::new(140, 60))?;
            let endpoint = |idx: usize, number: &str| {
                state.parts[idx]
                    .pin_places()
                    .into_iter()
                    .find(|(n, _)| *n == number)
                    .map(|(_, at)| at)
                    .ok_or("missing terminal")
            };
            let from = endpoint(0, "4")?;
            let to = endpoint(1, pad)?;
            // Go around the second part so an output-to-output test never
            // crosses the input on its left edge.
            let upper_left = Point::new(from.x, from.y - 20);
            let upper_right = Point::new(to.x, upper_left.y);
            for (from, to) in [
                (from, upper_left),
                (upper_left, upper_right),
                (upper_right, to),
            ] {
                editor.edit(crate::Edit::Wire { from, to })?;
            }
            editor.save(&saved)?;
            let doc = tiara_core::macro_file::read(&saved)
                .map_err(|why| why.to_string())?
                .circuit;
            // VCC and GND also form nets through hidden power pins.
            let signal = tiara_circuit::netlist::net_at(&doc, from).ok_or("missing driver net")?;
            assert_eq!(signal.pins.len(), 2);
            assert!(signal.pins.contains(&(state.parts[0].id, "4".into())));
            assert!(signal.pins.contains(&(state.parts[1].id, pad.into())));
            let report = rules_check::check(&doc, &ElectricalRulesSettings::built_in_defaults());
            assert_eq!(
                report
                    .rows
                    .iter()
                    .any(|r| r.message.contains("Incompatible pins")),
                conflict,
                "{model}"
            );
        }
    }
    Ok(())
}
