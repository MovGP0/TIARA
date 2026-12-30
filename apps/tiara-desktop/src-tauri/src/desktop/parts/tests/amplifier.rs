mod adcmp;
mod analog_devices;
mod buffers;
mod comparator;
mod converters;
mod differential;
mod drivers;
mod gain;
mod kicad;
mod line_stages;
mod linear_technology;
mod microwave;
mod mixed;
mod opa;
mod packages;
mod precision;
mod receivers;
mod supplement;
mod texas;
mod transconductance;
mod wideband;

use super::{Asset, Fixture, files, placement};
use std::path::Path;
use tiara_circuit::{library_symbol, netlist, schematic_document::Point};

// AD8655 Rev E, Fig. 1 and OPA134 Rev B, Fig. 4-1. The five active
// terminals share the LM741/OP07 layout, but neither part has trim pins.
#[test]
fn single_amplifiers_keep_nc_pads_out_of_the_netlist() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Amplifier_Operational.kicad_sym");
    let items = files::load(&path, None)?;
    let find = |name: &str| {
        items
            .iter()
            .find(|item| item.name == name)
            .ok_or_else(|| format!("Missing {name}"))
    };
    // The two eight-pad families also include a second level of inheritance
    // through OPA196xD. Both styles must reach placement with only five leads.
    let names = "AD8655 OPA134 MCP601-xP AD8001AN OPA333xxD AD8001AR ADA4077-1xR
        ADA4077-1xRM ADA4522-1 ADA4610-1xR LM6171D LM6171xxN LMH6609MA LMH6702MA
        MCP601-xSN OPA1655D OPA188xxD OPA196xD OPA189xD OPA197xD OPA330xxD OPA336Ux
        OPA340P OPA340UA OPA356xxD OPA365xxD OPA376xxD OPA810xD OPA842xD OPA843xD
        OPA846xD THS4631D TLV2371D TLV2371P TSV911IDT";
    for name in names.split_whitespace() {
        let item = find(name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err("Expected symbol".into());
        };
        assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"]);
        assert!(
            symbol
                .fields
                .iter()
                .any(|f| f.name == "Value" && f.value == name)
        );
        let original = match name {
            "AD8655" => Some(("LM741", ["1", "5"])),
            "OPA134" => Some(("OP07", ["1", "8"])),
            _ => None,
        };
        if original.is_some() {
            assert!(
                symbol
                    .fields
                    .iter()
                    .any(|f| f.name == "Footprint" && f.value.is_empty())
            );
        }
        for style in [1, 2] {
            let pads: Vec<_> = symbol
                .pins
                .iter()
                .filter(|p| p.style == style || p.style == 0)
                .collect();
            assert_eq!(pads.len(), 8);
            for number in ["1", "5", "8"] {
                assert!(
                    pads.iter()
                        .any(|p| p.number == number && p.hidden && p.electrical == "no_connect")
                );
            }
            if let Some((source, trim)) = original {
                let parent = placement(find(source)?, 1, style)?;
                assert!(trim.iter().all(|n| parent.pins.iter().any(|p| p == n)));
            }
            let entry = placement(item, 1, style)?;
            assert_eq!(entry.pins, ["2", "3", "4", "6", "7"]);
            let mut editor = crate::Editor::default();
            let state = editor.place_model(&entry, Point::new(30, 30))?;
            let saved = fixture.0.join(format!("{name}-{style}.tsm"));
            editor.save(&saved)?;
            let restored = crate::Editor::default().open(&saved)?;
            assert_eq!(restored.parts, state.parts);
            let part = &restored.parts[0];
            let body = library_symbol::embedded(part).ok_or("lost amplifier drawing")?;
            assert_eq!(body.style, style);
            for (number, label, role, position) in [
                ("2", "-", "input", [-7_620_000, -2_540_000]),
                ("3", "+", "input", [-7_620_000, 2_540_000]),
                ("4", "V-", "power_in", [-2_540_000, -7_620_000]),
                ("6", "", "output", [7_620_000, 0]),
                ("7", "V+", "power_in", [-2_540_000, 7_620_000]),
            ] {
                let p = body.terminal(number).ok_or("missing amplifier terminal")?;
                assert_eq!(
                    (p.name.as_str(), p.electrical.as_str(), p.position_nm),
                    (label, role, position)
                );
            }
            let doc = tiara_core::macro_file::read(&saved)
                .map_err(|why| why.to_string())?
                .circuit;
            let loose = netlist::loose_pins(&doc);
            assert_eq!(loose.len(), 5);
            assert!(loose.iter().all(|(_, n)| entry.pins.contains(n)));
        }
    }
    Ok(())
}

// Groups by unit, with the lead under test first. A comma joins pads on a single lead.
// ST L272 p.1, DS8862 and DS0985 p.2, ADI ADA4099 Rev A pp.10–11,
// TI SBOS100B p.3. The two QFN exposed pads may float. The LFCSP pad
// and the extra SOIC supply pads must follow the negative supply.
#[test]
fn amplifier_units_keep_package_connections_in_both_styles() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Amplifier_Operational.kicad_sym");
    let items = files::load(&path, None)?;
    for (models, units) in [
        ("L272", "1 7 8|3 5 6|4,9,10,11,12,13,14,15,16 2"),
        ("L272D", "3 13 14|5 11 12|6 4"),
        ("TSV524xIQ4T LM324Q", "1 15 16|4 5 6|7 8 9|12 13 14|11 2 17"),
        ("ADA4099-1xUJ", "5 1 2 3 4 6"),
        ("ADA4099-2xCP", "5 1 2 3|6 7 8 9|4,11 10"),
        ("OPA551P OPA552P", "8 2 3 4 6 7"),
        ("OPA551U OPA552U", "1,4,5 2 3 6 7 8"),
    ] {
        for name in models.split_whitespace() {
            let item = items.iter().find(|it| it.name == name).ok_or(name)?;
            let Asset::Symbol(symbol) = &item.asset else {
                return Err(name.into());
            };
            assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"], "{name}");
            for (unit, groups) in (1..).zip(units.split('|')) {
                let mut original = None;
                for style in [1, 2] {
                    let entry = placement(item, unit, style)?;
                    let mut editor = crate::Editor::default();
                    let state = editor.place_model(&entry, Point::new(30, 30))?;
                    let part = &state.parts[0];
                    let pins = part.pin_places();
                    let expected: Vec<_> = groups.split([' ', ',']).collect();
                    assert_eq!(pins.len(), expected.len(), "{name} unit {unit}");
                    assert!(pins.iter().all(|(n, _)| expected.contains(n)));
                    let places: Vec<_> = pins.iter().map(|(n, p)| ((*n).to_owned(), *p)).collect();
                    assert_eq!(original.get_or_insert_with(|| places.clone()), &places);
                    let lead = groups.split_whitespace().next().ok_or("missing lead")?;
                    let pads: Vec<_> = lead.split(',').map(|n| (part.id, n.to_owned())).collect();
                    let from = pins.iter().find(|(n, _)| *n == pads[0].1).ok_or(name)?.1;
                    let wired = editor.edit(crate::Edit::Wire {
                        from,
                        to: Point::new(from.x, from.y + 1),
                    })?;
                    let saved = fixture.0.join(format!("{name}-{unit}-{style}.tsm"));
                    editor.save(&saved)?;
                    let restored = crate::Editor::default().open(&saved)?;
                    assert_eq!(restored.parts, wired.parts);
                    let body = library_symbol::embedded(&restored.parts[0]).ok_or(name)?;
                    assert_eq!(body.style, style);
                    let doc = tiara_core::macro_file::read(&saved)
                        .map_err(|why| why.to_string())?
                        .circuit;
                    let net = netlist::net_at(&doc, from).ok_or("missing wire")?;
                    assert_eq!(net.pins, pads, "{name} unit {unit}");
                    let erc = tiara_core::rules_check::schematic_of(&doc);
                    assert_eq!(erc.connectivity_source.len(), 1);
                    assert_eq!(erc.connectivity_source[0].pins.len(), 1);
                }
            }
        }
    }
    Ok(())
}

// MERA-7456 (DL1020) and MPGA-152 (QFN-24) each have two RF paths.
// Older CERN [alt] entries exposed MAX912 latch and comparator pins.
#[test]
fn matched_rf_amplifiers_keep_their_package_maps_in_both_layouts() -> Result<(), String> {
    use std::collections::BTreeSet;

    let fixture = Fixture::new()?;
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/cern/SchLib/Operational Amplifiers.kicad_sym");
    let items = files::load(&path, None)?;
    for (model, count) in [("MERA-7456", 9), ("MPGA-152", 25)] {
        for suffix in ["", " [alt]"] {
            let name = format!("{model}{suffix}");
            let item = items.iter().find(|i| i.name == name).ok_or(&name)?;
            let units = if suffix.is_empty() { 3 } else { 1 };
            for style in [1, 2] {
                let mut package = BTreeSet::new();
                for unit in 1..=units {
                    let entry = placement(item, unit, style)?;
                    let mut editor = crate::Editor::default();
                    let state = editor.place_model(&entry, Point::new(100, 100))?;
                    let part = &state.parts[0];
                    let body = library_symbol::embedded(part).ok_or("lost RF package")?;
                    for pin in &body.pins {
                        let number = pin.number.parse::<u16>().map_err(|e| e.to_string())?;
                        if !package.insert(number) {
                            // The two split MPGA channels share the exposed paddle.
                            assert_eq!((count, number, unit), (25, 25, 2));
                        }
                        let expected = match (count, number) {
                            (_, 1) => ("RF_IN1", "input"),
                            (9, 8) | (25, 18) => ("RF_OUT1/DC_IN1", "output"),
                            (9, 4) | (25, 6) => ("RF_IN2", "input"),
                            (9, 5) | (25, 13) => ("RF_OUT2/DC_IN2", "output"),
                            (25, 9 | 22) => ("DNU", "no_connect"),
                            (9, _) | (25, 25) => ("GND", "power_in"),
                            _ => ("GND EXT", "passive"),
                        };
                        assert_eq!((pin.name.as_str(), pin.electrical.as_str()), expected);
                    }
                    let nc = if body.terminal("22").is_some() { 2 } else { 0 };
                    check_amplifier_wires(&fixture, &mut editor, part, &[], nc)?;
                }
                assert_eq!(package, (1..=count).collect(), "{name} style {style}");
            }
        }
    }
    Ok(())
}

// Pin order is the physical package order, independent of input orientation.
// The MSOP-10 has a hidden NC pad. The DDPAK alone numbers the LT1210 tab.
#[test]
fn amplifier_layouts_keep_package_pins_and_independent_internal_connections() -> Result<(), String>
{
    let fixture = Fixture::new()?;
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/cern/SchLib/Operational Amplifiers.kicad_sym");
    let items = files::load(&path, None)?;
    for (model, labels) in [
        ("LMH6629SDE", "~{PD} FB IN- IN+ V- COMP OUT V+ EP"),
        ("LT1210CR", "IN- IN+ SHDN V+ Comp V- OUT V+"),
        ("LT1210CT7", "IN- IN+ SHDN V+ Comp V- OUT"),
        ("LTC2057IS8", "~{SD} IN- IN+ V- NC OUT V+ SDCOM"),
        ("LTC2057xS10", "GRD IN- IN+ GRD V- OUT NC V+ SDCOM ~{SD}"),
        ("MAX44260AXT", "IN+ VSS IN- OUT ~{SHDN} VDD"),
        ("OPA453", "IN+ IN- NC V- V+ VO Flag"),
    ] {
        let bonds: &[&[&str]] = match model {
            "LMH6629SDE" => &[&["7", "2"], &["5", "9"]],
            "LT1210CR" => &[&["4", "8"]],
            _ => &[],
        };
        let nc = usize::from(matches!(model, "LTC2057IS8" | "OPA453"));
        for suffix in ["", " [alt]"] {
            let name = format!("{model}{suffix}");
            let item = items.iter().find(|i| i.name == name).ok_or(&name)?;
            let Asset::Symbol(symbol) = &item.asset else {
                return Err(name);
            };
            assert_eq!(symbol.pins.len(), labels.split_whitespace().count());
            for (index, label) in labels.split_whitespace().enumerate() {
                let number = (index + 1).to_string();
                let pin = symbol
                    .pins
                    .iter()
                    .find(|p| p.number == number)
                    .ok_or(&name)?;
                assert_eq!(pin.name, label, "{name} pad {number}");
                assert_eq!(pin.hidden, model == "LTC2057xS10" && number == "7");
                if label == "NC" {
                    assert_eq!(pin.electrical, "no_connect");
                }
                if label == "FB" {
                    assert_eq!(pin.electrical, "bidirectional");
                }
                if label == "Flag" {
                    assert_eq!(pin.electrical, "output");
                }
            }
            for style in [1, 2] {
                let mut editor = crate::Editor::default();
                let entry = placement(item, 1, style)?;
                let state = editor.place_model(&entry, Point::new(100, 100))?;
                let part = &state.parts[0];
                let body = library_symbol::embedded(part).ok_or("lost amplifier")?;
                let input_y = |label| {
                    body.pins
                        .iter()
                        .find(|p| p.name == label)
                        .map(|p| p.position_nm[1])
                        .ok_or("missing input")
                };
                assert_eq!(input_y("IN+")? > input_y("IN-")?, !suffix.is_empty());
                check_amplifier_wires(&fixture, &mut editor, part, bonds, nc)?;
            }
        }
    }
    Ok(())
}

fn check_amplifier_wires(
    fixture: &Fixture,
    editor: &mut crate::Editor,
    part: &tiara_circuit::schematic_document::Part,
    bonds: &[&[&str]],
    nc: usize,
) -> Result<(), String> {
    use tiara_core::{electrical_rules::ElectricalRulesSettings, rules_check};

    let body = library_symbol::embedded(part).ok_or("lost amplifier")?;
    let places = part.pin_places();
    let mut wires = Vec::with_capacity(places.len());
    for (pad, from) in &places {
        let pin = body.terminal(pad).ok_or("lost amplifier pin")?;
        let to = match pin.angle {
            0 => Point::new(from.x - 3, from.y),
            180 => Point::new(from.x + 3, from.y),
            90 => Point::new(from.x, from.y + 3),
            270 => Point::new(from.x, from.y - 3),
            _ => return Err(format!("unexpected orientation on pad {pad}")),
        };
        if !wires.contains(&(*from, to)) {
            wires.push((*from, to));
        }
    }
    editor.wire_test_terminals(&wires)?;
    let file = fixture.0.join("amplifier.tsm");
    editor.save(&file)?;
    let doc = tiara_core::macro_file::read(&file)
        .map_err(|e| e.to_string())?
        .circuit;
    assert_eq!(library_symbol::embedded(&doc.parts()[0]), Some(body));
    let extra = bonds.iter().map(|g| g.len() - 1).sum::<usize>();
    let nets = netlist::nets(&doc);
    assert_eq!(nets.len(), places.len() - extra);
    for (pad, at) in places {
        let net = nets
            .iter()
            .find(|net| net.holds(at))
            .ok_or("lost amplifier connection")?;
        if let Some(group) = bonds.iter().find(|g| g.contains(&pad)) {
            assert_eq!(net.pins.len(), group.len());
            for &member in *group {
                assert!(net.pins.contains(&(part.id, member.into())));
            }
        } else {
            assert_eq!(net.pins, [(part.id, pad.into())]);
        }
    }
    let report = rules_check::check(&doc, &ElectricalRulesSettings::built_in_defaults());
    let isolated = report
        .rows
        .iter()
        .filter(|r| r.message.contains("must remain unconnected"))
        .count();
    assert_eq!(isolated, nc);
    Ok(())
}

// Columns follow the package diagrams. Each row lists the positive and
// negative inputs, the two rails, the output and any extra control or output.
// Unit zero supplies must appear in every placed channel.
#[test]
fn comparator_and_dual_amp_channels_retain_their_package_maps() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/cern/SchLib/Operational Amplifiers.kicad_sym");
    let items = files::load(&path, None)?;
    for (model, rows) in [
        ("LM139", "7 6 3 12 1;5 4 3 12 2;9 8 3 12 14;11 10 3 12 13"),
        ("LMH7220", "6 1 5 2 4 3"),
        ("LMV761MF", "1 3 6 2 4 5"),
        ("TLV3501AIDBV", "3 1 4 2 5 6"),
        ("TLV9002SIRUG", "10 9 7 1 8 2;4 5 7 1 6 3"),
    ] {
        for suffix in ["", " [alt]"] {
            if model == "TLV3501AIDBV" && !suffix.is_empty() {
                continue;
            }
            let name = format!("{model}{suffix}");
            let item = items.iter().find(|i| i.name == name).ok_or(&name)?;
            for style in [1, 2] {
                for (index, row) in rows.split(';').enumerate() {
                    let unit = index + 1;
                    let entry = placement(item, unit.try_into().map_err(|_| "unit")?, style)?;
                    let mut editor = crate::Editor::default();
                    let state = editor.place_model(&entry, Point::new(100, 100))?;
                    let part = &state.parts[0];
                    let body = library_symbol::embedded(part).ok_or(&name)?;
                    let pads = row.split_whitespace().collect::<Vec<_>>();
                    assert_eq!(body.pins.len(), pads.len(), "{name} unit {unit}");
                    let mut pins = Vec::new();
                    for pad in pads {
                        let pin = body
                            .terminal(pad)
                            .ok_or_else(|| format!("{name} missing {pad}"))?;
                        assert!(!pin.hidden);
                        pins.push(pin);
                    }
                    let (positive, negative) = (pins[0], pins[1]);
                    assert!(positive.name.contains('+') && negative.name.contains('-'));
                    assert_eq!(positive.electrical, "input");
                    assert_eq!(negative.electrical, "input");
                    let plus_above = positive.position_nm[1] > negative.position_nm[1];
                    assert_eq!(
                        plus_above,
                        suffix.is_empty() != matches!(model, "TLV3501AIDBV" | "TLV9002SIRUG")
                    );
                    assert!(matches!(pins[2].name.as_str(), "VCC" | "V+"));
                    assert!(matches!(pins[3].name.as_str(), "GND" | "V-"));
                    assert_eq!(pins[2].electrical, "power_in");
                    assert_eq!(pins[3].electrical, "power_in");
                    if model == "LM139" {
                        assert_eq!(pins[4].electrical, "open_collector");
                        assert_eq!(pins[4].name, format!("OUT{unit}"));
                    } else {
                        assert_eq!(pins[4].electrical, "output");
                        if model == "LMH7220" {
                            assert_eq!(pins[4].name, "VOUTQ");
                            assert_eq!(pins[5].name, "VOUT~{Q}");
                            assert_eq!(pins[5].electrical, "output");
                            assert_eq!(pins[4].position_nm[1], positive.position_nm[1]);
                            assert_eq!(pins[5].position_nm[1], negative.position_nm[1]);
                        } else {
                            let shutdown = match model {
                                "TLV3501AIDBV" => "SHDN".to_string(),
                                "LMV761MF" => "~{SD}".to_string(),
                                _ => format!("~{{SHDN{unit}}}"),
                            };
                            assert_eq!(pins[5].electrical, "input");
                            assert_eq!(pins[5].name, shutdown);
                        }
                    }
                    check_amplifier_wires(&fixture, &mut editor, part, &[], 0)?;
                }
            }
        }
    }
    Ok(())
}

// The eight-pin SOIC and DIP expose the substrate. On the TO-99 package
// the same lead also contacts the case. None use the Type5 NC pattern.
#[test]
fn opa121_packages_keep_both_trims_and_the_substrate_in_both_styles() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Amplifier_Operational.kicad_sym");
    let items = files::load(&path, None)?;
    for model in ["OPA121KU", "OPA121KM", "OPA121KP"] {
        let item = items.iter().find(|i| i.name == model).ok_or(model)?;
        for style in [1, 2] {
            let entry = placement(item, 1, style)?;
            let mut editor = crate::Editor::default();
            let state = editor.place_model(&entry, Point::new(100, 100))?;
            let part = &state.parts[0];
            let body = library_symbol::embedded(part).ok_or(model)?;
            assert_eq!(body.pins.len(), 8);
            for (pad, label) in [("1", "NULL"), ("5", "NULL"), ("8", "Subst.")] {
                let pin = body.terminal(pad).ok_or(model)?;
                assert_eq!(pin.name, label);
                assert_eq!(pin.electrical, "passive");
                assert!(!pin.hidden);
                if style == 2 {
                    assert_eq!(
                        pin.length_nm,
                        if pad == "8" { 1_270_000 } else { 3_810_000 }
                    );
                }
            }
            check_amplifier_wires(&fixture, &mut editor, part, &[], 0)?;
        }
    }
    Ok(())
}

#[test]
fn generic_cern_amplifiers_keep_controls_and_separate_transistor_outputs() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/cern/SchLib/Operational Amplifiers.kicad_sym");
    let items = files::load(&path, None)?;
    for (family, positive, negative, supply, visible) in [
        ("1", "3", "2", "7", 5),
        ("1 + Disable", "3", "2", "7", 6),
        ("1 + Enable", "3", "2", "7", 6),
        ("11", "3", "4", "6", 6),
        ("2", "2", "3", "8", 8),
        ("3", "3", "2", "7", 7),
        ("4", "3", "2", "7", 7),
        ("5", "3", "2", "7", 8),
        ("5 + Exposed Pad", "3", "2", "7", 9),
        ("6", "3", "2", "7", 8),
    ] {
        for suffix in ["", " [alt]"] {
            let name = format!("Operational Amplifier Type{family}{suffix}");
            let item = items.iter().find(|i| i.name == name).ok_or(&name)?;
            for style in [1, 2] {
                let entry = placement(item, 1, style)?;
                let mut editor = crate::Editor::default();
                let state = editor.place_model(&entry, Point::new(100, 100))?;
                let part = &state.parts[0];
                let body = library_symbol::embedded(part).ok_or(&name)?;
                assert_eq!(part.pin_places().len(), visible, "{name}");
                let pin = |pad: &str| body.terminal(pad).ok_or(&name);
                let check = |pad: &str, label: &str, role: &str| -> Result<(), String> {
                    let p = pin(pad)?;
                    assert_eq!(
                        (p.name.as_str(), p.electrical.as_str()),
                        (label, role),
                        "{name} pad {pad}"
                    );
                    assert!(!p.hidden);
                    Ok(())
                };
                check(positive, "IN+", "input")?;
                check(negative, "IN-", "input")?;
                assert_eq!(
                    pin(positive)?.position_nm[1] > pin(negative)?.position_nm[1],
                    !suffix.is_empty()
                );
                check(supply, "V+", "power_in")?;
                match family {
                    "1 + Disable" => check("8", "~{DIS}", "input")?,
                    "1 + Enable" => check("8", "EN", "input")?,
                    "11" => check("5", "~{DIS}", "input")?,
                    "2" => {
                        check("1", "EOUT", "open_emitter")?;
                        check("7", "COUT", "open_collector")?;
                        check("5", "BALANCE", "input")?;
                        check("6", "BALANCE/STROBE", "input")?;
                    }
                    "3" | "4" | "6" => {
                        check("1", "OFFSET", "passive")?;
                        check(if family == "3" { "8" } else { "5" }, "OFFSET", "passive")?;
                        if family == "6" {
                            check("8", "CASE", "passive")?;
                        }
                    }
                    "5" | "5 + Exposed Pad" => {
                        for pad in ["1", "5", "8"] {
                            check(pad, "NC", "no_connect")?;
                        }
                        if visible == 9 {
                            check("9", "EP", "passive")?;
                        }
                    }
                    _ => {}
                }
                let nc = if family.starts_with('5') { 3 } else { 0 };
                check_amplifier_wires(&fixture, &mut editor, part, &[], nc)?;
            }
        }
    }
    Ok(())
}

#[test]
fn shared_comparator_pad_only_bonds_the_selected_channels_rail_and_reference() -> Result<(), String>
{
    use tiara_core::{electrical_rules::PinElectricalType, rules_check};
    let fixture = Fixture::new()?;
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/cern/SchLib/Operational Amplifiers.kicad_sym");
    let items = files::load(&path, None)?;
    let item = items
        .iter()
        .find(|i| i.name == "LMH7322")
        .ok_or("LMH7322")?;
    for (unit, rail, tap, latch, inverse, q, nq) in [
        (1, "4", "9", "2", "3", "23", "24"),
        (2, "15", "10", "17", "16", "20", "19"),
    ] {
        for style in [1, 2] {
            let entry = placement(item, unit, style)?;
            let mut editor = crate::Editor::default();
            let state = editor.place_model(&entry, Point::new(100, 100))?;
            let part = &state.parts[0];
            let body = library_symbol::embedded(part).ok_or("LMH7322")?;
            assert_eq!(body.bonds, [["25", rail, tap]]);
            assert_eq!(body.pins.len(), 13);
            for (pad, label, role) in [
                (latch, "LE", "input"),
                (inverse, "~{LE}", "input"),
                (q, "Q", "output"),
                (nq, "~{Q}", "output"),
                (tap, "RHREF", "passive"),
                (rail, "VEE", "power_in"),
                ("25", "EP", "power_in"),
            ] {
                let p = body.terminal(pad).ok_or(pad)?;
                assert_eq!((p.name.as_str(), p.electrical.as_str()), (label, role));
            }
            // Even a single wire on the reference must carry the shared
            // supply role through save and reload without adding a second unit.
            let from = part
                .pin_places()
                .into_iter()
                .find(|(num, _)| *num == tap)
                .ok_or(tap)?
                .1;
            editor.edit(crate::Edit::Wire {
                from,
                to: Point::new(from.x, from.y + 3),
            })?;
            let file = fixture.0.join("reference.tsm");
            editor.save(&file)?;
            let doc = tiara_core::macro_file::read(&file)
                .map_err(|e| e.to_string())?
                .circuit;
            assert_eq!(netlist::net_at(&doc, from).ok_or(tap)?.pins.len(), 3);
            let nodes = rules_check::schematic_of(&doc).connectivity_source;
            assert_eq!(nodes.len(), 1);
            assert_eq!(nodes[0].pins.len(), 1);
            assert_eq!(nodes[0].pins[0].electrical_type, PinElectricalType::Power);
            let mut all = crate::Editor::default();
            let state = all.place_model(&entry, Point::new(100, 100))?;
            check_amplifier_wires(
                &fixture,
                &mut all,
                &state.parts[0],
                &[&["25", rail, tap]],
                0,
            )?;
        }
    }
    Ok(())
}

// Physical pin order from the package drawings. The QFN pinout in LTC6754
// figure on page 2 and the DC2767A schematic both use 6 for IN-, 5 for NC.
#[test]
fn high_speed_packages_keep_control_polarity_and_every_physical_pad() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/cern/SchLib/Operational Amplifiers.kicad_sym");
    let items = files::load(&path, None)?;
    for (model, pinout) in [
        ("LTC6754xSC6", "Q VEE IN+ IN- VCCI/VCCO ~{Q}"),
        (
            "LTC6754xUD",
            "VCCO VCCI VEE IN+ NC IN- ~{SHDN} ~{LE}/HYST VEE ~{Q} NC Q EP",
        ),
        (
            "VCA824ID",
            "+Vs VG +IN +RG -RG -IN -Vs -Vs REF Vout GND FB NC +Vs",
        ),
        ("VCA824IDGS", "FB +Vs VG +IN +RG -RG -IN -Vs Vout GND"),
        (
            "THS3217",
            "VMID_IN +IN -IN PATHSEL -VCC2 VO1 GND -VCC1 VIN+ DISABLE VOUT VIN- +VCC1 VREF VMID_OUT +VCC2 EP/GND",
        ),
    ] {
        for suffix in ["", " [alt]"] {
            if model == "THS3217" && !suffix.is_empty() {
                continue;
            }
            let name = format!("{model}{suffix}");
            let item = items.iter().find(|i| i.name == name).ok_or(&name)?;
            let Asset::Symbol(symbol) = &item.asset else {
                return Err(name);
            };
            for style in [1, 2] {
                let pins = symbol
                    .pins
                    .iter()
                    .filter(|p| p.style == 0 || p.style == style)
                    .collect::<Vec<_>>();
                assert_eq!(pins.len(), pinout.split_whitespace().count());
                for (idx, label) in pinout.split_whitespace().enumerate() {
                    let pad = (idx + 1).to_string();
                    let p = pins.iter().find(|p| p.number == pad).ok_or(&name)?;
                    assert_eq!(p.name, label, "{name} pad {pad}");
                    let role = match label {
                        "NC" => "no_connect",
                        "Q" | "~{Q}" | "Vout" | "VO1" | "VOUT" | "VMID_OUT" => "output",
                        "VEE" | "VCCO" | "VCCI" | "VCCI/VCCO" | "EP" | "+Vs" | "-Vs" | "GND"
                        | "+VCC1" | "+VCC2" | "-VCC1" | "-VCC2" | "EP/GND" => "power_in",
                        _ => "input",
                    };
                    assert_eq!(p.electrical, role, "{name} pad {pad}");
                    assert_eq!(p.hidden, label == "NC");
                }
                let entry = placement(item, 1, style)?;
                let mut editor = crate::Editor::default();
                let state = editor.place_model(&entry, Point::new(100, 100))?;
                let part = &state.parts[0];
                assert_eq!(
                    part.pin_places().len(),
                    pins.iter().filter(|p| !p.hidden).count()
                );
                let y = |label| {
                    pins.iter()
                        .find(|p| p.name == label)
                        .map(|p| p.position_nm[1])
                        .ok_or(&name)
                };
                if model.starts_with("LTC") {
                    assert_eq!(y("IN+")? > y("IN-")?, suffix.is_empty());
                    assert_eq!(y("Q")? < y("~{Q}")?, suffix.is_empty());
                } else if model.starts_with("VCA") {
                    assert_eq!(y("+IN")? < y("-IN")?, suffix.is_empty());
                    assert_eq!(y("+RG")? < y("-RG")?, suffix.is_empty());
                }
                check_amplifier_wires(&fixture, &mut editor, part, &[], 0)?;
            }
        }
    }
    Ok(())
}

// Package order follows the manufacturer drawings. A dash denotes an absent
// lead on the seven-lead PA97, not a physical no-connect.
#[test]
fn instrumentation_and_rf_packages_keep_wiring_in_both_styles() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/cern/SchLib/Operational Amplifiers.kicad_sym");
    let items = files::load(&path, None)?;
    let isl = "NC DNC DNC +RFB +RFB_SENSE -RFB_SENSE -RFB GND VCC VCO +VFB +VOUT \
               -VOUT -VFB VEO VEE VCMO -RIN -RIN_SENSE +RIN_SENSE +RIN DNC IN- IN+";
    for (model, pinout, two_layouts) in [
        ("AD8230", "-Vs +Vs VREF1 IN+ IN- VREF2 RG OUT", true),
        ("AD8230-", "-Vs +Vs VREF1 +IN -IN VREF2 RG OUT", false),
        ("AD8230_2", "-Vs +Vs VREF1 +IN -IN VREF2 RG OUT", true),
        ("AMC1311", "VDD1 IN SHTDN GND1 GND2 OUTN OUTP VDD2", true),
        ("ISL28617", isl, false),
        ("ISL28617_a", isl, true),
        ("PA97", "IN- IN+ - Cc1 - Cc2 - OUT - -Vs - +Vs", true),
        (
            "PMA2-63LN+",
            "Iadj NC RF_IN GND NC RF_OUT_&_DC-IN NC NC EP",
            false,
        ),
        ("AMF-4D-00500800-18-13P-HS", "CASE CASE CASE CASE", false),
    ] {
        for suffix in if two_layouts {
            &["", " [alt]"][..]
        } else {
            &[""][..]
        } {
            let name = format!("{model}{suffix}");
            let item = items.iter().find(|i| i.name == name).ok_or(&name)?;
            let Asset::Symbol(symbol) = &item.asset else {
                return Err(name);
            };
            let mut first = None;
            for style in [1, 2] {
                let pins = symbol
                    .pins
                    .iter()
                    .filter(|p| p.style == 0 || p.style == style)
                    .collect::<Vec<_>>();
                let expected = pinout
                    .split_whitespace()
                    .enumerate()
                    .filter(|(_, s)| *s != "-");
                assert_eq!(pins.len(), expected.clone().count(), "{name}");
                for (idx, label) in expected {
                    let pad = (idx + 1).to_string();
                    let p = pins.iter().find(|p| p.number == pad).ok_or(&name)?;
                    assert_eq!(p.name, label, "{name} pad {pad}");
                    assert_eq!(
                        p.electrical,
                        instrument_role(model, label),
                        "{name} pad {pad}"
                    );
                    assert_eq!(p.hidden, label == "DNC");
                }
                let entry = placement(item, 1, style)?;
                let mut editor = crate::Editor::default();
                let state = editor.place_model(&entry, Point::new(100, 100))?;
                let part = &state.parts[0];
                let places = part
                    .pin_places()
                    .into_iter()
                    .map(|(pad, at)| (pad.to_owned(), at))
                    .collect::<Vec<_>>();
                assert_eq!(places.len(), pins.iter().filter(|p| !p.hidden).count());
                assert_eq!(
                    first.get_or_insert_with(|| places.clone()),
                    &places,
                    "{name}"
                );
                // Visible NC 1 on ISL28617 trips ERC. Its internal-use DNCs
                // have no endpoints. The PMA2 test board grounds unused pads.
                let nc = usize::from(model.starts_with("ISL"));
                check_amplifier_wires(&fixture, &mut editor, part, &[], nc)?;
            }
        }
    }
    Ok(())
}

// Renesas FN817 p4 and FN957 p6 give opposite strobe states. FN6156
// pp2–3 and 11 distinguish both dual packages and their high-Z outputs.
#[test]
fn renesas_amplifiers_keep_strobe_and_enable_connections() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Amplifier_Operational.kicad_sym");
    let items = files::load(&path, None)?;
    for (name, description, groups) in [
        ("CA3130", "strobes high", "1 2 3 4 5 6 7 8"),
        ("CA3140", "strobes low", "1 2 3 4 5 6 7 8"),
        ("ISL28291FRUZ", "UTQFN-10", "1 2 4 10|7 6 5 8|3 9"),
        ("ISL28291FUZ", "MSOP-10", "2 3 5 1|8 7 6 9|4 10"),
    ] {
        let item = items.iter().find(|it| it.name == name).ok_or(name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"], "{name}");
        assert!(
            symbol
                .fields
                .iter()
                .any(|f| f.name == "Description" && f.value.contains(description)),
            "{name}"
        );
        for (unit, group) in (1..).zip(groups.split('|')) {
            let pads: Vec<_> = group.split_whitespace().collect();
            let mut original = None;
            for style in [1, 2] {
                let mut editor = crate::Editor::default();
                let entry = placement(item, unit, style)?;
                let state = editor.place_model(&entry, Point::new(100, 100))?;
                let part = &state.parts[0];
                let body = library_symbol::embedded(part).ok_or(name)?;
                let pins = part.pin_places();
                assert_eq!(pins.len(), pads.len());
                let places: std::collections::BTreeMap<_, _> =
                    pins.iter().map(|(n, p)| ((*n).to_owned(), *p)).collect();
                assert_eq!(original.get_or_insert_with(|| places.clone()), &places);
                let expected: &[(&str, &str)] = if name.starts_with("CA") {
                    &[
                        ("NULL", "passive"),
                        ("-", "input"),
                        ("+", "input"),
                        ("V-", "power_in"),
                        ("NULL", "passive"),
                        ("", "output"),
                        ("V+", "power_in"),
                        ("STRB", "passive"),
                    ]
                } else if unit == 3 {
                    &[("V-", "power_in"), ("V+", "power_in")]
                } else {
                    &[
                        ("-", "input"),
                        ("+", "input"),
                        ("~{EN}", "input"),
                        ("", "tri_state"),
                    ]
                };
                assert_eq!(pads.len(), expected.len());
                for (n, &role) in pads.iter().zip(expected) {
                    let pin = body.terminal(n).ok_or(name)?;
                    assert_eq!(
                        (pin.name.as_str(), pin.electrical.as_str()),
                        role,
                        "{name} pad {n}"
                    );
                }
                check_amplifier_wires(&fixture, &mut editor, part, &[], 0)?;
            }
        }
    }
    Ok(())
}

fn instrument_role(model: &str, label: &str) -> &'static str {
    match label {
        "NC" | "DNC" if model.starts_with("ISL") => "no_connect",
        "OUT" | "OUTN" | "OUTP" | "+VOUT" | "-VOUT" | "RF_OUT_&_DC-IN" => "output",
        "VDD1" | "VDD2" | "GND1" | "GND2" | "GND" | "+Vs" | "-Vs" | "VCC" | "VCO" | "VEO"
        | "VEE" | "EP" => "power_in",
        "NC" | "CASE" | "Cc1" | "Cc2" | "+RIN" | "-RIN" | "+RFB" | "-RFB" | "+RIN_SENSE"
        | "-RIN_SENSE" | "+RFB_SENSE" | "-RFB_SENSE" => "passive",
        _ => "input",
    }
}

fn check_cern_amplifier_lead(
    name: &str,
    pin: &tiara_parts::Terminal,
    grid: [i32; 2],
) -> Result<(), String> {
    let pad = &pin.number;
    let angle = match grid {
        [-2, _] => 0,
        [6, _] => 180,
        [_, 2] => 270,
        [_, -6] => 90,
        _ => return Err(format!("unexpected edge on {name} pad {pad}")),
    };
    assert_eq!(
        (pin.angle, pin.length_nm),
        (angle, 5_080_000),
        "{name} pad {pad}"
    );
    assert_eq!(
        pin.position_nm,
        grid.map(|step| step * 2_540_000),
        "{name} pad {pad}"
    );
    Ok(())
}

type AmplifierPin = (&'static str, &'static str, &'static str, [i32; 2], [i32; 2]);

fn check_cern_amplifier_layouts(models: &[(&str, &[AmplifierPin])]) -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/cern/SchLib/Operational Amplifiers.kicad_sym");
    let items = files::load(&path, None)?;
    for &(model, pinout) in models {
        for suffix in ["", " [alt]"] {
            let name = format!("{model}{suffix}");
            let item = items.iter().find(|i| i.name == name).ok_or(&name)?;
            let Asset::Symbol(symbol) = &item.asset else {
                return Err(name);
            };
            let mut first = None;
            for style in [1, 2] {
                let pins = symbol
                    .pins
                    .iter()
                    .filter(|p| p.style == 0 || p.style == style)
                    .collect::<Vec<_>>();
                assert_eq!(pins.len(), pinout.len(), "{name}");
                for &(role, label, pad, normal, swapped) in pinout {
                    let p = pins.iter().find(|p| p.number == pad).ok_or(&name)?;
                    assert_eq!(p.name, label, "{name} pad {pad}");
                    assert_eq!(p.electrical, role, "{name} pad {pad}");
                    assert!(!p.hidden, "{name} pad {pad}");
                    let grid = if suffix.is_empty() { normal } else { swapped };
                    check_cern_amplifier_lead(&name, p, grid)?;
                }
                let entry = placement(item, 1, style)?;
                let mut editor = crate::Editor::default();
                let state = editor.place_model(&entry, Point::new(100, 100))?;
                let part = &state.parts[0];
                let body = library_symbol::embedded(part).ok_or(&name)?;
                assert_eq!(body.style, style, "{name}");
                let places = part
                    .pin_places()
                    .into_iter()
                    .map(|(pad, at)| (pad.to_owned(), at))
                    .collect::<Vec<_>>();
                assert_eq!(places.len(), pinout.len(), "{name}");
                assert_eq!(
                    first.get_or_insert_with(|| places.clone()),
                    &places,
                    "{name}"
                );
                check_amplifier_wires(&fixture, &mut editor, part, &[], 0)?;
            }
        }
    }
    Ok(())
}

// Inputs, supplies, control or reference, and output on the CERN 100 mil grid.
fn six_lead_amplifier(labels: [&'static str; 6], pads: [&'static str; 6]) -> [AmplifierPin; 6] {
    let roles = ["input", "input", "power_in", "power_in", "input", "output"];
    let normal = [[-2, -1], [-2, -3], [2, 2], [2, -6], [3, -6], [6, -2]];
    let swapped = [[-2, -3], [-2, -1], [2, 2], [2, -6], [3, -6], [6, -2]];
    std::array::from_fn::<_, 6, _>(|i| (roles[i], labels[i], pads[i], normal[i], swapped[i]))
}

// CERN uses a 100 mil grid. OP37EP omits NC 5 and exposes both offset trims.
// TLV2760, OPA836 and MAX4238/MAX4239 AUT share one SOT23-6 pinout. MAX4238/MAX4239
// ASA omits SO-8 NC pads 5 and 8. Neither MAX package has an exposed pad.
#[test]
fn cern_op_amps_keep_input_order_and_wiring_in_both_styles() -> Result<(), String> {
    let op37 = &[
        ("input", "IN-", "2", [-2, -1], [-2, -3]),
        ("input", "IN+", "3", [-2, -3], [-2, -1]),
        ("power_in", "V+", "7", [1, 2], [2, 2]),
        ("power_in", "V-", "4", [1, -6], [2, -6]),
        ("passive", "OFFSET", "8", [2, -6], [3, -6]),
        ("passive", "OFFSET", "1", [3, -6], [1, -6]),
        ("output", "OUT", "6", [6, -2], [6, -2]),
    ][..];
    let sot23 = ["4", "3", "6", "2", "5", "1"];
    let so8 = ["2", "3", "7", "4", "1", "6"];
    let tlv2760 = six_lead_amplifier(["IN-", "IN+", "VDD", "GND", "~{SHDN}", "OUT"], sot23);
    let opa836 = six_lead_amplifier(["IN-", "IN+", "V+", "V-", "~{PD}", "OUT"], sot23);
    let maxim = ["IN-", "IN+", "VCC", "GND", "~{SHDN}", "OUT"];
    let max_so8 = six_lead_amplifier(maxim, so8);
    let max_sot23 = six_lead_amplifier(maxim, sot23);
    let max4475 = six_lead_amplifier(["IN-", "IN+", "VDD", "VSS", "~{SHDN}", "OUT"], sot23);
    let lt = ["IN-", "IN+", "V+", "V-", "~{SHDN}", "OUT"];
    let lt1806 = six_lead_amplifier(lt, so8);
    let ltc6268 = six_lead_amplifier(lt, ["2", "3", "7", "5", "8", "6"]);
    let linear = ["-IN", "+IN", "V+", "V-", "~{SHDN}", "OUT"];
    let lt6200 = six_lead_amplifier(linear, so8);
    let ltc_sot23 = six_lead_amplifier(linear, sot23);
    let ada4841 = six_lead_amplifier(["-IN", "+IN", "+VS", "-VS", "~{POWER_DOWN}", "VOUT"], sot23);
    check_cern_amplifier_layouts(&[
        ("OP37", op37),
        ("TLV2760xDBV", &tlv2760[..]),
        ("OPA836IDBV", &opa836[..]),
        ("MAX4238ASA", &max_so8[..]),
        ("MAX4239ASA", &max_so8[..]),
        ("MAX4238AUT", &max_sot23[..]),
        ("MAX4239AUT", &max_sot23[..]),
        ("MAX4475AUT", &max4475[..]),
        ("LT1806CS8", &lt1806[..]),
        ("LT6200CS8", &lt6200[..]),
        ("LTC6226IS6", &ltc_sot23[..]),
        ("LTC6255CS6", &ltc_sot23[..]),
        ("LTC6268IS8", &ltc6268[..]),
        ("ADA4841-1YRJZ", &ada4841[..]),
    ])
}

// REF offsets the two INA outputs. Only MAX44284H has a shutdown input here.
#[test]
fn cern_current_sense_amplifiers_keep_wiring_in_both_styles() -> Result<(), String> {
    let ina = ["5", "4", "3", "2", "1", "6"];
    let ina190 = six_lead_amplifier(["IN-", "IN+", "VS", "GND", "REF", "OUT"], ina);
    let ina199 = six_lead_amplifier(["IN-", "IN+", "V+", "GND", "REF", "OUT"], ina);
    let max44284 = six_lead_amplifier(
        ["RS-", "RS+", "VDD", "GND", "~{SHDN}", "OUT"],
        ["4", "3", "1", "2", "6", "5"],
    );
    check_cern_amplifier_layouts(&[
        ("INA190AxIDCK", &ina190),
        ("INA199AXDCK", &ina199),
        ("MAX44284HAUT", &max44284),
    ])
}

// MAX40108ATA omits TDFN do-not-connect pads 2 and 6 and assigns no exposed pad.
// ADCMP601 LE/HYS controls latching and hysteresis.
#[test]
fn cern_controlled_devices_keep_wiring_in_both_styles() -> Result<(), String> {
    let sot23 = ["4", "3", "6", "2", "5", "1"];
    let adcmp601 = six_lead_amplifier(
        ["VP", "VN", "VCC", "GND", "LE/HYS", "Q"],
        ["3", "4", "6", "2", "5", "1"],
    );
    let lmh6703 = six_lead_amplifier(["IN-", "IN+", "V+", "V-", "~{SD}", "OUT"], sot23);
    let lt1719 = six_lead_amplifier(
        ["+IN", "-IN", "V+", "V-", "SHDN", "OUT"],
        ["3", "1", "4", "2", "6", "5"],
    );
    let max40108 = six_lead_amplifier(
        ["IN-", "IN+", "VDD", "GND", "~{SHDN}", "OUT"],
        ["4", "3", "7", "5", "8", "1"],
    );
    let max9632 = six_lead_amplifier(
        ["IN-", "IN+", "VCC", "VEE", "SHDN", "OUT"],
        ["2", "3", "7", "4", "8", "6"],
    );
    let max998 = six_lead_amplifier(["IN-", "IN+", "VCC", "GND", "~{SHDN}", "OUT"], sot23);
    check_cern_amplifier_layouts(&[
        ("ADCMP601", &adcmp601),
        ("LMH6703MF", &lmh6703),
        ("LT1719IS6", &lt1719),
        ("MAX40108ATA", &max40108),
        ("MAX9632", &max9632),
        ("MAX998EUT", &max998),
    ])
}

// Physical pad, name and ERC role. Each unit starts with the positive and negative inputs.
type CernLead = (&'static str, &'static str, &'static str);

const AD8422_LEADS: &[CernLead] = &[
    ("4", "+IN", "input"),
    ("1", "-IN", "input"),
    ("8", "+Vs", "power_in"),
    ("5", "-Vs", "power_in"),
    ("7", "Vout", "output"),
    ("2", "RG", "passive"),
    ("3", "RG", "passive"),
    ("6", "REF", "input"),
    ("9", "EP", "passive"),
];

const ADA4817_A_LEADS: &[CernLead] = &[
    ("2", "IN+", "input"),
    ("1", "IN-", "input"),
    ("14", "+Vs", "power_in"),
    ("12", "-Vs", "power_in"),
    ("13", "OUT", "output"),
    ("16", "FB", "output"),
    ("15", "~{PD}", "input"),
    ("17", "EP", "passive"),
];

const ADA4817_B_LEADS: &[CernLead] = &[
    ("10", "IN+", "input"),
    ("9", "IN-", "input"),
    ("6", "+Vs", "power_in"),
    ("4", "-Vs", "power_in"),
    ("5", "OUT", "output"),
    ("8", "FB", "output"),
    ("7", "~{PD}", "input"),
    ("17", "EP", "passive"),
];

const LT6105_LEADS: &[CernLead] = &[
    ("8", "IN+", "input"),
    ("1", "IN-", "input"),
    ("2", "V+", "power_in"),
    ("4", "V-", "power_in"),
    ("5", "OUT", "output"),
];

const LTC6256_A_LEADS: &[CernLead] = &[
    ("3", "+IN", "input"),
    ("2", "-IN", "input"),
    ("10", "V+", "power_in"),
    ("4", "V-", "power_in"),
    ("1", "OUT", "output"),
    ("5", "~{SHDN}", "input"),
];

const LTC6256_B_LEADS: &[CernLead] = &[
    ("7", "+IN", "input"),
    ("8", "-IN", "input"),
    ("10", "V+", "power_in"),
    ("4", "V-", "power_in"),
    ("9", "OUT", "output"),
    ("6", "~{SHDN}", "input"),
];

const PA92_LEADS: &[CernLead] = &[
    ("2", "IN+", "input"),
    ("1", "IN-", "input"),
    ("11", "+Vs", "power_in"),
    ("7", "-Vs", "power_in"),
    ("6", "OUT", "output"),
    ("12", "+Vs", "power_in"),
    ("8", "-Vs", "power_in"),
    ("9", "CL", "passive"),
    ("10", "CL", "passive"),
    ("4", "Cc1", "passive"),
    ("5", "Cc2", "passive"),
    ("3", "IQ", "passive"),
];

const TLV1701_LEADS: &[CernLead] = &[
    ("1", "IN+", "input"),
    ("3", "IN-", "input"),
    ("5", "V+", "power_in"),
    ("2", "V-", "power_in"),
    ("4", "OUT", "open_collector"),
];

const MAX40070_LEADS: &[CernLead] = &[
    ("A1", "IP", "input"),
    ("A3", "IM", "input"),
    ("B1", "VDD", "power_in"),
    ("B4", "GND", "power_in"),
    ("B3", "OUT", "open_collector"),
    ("A4", "REF", "output"),
    ("A2", "HYST", "input"),
    ("B2", "~{EN}", "input"),
];

const LTC6090_LEADS: &[CernLead] = &[
    ("3", "IN+", "input"),
    ("2", "IN-", "input"),
    ("7", "V+", "power_in"),
    ("4", "V-", "power_in"),
    ("6", "OUT", "output"),
    ("5", "~{TFLAG}", "open_collector"),
    ("8", "~{OD}", "input"),
    ("1", "COM", "passive"),
    ("9", "EP", "power_in"),
];

const INA181_LEADS: &[CernLead] = &[
    ("3", "IN+", "input"),
    ("4", "IN-", "input"),
    ("6", "VS", "power_in"),
    ("2", "GND", "power_in"),
    ("1", "OUT", "output"),
    ("5", "REF", "input"),
];

const INA2180_A_LEADS: &[CernLead] = &[
    ("3", "IN+", "input"),
    ("2", "IN-", "input"),
    ("8", "VS", "power_in"),
    ("4", "GND", "power_in"),
    ("1", "OUT", "output"),
];

const INA2180_B_LEADS: &[CernLead] = &[
    ("5", "IN+", "input"),
    ("6", "IN-", "input"),
    ("8", "VS", "power_in"),
    ("4", "GND", "power_in"),
    ("7", "OUT", "output"),
];

const INA180A_LEADS: &[CernLead] = &[
    ("3", "IN+", "input"),
    ("4", "IN-", "input"),
    ("5", "VS", "power_in"),
    ("2", "GND", "power_in"),
    ("1", "OUT", "output"),
];

const INA180B_LEADS: &[CernLead] = &[
    ("1", "IN+", "input"),
    ("3", "IN-", "input"),
    ("5", "VS", "power_in"),
    ("2", "GND", "power_in"),
    ("4", "OUT", "output"),
];

const ADCMP600_LEADS: &[CernLead] = &[
    ("3", "VP", "input"),
    ("4", "VN", "input"),
    ("5", "VCC", "power_in"),
    ("2", "GND", "power_in"),
    ("1", "Q", "output"),
];

const LM397_LEADS: &[CernLead] = &[
    ("3", "IN+", "input"),
    ("1", "IN-", "input"),
    ("5", "VS", "power_in"),
    ("2", "GND", "power_in"),
    ("4", "OUT", "open_collector"),
];

const AD620_LEADS: &[CernLead] = &[
    ("3", "+IN", "input"),
    ("2", "-IN", "input"),
    ("7", "+Vs", "power_in"),
    ("4", "-Vs", "power_in"),
    ("6", "Vout", "output"),
    ("1", "-RG", "passive"),
    ("8", "+RG", "passive"),
    ("5", "REF", "input"),
];

const AD8220_LEADS: &[CernLead] = &[
    ("4", "+IN", "input"),
    ("1", "-IN", "input"),
    ("8", "+Vs", "power_in"),
    ("5", "-Vs", "power_in"),
    ("7", "Vout", "output"),
    ("2", "RG", "passive"),
    ("3", "RG", "passive"),
    ("6", "REF", "input"),
];

const INA128_LEADS: &[CernLead] = &[
    ("3", "VIN+", "input"),
    ("2", "VIN-", "input"),
    ("7", "V+", "power_in"),
    ("4", "V-", "power_in"),
    ("6", "VO", "output"),
    ("1", "RG", "passive"),
    ("8", "RG", "passive"),
    ("5", "REF", "input"),
];

const INA821_LEADS: &[CernLead] = &[
    ("4", "VIN+", "input"),
    ("1", "VIN-", "input"),
    ("8", "V+", "power_in"),
    ("5", "V-", "power_in"),
    ("7", "VO", "output"),
    ("2", "RG", "passive"),
    ("3", "RG", "passive"),
    ("6", "REF", "input"),
];

const INA105_LEADS: &[CernLead] = &[
    ("3", "IN+", "input"),
    ("2", "IN-", "input"),
    ("7", "+VCC", "power_in"),
    ("4", "-VEE", "power_in"),
    ("6", "OUT", "output"),
    ("5", "SENS", "input"),
    ("1", "REF", "input"),
];

const CERN_INA213X_DIFF_A: &[CernLead] = &[
    ("3", "IN+", "input"),
    ("2", "IN-", "input"),
    ("11", "V+", "power_in"),
    ("4", "V-", "power_in"),
    ("13", "OUT", "output"),
    ("12", "SENS", "input"),
    ("14", "REF", "input"),
];

const CERN_INA213X_DIFF_B: &[CernLead] = &[
    ("5", "IN+", "input"),
    ("6", "IN-", "input"),
    ("11", "V+", "power_in"),
    ("4", "V-", "power_in"),
    ("9", "OUT", "output"),
    ("10", "SENS", "input"),
    ("8", "REF", "input"),
];

const CERN_INA21X_DCK: &[CernLead] = &[
    ("4", "IN+", "input"),
    ("5", "IN-", "input"),
    ("3", "V+", "power_in"),
    ("2", "GND", "power_in"),
    ("6", "OUT", "output"),
    ("1", "REF", "input"),
];

const CERN_AD825X_MSOP: &[CernLead] = &[
    ("10", "+IN", "input"),
    ("1", "-IN", "input"),
    ("8", "+VS", "power_in"),
    ("3", "-VS", "power_in"),
    ("2", "DGND", "power_in"),
    ("7", "OUT", "output"),
    ("9", "REF", "input"),
    ("4", "A0", "input"),
    ("5", "A1", "input"),
    ("6", "~{WR}", "input"),
];

const CERN_AD8222_A: &[CernLead] = &[
    ("4", "+IN", "input"),
    ("1", "-IN", "input"),
    ("5", "+Vs", "power_in"),
    ("8", "-Vs", "power_in"),
    ("15", "Vout", "output"),
    ("2", "RG1", "passive"),
    ("3", "RG1", "passive"),
    ("6", "REF1", "input"),
];

const CERN_AD8222_B: &[CernLead] = &[
    ("9", "+IN", "input"),
    ("12", "-IN", "input"),
    ("16", "+Vs", "power_in"),
    ("13", "-Vs", "power_in"),
    ("14", "Vout", "output"),
    ("11", "RG2", "passive"),
    ("10", "RG2", "passive"),
    ("7", "REF2", "input"),
];

const CERN_AD8222BCPZ_A: &[CernLead] = &[
    ("4", "+IN", "input"),
    ("1", "-IN", "input"),
    ("5", "+Vs", "power_in"),
    ("8", "-Vs", "power_in"),
    ("15", "Vout", "output"),
    ("2", "RG1", "passive"),
    ("3", "RG1", "passive"),
    ("6", "REF1", "input"),
    ("17", "EP", "power_in"),
];

const CERN_AD8428_LEADS: &[CernLead] = &[
    ("4", "+IN", "input"),
    ("1", "-IN", "input"),
    ("8", "+Vs", "power_in"),
    ("5", "-Vs", "power_in"),
    ("7", "Vout", "output"),
    ("2", "-FIL", "passive"),
    ("3", "+FIL", "passive"),
    ("6", "REF", "input"),
];

const CERN_AD8225_LEADS: &[CernLead] = &[
    ("3", "IN+", "input"),
    ("2", "IN-", "input"),
    ("7", "V+", "power_in"),
    ("4", "V-", "power_in"),
    ("6", "OUT", "output"),
    ("5", "REF", "input"),
];

const CERN_INA_RG_SO8: &[CernLead] = &[
    ("3", "+IN", "input"),
    ("2", "-IN", "input"),
    ("7", "V+", "power_in"),
    ("4", "V-", "power_in"),
    ("6", "VOUT", "output"),
    ("1", "RG", "passive"),
    ("8", "RG", "passive"),
    ("5", "REF", "input"),
];

const CERN_INA103_LEADS: &[CernLead] = &[
    ("1", "+IN", "input"),
    ("16", "-IN", "input"),
    ("9", "V+", "power_in"),
    ("8", "V-", "power_in"),
    ("10", "OUT", "output"),
    ("11", "SENSE", "input"),
    ("7", "REF", "input"),
    ("5", "+GD", "output"),
    ("12", "-GD", "output"),
    ("2", "+GS", "input"),
    ("15", "-GS", "input"),
    ("6", "+RG", "passive"),
    ("13", "-RG", "passive"),
    ("14", "G=100", "passive"),
    ("3", "+OFFSET", "passive"),
    ("4", "-OFFSET", "passive"),
];

const CERN_INA163UA_LEADS: &[CernLead] = &[
    ("5", "VIN+", "input"),
    ("4", "VIN-", "input"),
    ("11", "V+", "power_in"),
    ("6", "V-", "power_in"),
    ("9", "VO", "output"),
    ("8", "SENSE", "input"),
    ("10", "REF", "input"),
    ("1", "VO1", "output"),
    ("14", "VO2", "output"),
    ("3", "GS1", "passive"),
    ("12", "GS2", "passive"),
    ("2", "NC", "no_connect"),
    ("7", "NC", "no_connect"),
    ("13", "NC", "no_connect"),
];

const CERN_INA110_LEADS: &[CernLead] = &[
    ("2", "VIN+", "input"),
    ("1", "VIN-", "input"),
    ("8", "+VCC", "power_in"),
    ("7", "-VCC", "power_in"),
    ("9", "OUT", "output"),
    ("10", "Sense", "input"),
    ("6", "REF", "input"),
    ("3", "RG", "passive"),
    ("13", "x10", "passive"),
    ("12", "x100", "passive"),
    ("16", "x200", "passive"),
    ("11", "x500", "passive"),
    ("4", "IN_NULL", "passive"),
    ("5", "IN_NULL", "passive"),
    ("14", "OUT_NULL", "passive"),
    ("15", "OUT_NULL", "passive"),
];

const CERN_INA111BU_LEADS: &[CernLead] = &[
    ("5", "VIN+", "input"),
    ("4", "VIN-", "input"),
    ("13", "V+", "power_in"),
    ("7", "V-", "power_in"),
    ("11", "VO", "output"),
    ("12", "FB", "input"),
    ("10", "REF", "input"),
    ("2", "RG", "passive"),
    ("15", "RG", "passive"),
    ("1", "NC", "no_connect"),
    ("3", "NC", "no_connect"),
    ("6", "NC", "no_connect"),
    ("8", "NC", "no_connect"),
    ("9", "NC", "no_connect"),
    ("14", "NC", "no_connect"),
    ("16", "NC", "no_connect"),
];

const CERN_INA114AU_LEADS: &[CernLead] = &[
    ("5", "+IN", "input"),
    ("4", "-IN", "input"),
    ("13", "V+", "power_in"),
    ("7", "V-", "power_in"),
    ("11", "VO", "output"),
    ("12", "FB", "input"),
    ("10", "REF", "input"),
    ("2", "RG", "passive"),
    ("15", "RG", "passive"),
    ("1", "NC", "no_connect"),
    ("3", "NC", "no_connect"),
    ("6", "NC", "no_connect"),
    ("8", "NC", "no_connect"),
    ("9", "NC", "no_connect"),
    ("14", "NC", "no_connect"),
    ("16", "NC", "no_connect"),
];

const CERN_INA115_LEADS: &[CernLead] = &[
    ("5", "+IN", "input"),
    ("4", "-IN", "input"),
    ("13", "V+", "power_in"),
    ("7", "V-", "power_in"),
    ("11", "Vo", "output"),
    ("12", "FB", "input"),
    ("10", "REF", "input"),
    ("1", "Vo1", "output"),
    ("8", "Vo2", "output"),
    ("2", "GS1", "input"),
    ("15", "GS2", "input"),
    ("3", "RG", "passive"),
    ("14", "RG", "passive"),
    ("6", "NC", "no_connect"),
    ("9", "NC", "no_connect"),
    ("16", "NC", "no_connect"),
];

const CERN_INA141_LEADS: &[CernLead] = &[
    ("3", "VIN+", "input"),
    ("2", "VIN-", "input"),
    ("7", "V+", "power_in"),
    ("4", "V-", "power_in"),
    ("6", "Vo", "output"),
    ("1", "J", "passive"),
    ("8", "J", "passive"),
    ("5", "REF", "input"),
];

const CERN_INA2128_A_LEADS: &[CernLead] = &[
    ("2", "VINA+", "input"),
    ("1", "VINA-", "input"),
    ("9", "V+", "power_in"),
    ("8", "V-", "power_in"),
    ("3", "RGA", "passive"),
    ("4", "RGA", "passive"),
    ("7", "SENSEA", "input"),
    ("6", "VOA", "output"),
    ("5", "REFA", "input"),
];

const CERN_INA2128_B_LEADS: &[CernLead] = &[
    ("15", "VINB+", "input"),
    ("16", "VINB-", "input"),
    ("9", "V+", "power_in"),
    ("8", "V-", "power_in"),
    ("14", "RGB", "passive"),
    ("13", "RGB", "passive"),
    ("10", "SENSEB", "input"),
    ("11", "VOB", "output"),
    ("12", "REFB", "input"),
];

const CERN_INA143_LEADS: &[CernLead] = &[
    ("3", "R4", "passive"),
    ("2", "R1", "passive"),
    ("7", "V+", "power_in"),
    ("4", "V-", "power_in"),
    ("5", "R2", "passive"),
    ("6", "OUT", "output"),
    ("1", "R3", "passive"),
];

const CERN_INA146_LEADS: &[CernLead] = &[
    ("3", "VIN+", "input"),
    ("2", "VIN-", "input"),
    ("7", "V+", "power_in"),
    ("4", "V-", "power_in"),
    ("5", "RG", "input"),
    ("1", "REF", "input"),
    ("6", "Vo", "output"),
    ("8", "VO1", "output"),
];

const CERN_INA148_LEADS: &[CernLead] = &[
    ("3", "+IN", "input"),
    ("2", "-IN", "input"),
    ("7", "V+", "power_in"),
    ("4", "V-", "power_in"),
    ("6", "OUT", "output"),
    ("1", "REF", "input"),
];

const CERN_INA149_LEADS: &[CernLead] = &[
    ("3", "+IN", "input"),
    ("2", "-IN", "input"),
    ("1", "REFB", "input"),
    ("5", "REFA", "input"),
    ("7", "V+", "power_in"),
    ("4", "V-", "power_in"),
    ("6", "VOUT", "output"),
];

const CERN_INA217_LEADS: &[CernLead] = &[
    ("5", "+IN", "input"),
    ("4", "-IN", "input"),
    ("13", "V+", "power_in"),
    ("7", "V-", "power_in"),
    ("11", "VO", "output"),
    ("10", "REF", "input"),
    ("2", "RG1", "passive"),
    ("15", "RG2", "passive"),
    ("1", "NC", "no_connect"),
    ("3", "NC", "no_connect"),
    ("6", "NC", "no_connect"),
    ("8", "NC", "no_connect"),
    ("9", "NC", "no_connect"),
    ("12", "NC", "no_connect"),
    ("14", "NC", "no_connect"),
    ("16", "NC", "no_connect"),
];

const CERN_INA240_LEADS: &[CernLead] = &[
    ("8", "+IN", "input"),
    ("1", "-IN", "input"),
    ("6", "V+", "power_in"),
    ("2", "GND", "power_in"),
    ("5", "OUT", "output"),
    ("7", "REF1", "input"),
    ("3", "REF2", "input"),
    ("4", "NC", "passive"),
];

const CERN_INA286_LEADS: &[CernLead] = &[
    ("8", "+IN", "input"),
    ("1", "-IN", "input"),
    ("6", "V+", "power_in"),
    ("2", "GND", "power_in"),
    ("5", "OUT", "output"),
    ("7", "REF1", "input"),
    ("3", "REF2", "input"),
    ("4", "NC", "passive"),
];

const CERN_INA327_LEADS: &[CernLead] = &[
    ("3", "VIN+", "input"),
    ("2", "VIN-", "input"),
    ("9", "V+", "power_in"),
    ("5", "V+", "power_in"),
    ("4", "V-", "power_in"),
    ("8", "VO", "output"),
    ("7", "R2", "output"),
    ("1", "R1", "passive"),
    ("10", "R1", "passive"),
    ("6", "Enable", "input"),
];

const CERN_INA337_LEADS: &[CernLead] = &[
    ("3", "VIN+", "input"),
    ("2", "VIN-", "input"),
    ("7", "V+", "power_in"),
    ("4", "V-", "power_in"),
    ("6", "VO", "output"),
    ("5", "R2", "output"),
    ("1", "R1", "passive"),
    ("8", "R1", "passive"),
];

const CERN_LT1016_LEADS: &[CernLead] = &[
    ("2", "IN+", "input"),
    ("3", "IN-", "input"),
    ("5", "LE", "input"),
    ("1", "V+", "power_in"),
    ("4", "V-", "power_in"),
    ("6", "GND", "power_in"),
    ("8", "~{OUT}", "output"),
    ("7", "OUT", "output"),
];

const CERN_LATCHED_Q_COMPARATOR_LEADS: &[CernLead] = &[
    ("2", "IN+", "input"),
    ("3", "IN-", "input"),
    ("5", "LE", "input"),
    ("1", "V+", "power_in"),
    ("4", "V-", "power_in"),
    ("6", "GND", "power_in"),
    ("8", "~{Q}", "output"),
    ("7", "Q", "output"),
];

const CERN_LT1712_A_LEADS: &[CernLead] = &[
    ("2", "IN+", "input"),
    ("1", "IN-", "input"),
    ("16", "LE", "input"),
    ("4", "V+", "power_in"),
    ("3", "V-", "power_in"),
    ("15", "GND", "power_in"),
    ("13", "~{Q}", "output"),
    ("14", "Q", "output"),
];

const CERN_LT1712_B_LEADS: &[CernLead] = &[
    ("7", "IN+", "input"),
    ("8", "IN-", "input"),
    ("9", "LE", "input"),
    ("5", "V+", "power_in"),
    ("6", "V-", "power_in"),
    ("10", "GND", "power_in"),
    ("12", "~{Q}", "output"),
    ("11", "Q", "output"),
];

const CERN_LT1715_A_LEADS: &[CernLead] = &[
    ("1", "IN+", "input"),
    ("2", "IN-", "input"),
    ("10", "VCC", "power_in"),
    ("5", "VEE", "power_in"),
    ("9", "+VS", "power_in"),
    ("6", "GND", "power_in"),
    ("8", "OUT", "output"),
];

const CERN_LT1715_B_LEADS: &[CernLead] = &[
    ("4", "IN+", "input"),
    ("3", "IN-", "input"),
    ("10", "VCC", "power_in"),
    ("5", "VEE", "power_in"),
    ("9", "+VS", "power_in"),
    ("6", "GND", "power_in"),
    ("7", "OUT", "output"),
];

const CERN_LT1720_A_LEADS: &[CernLead] = &[
    ("1", "IN+", "input"),
    ("2", "IN-", "input"),
    ("8", "V+", "power_in"),
    ("5", "GND", "power_in"),
    ("7", "OUT", "output"),
];

const CERN_LT1720_B_LEADS: &[CernLead] = &[
    ("4", "IN+", "input"),
    ("3", "IN-", "input"),
    ("8", "V+", "power_in"),
    ("5", "GND", "power_in"),
    ("6", "OUT", "output"),
];

const CERN_LT1719_S8: &[CernLead] = &[
    ("2", "+IN", "input"),
    ("3", "-IN", "input"),
    ("1", "VCC", "power_in"),
    ("4", "VEE", "power_in"),
    ("8", "+VS", "power_in"),
    ("5", "GND", "power_in"),
    ("6", "SHDN", "input"),
    ("7", "OUT", "tri_state"),
];

const CERN_LTC1540_MS8: &[CernLead] = &[
    ("3", "IN+", "input"),
    ("4", "IN-", "input"),
    ("5", "HYST", "input"),
    ("6", "REF", "output"),
    ("7", "V+", "power_in"),
    ("8", "OUT", "output"),
    ("2", "V-", "power_in"),
    ("1", "GND", "power_in"),
];

const CERN_LTC6752_2_MS8: &[CernLead] = &[
    ("2", "+IN", "input"),
    ("3", "-IN", "input"),
    ("1", "VCC", "power_in"),
    ("6", "VEE", "power_in"),
    ("4", "~{SHDN}", "input"),
    ("8", "VDD", "power_in"),
    ("5", "~{LE}/HYST", "input"),
    ("7", "Q", "tri_state"),
];

const CERN_LT6100_MS8: &[CernLead] = &[
    ("8", "Vs+", "input"),
    ("1", "Vs-", "input"),
    ("3", "FIL", "passive"),
    ("2", "VCC", "power_in"),
    ("4", "VEE", "power_in"),
    ("6", "A2", "passive"),
    ("7", "A4", "passive"),
    ("5", "VOUT", "output"),
];

const CERN_LT6105_DCB: &[CernLead] = &[
    ("6", "IN+", "input"),
    ("1", "IN-", "input"),
    ("2", "V+", "power_in"),
    ("3", "V-", "power_in"),
    ("7", "EP", "passive"),
    ("4", "OUT", "output"),
];

const CERN_LTC2057_S8: &[CernLead] = &[
    ("3", "IN+", "input"),
    ("2", "IN-", "input"),
    ("1", "~{SD}", "input"),
    ("7", "V+", "power_in"),
    ("4", "V-", "power_in"),
    ("8", "SDCOM", "input"),
    ("6", "OUT", "tri_state"),
];

const CERN_LTC2057_DD: &[CernLead] = &[
    ("3", "IN+", "input"),
    ("2", "IN-", "input"),
    ("1", "~{SD}", "input"),
    ("7", "V+", "power_in"),
    ("4", "V-", "power_in"),
    ("8", "SDCOM", "input"),
    ("6", "OUT", "tri_state"),
    ("9", "EP", "power_in"),
];

const CERN_LT1122_LEADS: &[CernLead] = &[
    ("3", "IN+", "input"),
    ("2", "IN-", "input"),
    ("1", "TRIM", "passive"),
    ("7", "V+", "power_in"),
    ("4", "V-", "power_in"),
    ("5", "TRIM", "passive"),
    ("8", "OVERCOMP", "passive"),
    ("6", "OUT", "output"),
];

const CERN_LT1222_LEADS: &[CernLead] = &[
    ("3", "IN+", "input"),
    ("2", "IN-", "input"),
    ("7", "V+", "power_in"),
    ("4", "V-", "power_in"),
    ("1", "NULL", "passive"),
    ("5", "COMP", "passive"),
    ("8", "NULL", "passive"),
    ("6", "OUT", "output"),
];

const CERN_LT1206CX8_LEADS: &[CernLead] = &[
    ("3", "IN+", "input"),
    ("2", "IN-", "input"),
    ("1", "V+", "power_in"),
    ("4", "S/D", "input"),
    ("8", "V+", "power_in"),
    ("6", "V-", "power_in"),
    ("5", "COMP", "passive"),
    ("7", "OUT", "tri_state"),
];

const CERN_LT1223_LT1227_LEADS: &[CernLead] = &[
    ("3", "IN+", "input"),
    ("2", "IN-", "input"),
    ("7", "V+", "power_in"),
    ("4", "V-", "power_in"),
    ("1", "NULL", "passive"),
    ("8", "~{SHDN}", "input"),
    ("5", "NULL", "passive"),
    ("6", "OUT", "tri_state"),
];

const CERN_AD790AQ: &[CernLead] = &[
    ("2", "+IN", "input"),
    ("3", "-IN", "input"),
    ("1", "+VS", "power_in"),
    ("5", "~{LATCH}", "input"),
    ("4", "-VS", "power_in"),
    ("8", "VLOGIC", "power_in"),
    ("7", "OUT", "output"),
    ("6", "GND", "power_in"),
];

const CERN_AD790JRZ: &[CernLead] = &[
    ("4", "+IN", "input"),
    ("5", "-IN", "input"),
    ("3", "+VS", "power_in"),
    ("7", "~{LATCH}", "input"),
    ("6", "-VS", "power_in"),
    ("2", "VLOGIC", "power_in"),
    ("1", "OUT", "output"),
    ("8", "GND", "power_in"),
];

const CERN_AD8561ARZ: &[CernLead] = &[
    ("2", "IN+", "input"),
    ("3", "IN-", "input"),
    ("5", "LE", "input"),
    ("1", "V+", "power_in"),
    ("4", "V-", "power_in"),
    ("6", "GND", "power_in"),
    ("8", "~{OUT}", "output"),
    ("7", "OUT", "output"),
];

const CERN_LM319_A: &[CernLead] = &[
    ("4", "IN+", "input"),
    ("5", "IN-", "input"),
    ("11", "V+", "power_in"),
    ("6", "V-", "power_in"),
    ("3", "GND1", "power_in"),
    ("12", "OUT1", "open_collector"),
];

const CERN_LM319_B: &[CernLead] = &[
    ("9", "IN+", "input"),
    ("10", "IN-", "input"),
    ("11", "V+", "power_in"),
    ("6", "V-", "power_in"),
    ("8", "GND2", "power_in"),
    ("7", "OUT2", "open_collector"),
];

const CERN_LM6511: &[CernLead] = &[
    ("2", "IN+", "input"),
    ("3", "IN-", "input"),
    ("6", "BAL/STRB", "passive"),
    ("5", "BAL", "passive"),
    ("8", "V+", "power_in"),
    ("4", "V-", "power_in"),
    ("1", "GND", "power_in"),
    ("7", "OUT", "open_collector"),
];

const CERN_MAX912_A: &[CernLead] = &[
    ("8", "IN+", "input"),
    ("7", "IN-", "input"),
    ("11", "V+", "power_in"),
    ("6", "V-", "power_in"),
    ("14", "GND", "power_in"),
    ("3", "GND", "power_in"),
    ("4", "LE", "input"),
    ("2", "~{Q}", "output"),
    ("1", "Q", "output"),
];

const CERN_MAX912_B: &[CernLead] = &[
    ("9", "IN+", "input"),
    ("10", "IN-", "input"),
    ("11", "V+", "power_in"),
    ("6", "V-", "power_in"),
    ("14", "GND", "power_in"),
    ("3", "GND", "power_in"),
    ("13", "LE", "input"),
    ("15", "~{Q}", "output"),
    ("16", "Q", "output"),
];

const CERN_MAX913: &[CernLead] = &[
    ("2", "IN+", "input"),
    ("3", "IN-", "input"),
    ("5", "LE", "input"),
    ("1", "V+", "power_in"),
    ("4", "V-", "power_in"),
    ("6", "GND", "power_in"),
    ("8", "~{Q}", "output"),
    ("7", "Q", "output"),
];

const CERN_MAX921: &[CernLead] = &[
    ("3", "IN+", "input"),
    ("4", "IN-", "input"),
    ("5", "HYST", "input"),
    ("6", "REF", "output"),
    ("7", "V+", "power_in"),
    ("8", "OUT", "output"),
    ("2", "V-", "power_in"),
    ("1", "GND", "power_in"),
];

const CERN_MAX961: &[CernLead] = &[
    ("1", "IN+", "input"),
    ("2", "IN-", "input"),
    ("4", "LE", "input"),
    ("8", "VCC", "power_in"),
    ("5", "GND", "power_in"),
    ("3", "SHDN", "input"),
    ("7", "~{Q}", "tri_state"),
    ("6", "Q", "tri_state"),
];

const CERN_AD8000_LEADS: &[CernLead] = &[
    ("3", "IN+", "input"),
    ("2", "IN-", "input"),
    ("8", "~{PD}", "input"),
    ("7", "V+", "power_in"),
    ("4", "V-", "power_in"),
    // FB (pad 1) is a secondary bond to OUT.
    ("1", "FB", "bidirectional"),
    // EP (pad 9): exposed pad, connect to ground.
    ("9", "EP", "power_in"),
    ("6", "OUT", "output"),
];

const CERN_AD8021_LEADS: &[CernLead] = &[
    ("3", "IN+", "input"),
    ("2", "IN-", "input"),
    ("1", "LOGIC_REF", "input"),
    ("8", "~{DS}", "input"),
    ("7", "V+", "power_in"),
    ("4", "V-", "power_in"),
    ("5", "COMP", "passive"),
    ("6", "OUT", "tri_state"),
];

const CERN_AD8099_LEADS: &[CernLead] = &[
    ("3", "IN+", "input"),
    ("2", "IN-", "input"),
    // EP (pad 9): exposed pad, connect to ground.
    ("9", "EP", "power_in"),
    ("8", "~{DS}", "input"),
    ("7", "V+", "power_in"),
    ("4", "V-", "power_in"),
    // FB (pad 1) is a secondary bond to OUT.
    ("1", "FB", "bidirectional"),
    ("5", "CC", "passive"),
    ("6", "OUT", "tri_state"),
];

const CERN_AD829_LEADS: &[CernLead] = &[
    ("3", "IN+", "input"),
    ("2", "IN-", "input"),
    ("1", "NULL", "passive"),
    ("7", "V+", "power_in"),
    ("4", "V-", "power_in"),
    ("5", "CCOMP", "passive"),
    ("8", "NULL", "passive"),
    ("6", "OUT", "output"),
];

const CERN_AD844_LEADS: &[CernLead] = &[
    ("3", "IN+", "input"),
    ("2", "IN-", "input"),
    ("1", "NULL", "passive"),
    ("7", "V+", "power_in"),
    ("4", "V-", "power_in"),
    ("8", "NULL", "passive"),
    ("5", "TZ", "passive"),
    ("6", "OUT", "output"),
];

// ADA4817-1ACPZ LFCSP: EP is optional; connect it to ground or the negative supply, or leave it floating. Drive ~{PD}.
const CERN_ADA4817_1ACPZ_LEADS: &[CernLead] = &[
    ("4", "IN+", "input"),
    ("3", "IN-", "input"),
    ("8", "+Vs", "power_in"),
    ("5", "-Vs", "power_in"),
    ("7", "OUT", "output"),
    ("2", "FB", "bidirectional"),
    ("1", "~{PD}", "input"),
    ("9", "EP", "passive"),
];

// ADA4817-1ARDZ SOIC: EP is optional; connect it to ground or the negative supply, or leave it floating. Drive ~{PD}.
const CERN_ADA4817_1ARDZ_LEADS: &[CernLead] = &[
    ("3", "IN+", "input"),
    ("2", "IN-", "input"),
    ("7", "+Vs", "power_in"),
    ("4", "-Vs", "power_in"),
    ("6", "OUT", "output"),
    ("1", "FB", "bidirectional"),
    ("8", "~{PD}", "input"),
    ("9", "EP", "passive"),
];

// ADA4898-1YRDZ SOIC: EP is optional; connect it to V- or leave it floating. ~{PD} does not make the output high impedance.
const CERN_ADA4898_1YRDZ_LEADS: &[CernLead] = &[
    ("3", "IN+", "input"),
    ("2", "IN-", "input"),
    ("7", "V+", "power_in"),
    ("4", "V-", "power_in"),
    ("6", "OUT", "output"),
    ("8", "~{PD}", "input"),
    ("9", "EP", "passive"),
];

// ADA4899-1YCPZ LFCSP: EP must be connected to ground. ~{DIS} makes OUT high impedance.
const CERN_ADA4899_1YCPZ_LEADS: &[CernLead] = &[
    ("4", "IN+", "input"),
    ("3", "IN-", "input"),
    ("8", "V+", "power_in"),
    ("5", "V-", "power_in"),
    ("7", "OUT", "tri_state"),
    ("2", "FB", "bidirectional"),
    ("1", "~{DIS}", "input"),
    ("9", "EP", "power_in"),
];

// ADA4899-1YRDZ SOIC: EP must be connected to ground. ~{DIS} makes OUT high impedance.
const CERN_ADA4899_1YRDZ_LEADS: &[CernLead] = &[
    ("3", "IN+", "input"),
    ("2", "IN-", "input"),
    ("7", "V+", "power_in"),
    ("4", "V-", "power_in"),
    ("5", "V-", "power_in"),
    ("6", "OUT", "tri_state"),
    ("1", "FB", "bidirectional"),
    ("8", "~{DIS}", "input"),
    ("9", "EP", "power_in"),
];

const CERN_AMPLIFIER_UNITS: &[(&str, &[&[CernLead]])] = &[
    ("AD790AQ", &[CERN_AD790AQ]),
    ("AD790JRZ", &[CERN_AD790JRZ]),
    ("AD8561ARZ", &[CERN_AD8561ARZ]),
    ("LM219", &[CERN_LM319_A, CERN_LM319_B]),
    ("LM319", &[CERN_LM319_A, CERN_LM319_B]),
    ("LM6511", &[CERN_LM6511]),
    ("MAX912", &[CERN_MAX912_A, CERN_MAX912_B]),
    ("MAX913", &[CERN_MAX913]),
    ("MAX921", &[CERN_MAX921]),
    ("MAX961", &[CERN_MAX961]),
    ("AD8000YRDZ", &[CERN_AD8000_LEADS]),
    ("AD8021", &[CERN_AD8021_LEADS]),
    ("AD8099ARD", &[CERN_AD8099_LEADS]),
    ("AD829JR", &[CERN_AD829_LEADS]),
    ("AD844xQ", &[CERN_AD844_LEADS]),
    ("ADA4817-1ACPZ", &[CERN_ADA4817_1ACPZ_LEADS]),
    ("ADA4817-1ARDZ", &[CERN_ADA4817_1ARDZ_LEADS]),
    ("ADA4898-1YRDZ", &[CERN_ADA4898_1YRDZ_LEADS]),
    ("ADA4899-1YCPZ", &[CERN_ADA4899_1YCPZ_LEADS]),
    ("ADA4899-1YRDZ", &[CERN_ADA4899_1YRDZ_LEADS]),
    ("LT1016", &[CERN_LT1016_LEADS]),
    ("LT1116", &[CERN_LATCHED_Q_COMPARATOR_LEADS]),
    ("LT1711", &[CERN_LATCHED_Q_COMPARATOR_LEADS]),
    ("LT1712", &[CERN_LT1712_A_LEADS, CERN_LT1712_B_LEADS]),
    ("LT1715", &[CERN_LT1715_A_LEADS, CERN_LT1715_B_LEADS]),
    ("LT1720", &[CERN_LT1720_A_LEADS, CERN_LT1720_B_LEADS]),
    ("LT1719IS8", &[CERN_LT1719_S8]),
    ("LTC1540", &[CERN_LTC1540_MS8]),
    ("LTC6752IMS8-2", &[CERN_LTC6752_2_MS8]),
    ("LT6100", &[CERN_LT6100_MS8]),
    ("LT6105xDCB", &[CERN_LT6105_DCB]),
    ("LTC2057xS8", &[CERN_LTC2057_S8]),
    ("LTC2057HVHDD", &[CERN_LTC2057_DD]),
    ("LT1122", &[CERN_LT1122_LEADS]),
    ("LT1222", &[CERN_LT1222_LEADS]),
    ("LT1206CX8", &[CERN_LT1206CX8_LEADS]),
    ("LT1223", &[CERN_LT1223_LT1227_LEADS]),
    ("LT1227", &[CERN_LT1223_LT1227_LEADS]),
    ("INA103", &[CERN_INA103_LEADS]),
    ("INA163UA", &[CERN_INA163UA_LEADS]),
    ("INA110", &[CERN_INA110_LEADS]),
    ("INA111BU", &[CERN_INA111BU_LEADS]),
    ("INA114AU", &[CERN_INA114AU_LEADS]),
    ("INA115", &[CERN_INA115_LEADS]),
    ("INA141", &[CERN_INA141_LEADS]),
    ("INA2128U", &[CERN_INA2128_A_LEADS, CERN_INA2128_B_LEADS]),
    ("INA143", &[CERN_INA143_LEADS]),
    ("INA146", &[CERN_INA146_LEADS]),
    ("INA148", &[CERN_INA148_LEADS]),
    ("INA149", &[CERN_INA149_LEADS]),
    ("INA217AIDW", &[CERN_INA217_LEADS]),
    ("INA240AxD", &[CERN_INA240_LEADS]),
    ("INA286", &[CERN_INA286_LEADS]),
    ("INA327", &[CERN_INA327_LEADS]),
    ("INA337", &[CERN_INA337_LEADS]),
    ("INA2132", &[CERN_INA213X_DIFF_A, CERN_INA213X_DIFF_B]),
    ("INA2133", &[CERN_INA213X_DIFF_A, CERN_INA213X_DIFF_B]),
    ("INA2134", &[CERN_INA213X_DIFF_A, CERN_INA213X_DIFF_B]),
    ("INA210xIDCK", &[CERN_INA21X_DCK]),
    ("INA213xIDCK", &[CERN_INA21X_DCK]),
    ("INA214xIDCK", &[CERN_INA21X_DCK]),
    ("AD8250", &[CERN_AD825X_MSOP]),
    ("AD8251", &[CERN_AD825X_MSOP]),
    ("AD8253", &[CERN_AD825X_MSOP]),
    ("AD8222", &[CERN_AD8222_A, CERN_AD8222_B]),
    ("AD8222-", &[CERN_AD8222_A, CERN_AD8222_B]),
    ("AD8428", &[CERN_AD8428_LEADS]),
    ("AD8225", &[CERN_AD8225_LEADS]),
    ("INA188", &[CERN_INA_RG_SO8]),
    ("INA333", &[CERN_INA_RG_SO8]),
    ("AD8222BCPZ", &[CERN_AD8222BCPZ_A, CERN_AD8222_B]),
    ("INA111BP", &[INA128_LEADS]),
    ("INA114BP", &[INA128_LEADS]),
    ("INA121", &[INA128_LEADS]),
    ("INA128", &[INA128_LEADS]),
    ("INA821", &[INA821_LEADS]),
    ("INA828", &[INA128_LEADS]),
    ("INA849", &[INA821_LEADS]),
    ("AD8276", &[INA105_LEADS]),
    ("AMP03GP", &[INA105_LEADS]),
    ("AMP03GS", &[INA105_LEADS]),
    ("INA105K", &[INA105_LEADS]),
    ("INA106", &[INA105_LEADS]),
    ("INA132", &[INA105_LEADS]),
    ("INA133", &[INA105_LEADS]),
    ("INA134", &[INA105_LEADS]),
    ("AD620", &[AD620_LEADS]),
    ("AD623", &[AD620_LEADS]),
    ("AD627", &[AD620_LEADS]),
    ("AD8220", &[AD8220_LEADS]),
    ("AD8221", &[AD8220_LEADS]),
    ("AD8236", &[AD8220_LEADS]),
    ("AD8421", &[AD8220_LEADS]),
    ("AD8422", &[AD8220_LEADS]),
    ("AD8429", &[AD8220_LEADS]),
    ("MAX40070ANA16", &[MAX40070_LEADS]),
    ("LTC6090CS8E", &[LTC6090_LEADS]),
    ("INA181", &[INA181_LEADS]),
    ("INA2180", &[INA2180_A_LEADS, INA2180_B_LEADS]),
    ("INA180A", &[INA180A_LEADS]),
    ("INA180B", &[INA180B_LEADS]),
    ("ADCMP600", &[ADCMP600_LEADS]),
    ("LM397", &[LM397_LEADS]),
    ("AD8422ACP", &[AD8422_LEADS]),
    ("ADA4817-2ACPZ", &[ADA4817_A_LEADS, ADA4817_B_LEADS]),
    ("LT6105xMS8", &[LT6105_LEADS]),
    ("LTC6256CMS", &[LTC6256_A_LEADS, LTC6256_B_LEADS]),
    ("PA92", &[PA92_LEADS]),
    ("TLV1701", &[TLV1701_LEADS]),
];

fn has_layout(channels: &[(&str, &[&[CernLead]])], name: &str) -> bool {
    let base = name.trim_end_matches(" [alt]");
    channels.iter().any(|(id, _)| *id == base)
}

fn check_cern_pin_map(
    name: &str,
    unit: usize,
    body: &tiara_parts::drawing::Drawing,
    leads: &[CernLead],
) -> Result<(), String> {
    assert_eq!(body.pins.len(), leads.len(), "{name} unit {unit}");
    for &(pad, label, role) in leads {
        let pin = body
            .terminal(pad)
            .ok_or_else(|| format!("{name} missing {pad}"))?;
        assert_eq!(pin.name, label, "{name} unit {unit} pad {pad}");
        assert_eq!(pin.electrical, role, "{name} unit {unit} pad {pad}");
        assert!(!pin.hidden, "{name} unit {unit} pad {pad}");
    }
    Ok(())
}

fn check_cern_unit_body(
    name: &str,
    unit: usize,
    part: &tiara_circuit::schematic_document::Part,
    leads: &[CernLead],
) -> Result<(), String> {
    let body = library_symbol::embedded(part).ok_or(name)?;
    check_cern_pin_map(name, unit, body, leads)?;
    if has_layout(microwave::CHANNELS, name) {
        microwave::check(name, body);
        return Ok(());
    }
    if has_layout(wideband::CHANNELS, name) {
        return wideband::check(name, unit, body);
    }
    if has_layout(gain::CHANNELS, name) {
        return gain::check(name, unit, body);
    }
    if has_layout(converters::CHANNELS, name) {
        converters::check(name, body);
        return Ok(());
    }
    if has_layout(precision::CHANNELS, name) {
        return precision::check(name, body);
    }
    if has_layout(buffers::CHANNELS, name) {
        return buffers::check(name, body);
    }
    if has_layout(line_stages::CHANNELS, name) {
        return line_stages::check(name, unit, body);
    }
    if has_layout(supplement::CHANNELS, name) {
        return supplement::check(name, body);
    }
    if has_layout(receivers::CHANNELS, name) {
        return receivers::check(name, unit, body);
    }
    check_cern_input_order(name, unit, body, leads)
}

fn check_cern_input_order(
    name: &str,
    unit: usize,
    body: &tiara_parts::drawing::Drawing,
    leads: &[CernLead],
) -> Result<(), String> {
    if unit == 3 && matches!(name, "ADCMP562BRQZ" | "ADCMP563BCPZ" | "ADCMP563BRQZ") {
        return Ok(());
    }
    if name == "OPA3692" && unit == 4 {
        return Ok(());
    }
    if name == "OPA2673" {
        let positive_b = body.terminal("10").ok_or(name)?;
        let negative_b = body.terminal("11").ok_or(name)?;
        assert!(positive_b.position_nm[1] < negative_b.position_nm[1]);
    }
    if name == "ADCMP551" {
        let positive_b = body.terminal("9").ok_or(name)?;
        let negative_b = body.terminal("10").ok_or(name)?;
        assert!(positive_b.position_nm[1] < negative_b.position_nm[1]);
    }
    let &[(plus, ..), (minus, ..), ..] = leads else {
        return Err(format!("{name} unit {unit} lacks inputs"));
    };
    // The alternate INA143 exchanges the two resistor pairs for a gain of 0.1.
    // The positive contact stays below the negative one in both layouts.
    let (plus, minus) = if name == "INA143 [alt]" {
        ("1", "5")
    } else {
        (plus, minus)
    };
    let positive = body.terminal(plus).ok_or(name)?;
    let negative = body.terminal(minus).ok_or(name)?;
    let positive_first = matches!(
        name.trim_end_matches(" [alt]"),
        "ADCMP600"
            | "OPA3692"
            | "OPA653"
            | "OPA692IDBV"
            | "OPA564AIDWP"
            | "OPA857"
            | "AD8475ARMZ"
            | "AD8476ARMZ"
            | "AD8476BRMZ"
            | "ADA4922-1"
            | "ADA4941-1YRZ"
            | "ADL5562"
            | "ADL5565"
            | "ADCMP562BRQZ"
            | "ADCMP563BCPZ"
            | "ADCMP563BRQZ"
            | "ADCMP573BCPZ"
            | "ADCMP582BCPZ"
            | "ADCMP603"
            | "ADCMP604"
            | "ADCMP605BCPZ"
            | "MAX40070ANA16"
            | "LT1016"
            | "LT1116"
            | "LT1711"
            | "LT1712"
            | "LT1720"
            | "LT1719IS8"
            | "LTC1540"
            | "LTC6752IMS8-2"
            | "LT6100"
            | "AD8561ARZ"
            | "LM219"
            | "LM319"
            | "MAX912"
            | "MAX913"
            | "MAX921"
            | "MAX961"
    );
    let plus_above = positive.position_nm[1] > negative.position_nm[1];
    assert_eq!(
        plus_above,
        (name.ends_with(" [alt]") && name != "INA143 [alt]") != positive_first,
        "{name} unit {unit}"
    );
    Ok(())
}

fn check_cern_shared_pads(name: &str, seen: &mut Vec<(String, Point)>, places: &[(String, Point)]) {
    for (pad, at) in places {
        if let Some((_, first)) = seen.iter().find(|(known, _)| known == pad) {
            assert_eq!(first, at, "{name} pad {pad}");
            continue;
        }
        seen.push((pad.clone(), *at));
    }
}

fn cern_unit_bonds(model: &str, unit: usize) -> &'static [&'static [&'static str]] {
    match model {
        "NPTB00004A" => &[&["2", "3"], &["6", "7"]],
        "TGA2237-SM" => &[&[
            "1", "2", "4", "6", "8", "9", "16", "17", "19", "21", "23", "24", "25", "32", "33",
        ]],
        "TGA3042-SM" => &[
            &["1", "3", "9", "11", "17"],
            &["4", "16"],
            &["5", "15"],
            &["6", "14"],
        ],
        "LMH6518SQ" => &[&["5", "8", "17"]],
        "MAX9626" => &[&["10", "11", "13"]],
        "THS3491IRGT" => &[&["10", "11"]],
        "Monolithic Amplifier Type 1 Tab" | "PHA-101+" => &[&["2", "4"]],
        "LT1497CS" if unit == 3 => &[&["1", "6", "8", "9", "16"]],
        "LT1970A" => &[&["1", "10", "11", "20", "21"]],
        "A225" => &[&["4", "2", "9"]],
        "LT6018xDE" => &[&["7", "13"]],
        "MCP629-E-ML" | "MCP659-E-ML" if unit == 5 => &[&["11", "17"]],
        "BUF802IRGT" => &[&["5", "8"]],
        "LME49600" => &[&["3", "6"]],
        "LMH6321TS" => &[&["4", "8"]],
        "ADCMP603" | "ADCMP605BCPZ" => &[&["3", "5", "9", "11", "13"]],
        "ADA4870" => &[&["14", "8", "15", "16", "17"]],
        "OPA593" => &[&["6", "13"]],
        "LT1739CFE" if unit == 3 => &[&["1", "10", "11", "20", "21"]],
        "LT1739CUE" if unit == 3 => &[&["7", "12", "13"]],
        "LMH7324SQ" => match unit {
            1 => &[&["4", "29"]],
            2 => &[&["5", "12"]],
            3 => &[&["13", "20"]],
            4 => &[&["21", "28"]],
            _ => &[],
        },
        "PA92" | "PA93" => &[&["7", "8"], &["9", "10"], &["11", "12"]],
        "Buffer AmplifierType4" | "LMH6321MR" | "LTC6090CS8E" | "LM7372MR" => &[&["4", "9"]],
        // MAX912 stacks both ground pads on one wire endpoint.
        "MAX912" => &[&["14", "3"]],
        "LT6105xDCB" => &[&["3", "7"]],
        "AD8000YRDZ" | "AD8099ARD" | "ADA4817-1ARDZ" | "ADA4899-1YRDZ" => &[&["6", "1"]],
        "ADA4817-1ACPZ" | "ADA4899-1YCPZ" => &[&["7", "2"]],
        _ => opa::bonds(model).unwrap_or_else(|| drivers::bonds(model, unit)),
    }
}

fn cern_single_layout(model: &str) -> bool {
    buffers::single_layout(model)
        || gain::single_layout(model)
        || has_layout(microwave::CHANNELS, model)
        || (has_layout(wideband::CHANNELS, model) && model != "THS3491IRGT")
        || has_layout(converters::CHANNELS, model)
        || matches!(model, "MCP629-E-ML" | "MCP659-E-ML")
        || (has_layout(line_stages::CHANNELS, model) && model != "TLV3604")
        || (has_layout(supplement::CHANNELS, model)
            && !matches!(
                model,
                "TLV7031QDBV" | "TLV9001IDCK" | "LMH6609MF" | "OPA593" | "INA293B"
            ))
        || (has_layout(receivers::CHANNELS, model)
            && !matches!(model, "AD8494" | "ADA4861" | "ADA4004-4ACPZ"))
        || (has_layout(opa::CHANNELS, model)
            && !matches!(
                model,
                "OPA454"
                    | "OPA541AM"
                    | "OPA541AP"
                    | "OPA547"
                    | "OPA548"
                    | "OPA548F"
                    | "OPA549"
                    | "OPA818IDRG"
            ))
        || (has_layout(drivers::CHANNELS, model) && !matches!(model, "AD8476ARMZ" | "AD8476BRMZ"))
        || has_layout(adcmp::CHANNELS, model)
        || matches!(
            model,
            "INA111BP"
                | "INA114BP"
                | "INA121"
                | "INA128"
                | "INA821"
                | "INA828"
                | "INA849"
                | "INA333"
                | "INA188"
                | "INA103"
                | "INA163UA"
                | "INA110"
                | "INA111BU"
                | "INA114AU"
                | "INA115"
                | "INA141"
                | "INA2128U"
                | "INA146"
                | "INA148"
                | "INA149"
                | "INA217AIDW"
                | "INA240AxD"
                | "INA286"
                | "MAX40070ANA16"
        )
}

#[test]
fn cern_amplifier_units_keep_pad_roles_and_contacts_in_both_styles() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/cern/SchLib/Operational Amplifiers.kicad_sym");
    let items = files::load(&path, None)?;
    for &(model, units) in CERN_AMPLIFIER_UNITS
        .iter()
        .chain(adcmp::CHANNELS)
        .chain(drivers::CHANNELS)
        .chain(opa::CHANNELS)
        .chain(receivers::CHANNELS)
        .chain(supplement::CHANNELS)
        .chain(buffers::CHANNELS)
        .chain(precision::CHANNELS)
        .chain(converters::CHANNELS)
        .chain(gain::CHANNELS)
        .chain(wideband::CHANNELS)
        .chain(microwave::CHANNELS)
        .chain(line_stages::CHANNELS)
    {
        for suffix in ["", " [alt]"] {
            if cern_single_layout(model) && !suffix.is_empty() {
                continue;
            }
            let name = format!("{model}{suffix}");
            let item = items.iter().find(|i| i.name == name).ok_or(&name)?;
            let mut shared = Vec::new();
            for (index, leads) in units.iter().enumerate() {
                let unit = index + 1;
                let mut first = None;
                for style in [1, 2] {
                    let entry = placement(item, unit.try_into().map_err(|_| "unit")?, style)?;
                    let mut editor = crate::Editor::default();
                    let state = editor.place_model(&entry, Point::new(100, 100))?;
                    let part = &state.parts[0];
                    check_cern_unit_body(&name, unit, part, leads)?;
                    let places = part
                        .pin_places()
                        .into_iter()
                        .map(|(pad, at)| (pad.to_owned(), at))
                        .collect::<Vec<_>>();
                    assert_eq!(
                        first.get_or_insert_with(|| places.clone()),
                        &places,
                        "{name} unit {unit}"
                    );
                    check_cern_shared_pads(&name, &mut shared, &places);
                    let bonds = cern_unit_bonds(model, unit);
                    let nc = leads.iter().filter(|lead| lead.2 == "no_connect").count();
                    check_amplifier_wires(&fixture, &mut editor, part, bonds, nc)?;
                }
            }
        }
    }
    Ok(())
}

#[test]
fn cern_amplifier_units_wire_ltc2057_exposed_pad() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/cern/SchLib/Operational Amplifiers.kicad_sym");
    let items = files::load(&path, None)?;
    for name in ["LTC2057HVHDD", "LTC2057HVHDD [alt]"] {
        let item = items
            .iter()
            .find(|i| i.name == name)
            .ok_or_else(|| format!("missing {name}"))?;
        for style in [1, 2] {
            let entry = placement(item, 1, style)?;
            let mut editor = crate::Editor::default();
            let state = editor.place_model(&entry, Point::new(100, 100))?;
            let part = &state.parts[0];
            let body = library_symbol::embedded(part).ok_or("lost amplifier")?;
            let places = part.pin_places();
            let terminal_at = |pad: &str| {
                places
                    .iter()
                    .find(|(p, _)| *p == pad)
                    .map(|(_, at)| *at)
                    .ok_or_else(|| format!("{name} style {style}: no pad {pad}"))
            };
            let pad_top = terminal_at("9")?;
            let pad_bottom = terminal_at("4")?;
            assert!(pad_top.y < pad_bottom.y);
            // Take the external wire past the output without touching it.
            let lane_x = places
                .iter()
                .map(|(_, p)| p.x)
                .max()
                .ok_or("no terminals")?
                + 3;
            let ep_lane = pad_top.y - 3;
            let supply_lane = pad_bottom.y + 3;
            let ep_stub = Point::new(pad_top.x, ep_lane);
            let ep_corner = Point::new(lane_x, ep_lane);
            let supply_corner = Point::new(lane_x, supply_lane);
            let supply_stub = Point::new(pad_bottom.x, supply_lane);
            let wires = [
                (pad_top, ep_stub),
                (ep_stub, ep_corner),
                (ep_corner, supply_corner),
                (supply_corner, supply_stub),
                (supply_stub, pad_bottom),
            ];
            editor.wire_test_terminals(&wires)?;
            let file = fixture.0.join("ltc2057.tsm");
            editor.save(&file)?;
            let doc = tiara_core::macro_file::read(&file)
                .map_err(|e| e.to_string())?
                .circuit;
            assert_eq!(library_symbol::embedded(&doc.parts()[0]), Some(body));
            let nets = netlist::nets(&doc);
            let net = nets
                .iter()
                .find(|net| net.holds(pad_top))
                .ok_or_else(|| format!("{name} style {style}: lost EP connection"))?;
            assert!(
                net.holds(pad_bottom),
                "{name} style {style}: EP not joined to V-"
            );
            assert_eq!(
                net.pins.len(),
                2,
                "{name} style {style}: extra pins on EP net"
            );
            assert!(
                net.pins.contains(&(part.id, "9".into())),
                "{name} style {style}"
            );
            assert!(
                net.pins.contains(&(part.id, "4".into())),
                "{name} style {style}"
            );
        }
    }
    Ok(())
}

#[test]
fn cern_amplifier_units_have_unique_pad_numbers() -> Result<(), String> {
    let _fixture = Fixture::new()?;
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/cern/SchLib/Operational Amplifiers.kicad_sym");
    let items = files::load(&path, None)?;
    let mut symbols = 0_usize;
    let mut conflicts = Vec::new();
    for item in &items {
        let Asset::Symbol(symbol) = &item.asset else {
            continue;
        };
        symbols += 1;
        for (index, a) in symbol.pins.iter().enumerate() {
            if a.number.is_empty() {
                continue;
            }
            for b in symbol.pins.iter().skip(index + 1) {
                let same_unit = a.unit == 0 || b.unit == 0 || a.unit == b.unit;
                let same_style = a.style == 0 || b.style == 0 || a.style == b.style;
                if a.number == b.number && same_unit && same_style {
                    conflicts.push(format!(
                        "{}: pad {:?} used by {:?} (unit {}, style {}, hidden {}) and {:?} (unit {}, style {}, hidden {})",
                        item.name,
                        a.number,
                        a.name,
                        a.unit,
                        a.style,
                        a.hidden,
                        b.name,
                        b.unit,
                        b.style,
                        b.hidden,
                    ));
                }
            }
        }
    }
    assert!(symbols > 0, "no symbols loaded from {}", path.display());
    assert!(
        conflicts.is_empty(),
        "{} duplicate pad number(s) in {} of {symbols} symbol(s):\n{}",
        conflicts.len(),
        path.display(),
        conflicts.join("\n"),
    );
    Ok(())
}

#[test]
fn cern_amplifier_units_check_current_sense_gain() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("shunt.tsm");
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/cern/SchLib/Operational Amplifiers.kicad_sym");
    let items = files::load(&path, None)?;
    for (model, rated_gain) in [
        ("INA210xIDCK", 200_u32),
        ("INA213xIDCK", 50),
        ("INA214xIDCK", 100),
    ] {
        let input = format!("{}k", 1000 / rated_gain);
        let mut expected = ["1M", "1M", input.as_str(), input.as_str()];
        expected.sort_unstable();
        for suffix in ["", " [alt]"] {
            let name = format!("{model}{suffix}");
            let item = items.iter().find(|i| i.name == name).ok_or(&name)?;
            let (_, body) = super::wiring::probe_unit(item, 1, 1, &[], &saved)?;
            let mut values: Vec<_> = body
                .artwork
                .graphics
                .iter()
                .filter_map(|g| match &g.geometry {
                    tiara_parts::drawing::Geometry::Text { label } => Some(label.value.trim()),
                    _ => None,
                })
                .filter(|value| value.ends_with(['k', 'M']))
                .collect();
            values.sort_unstable();
            if values != expected {
                return Err(format!(
                    "{name}: resistor labels {values:?}, expected {expected:?} for {rated_gain} V/V"
                ));
            }
        }
    }
    Ok(())
}
