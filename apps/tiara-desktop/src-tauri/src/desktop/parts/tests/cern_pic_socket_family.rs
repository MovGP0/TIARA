use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::{probe_groups, probe_unit};
use super::{Asset, Fixture, placement};
use tiara_circuit::schematic_document::Point;
use tiara_parts::drawing::{Drawing, Geometry};

// Physical pad order in Microchip DS40001341F p. 6 and DS39582C pp. 2-3.
const F727: &str = "RC7 RD4 RD5 RD6 RD7 VSS VDD RB0 RB1 RB2 RB3 NC NC RB4 RB5 RB6 RB7 RE3 RA0 RA1 RA2 RA3 RA4 RA5 RE0 RE1 RE2 VDD VSS RA7 RA6 RC0 NC NC RC1 RC2 RC3 RD0 RD1 RD2 RD3 RC4 RC5 RC6";
const SP: &str = "~{MCLR} RA0 RA1 RA2 RA3 RA4 RA5 VSS OSC1 OSC2 RC0 RC1 RC2 RC3 RC4 RC5 RC6 RC7 VSS VDD RB0 RB1 RB2 RB3 RB4 RB5 RB6 RB7";
const DIP: &str = "~{MCLR} RA0 RA1 RA2 RA3 RA4 RA5 RE0 RE1 RE2 VDD VSS OSC1 OSC2 RC0 RC1 RC2 RC3 RD0 RD1 RD2 RD3 RC4 RC5 RC6 RC7 RD4 RD5 RD6 RD7 VSS VDD RB0 RB1 RB2 RB3 RB4 RB5 RB6 RB7";
const PLCC: &str = "NC ~{MCLR} RA0 RA1 RA2 RA3 RA4 RA5 RE0 RE1 RE2 VDD VSS OSC1 OSC2 RC0 NC RC1 RC2 RC3 RD0 RD1 RD2 RD3 RC4 RC5 RC6 NC RC7 RD4 RD5 RD6 RD7 VSS VDD RB0 RB1 RB2 RB3 NC RB4 RB5 RB6 RB7";
const PT: &str = "RC7 RD4 RD5 RD6 RD7 VSS VDD RB0 RB1 RB2 RB3 NC NC RB4 RB5 RB6 RB7 ~{MCLR} RA0 RA1 RA2 RA3 RA4 RA5 RE0 RE1 RE2 VDD VSS OSC1 OSC2 RC0 NC NC RC1 RC2 RC3 RD0 RD1 RD2 RD3 RC4 RC5 RC6";

const DEVICES: [(&str, &str, usize); 6] = [
    ("PIC16F727-I/PT", F727, 100),
    ("PIC16F876A-E/SP", SP, 54),
    ("PIC16F877A-E/P", DIP, 79),
    ("PIC16F877A-I/L", PLCC, 79),
    ("PIC16F877A-I/P", DIP, 79),
    ("PIC16F877A-I/PT", PT, 79),
];
fn verify_package(body: &Drawing, order: &str) -> Result<(), String> {
    assert_eq!(body.pins.len(), order.split_whitespace().count());
    for (i, signal) in order.split_whitespace().enumerate() {
        let pad = (i + 1).to_string();
        let pin = body.terminal(&pad).ok_or("lost terminal")?;
        assert_eq!(pin.name.split('/').next(), Some(signal), "{pad}");
        let role = match signal {
            "VDD" | "VSS" => "power_in",
            "NC" => "no_connect",
            "RE3" | "~{MCLR}" | "OSC1" => "input",
            "OSC2" => "output",
            _ => "bidirectional",
        };
        check(body, &pad, &pin.name, role)?;
        assert_eq!(pin.shape, "line");
        assert!(!pin.hidden);

        let has = |name: &str, role: &str, shape: &str| {
            pin.functions
                .iter()
                .any(|f| f.name == name && f.electrical == role && f.shape == shape)
        };
        match signal {
            "RE3" | "~{MCLR}" => {
                assert!(has("MCLR", "input", "inverted"));
                assert!(has("VPP", "power_in", "line"));
            }
            "RA4" if order != F727 => assert!(has("C1OUT", "open_collector", "line")),
            "RC0" => assert!(has("T1CKI", "input", "clock")),
            "RA5" => assert!(has("SS", "input", "inverted")),
            "RE0" | "RE1" | "RE2" if order != F727 => {
                let strobe = match signal {
                    "RE0" => "RD",
                    "RE1" => "WR",
                    _ => "CS",
                };
                assert!(has(strobe, "input", "inverted"));
            }
            _ => {}
        }
        assert_eq!(
            has("VCAP", "passive", "line"),
            order == F727 && matches!(signal, "RA0" | "RA5" | "RA6")
        );
    }
    Ok(())
}

#[test]
fn cern_pic_socket_overlay_tracks_the_electrical_units_without_adding_pins() -> Result<(), String> {
    let logic = library("Logic")?;
    let sockets = library("Sockets")?;
    let socket = find(&sockets, "PLCCS44_a")?;
    let item = find(&logic, "PIC16F877A-I/L_a")?;
    let chip = find(&logic, "PIC16F877A-I/L")?;
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(item.name.clone());
    };
    assert_eq!(iec_prefix(symbol), Some("KEB"));
    assert!(
        symbol.pins.is_empty()
            && symbol.exclude_from_sim
            && symbol.include_in_bom
            && symbol.on_board
    );
    assert!(symbol.field("Description").contains("non-electrical"));
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("overlay.tsm");
    for style in 1..=2 {
        let (_, wired) = probe_unit(chip, 1, style, &[], &saved)?;
        for unit in 1..=4 {
            let (_, body) = probe_unit(item, unit, style, &[], &saved)?;
            let (_, contacts) = probe_unit(socket, unit, style, &[], &saved)?;
            assert!(body.pins.is_empty());
            assert_eq!(contacts.pins.len(), 11);
            for row in 1..=11 {
                let number = (11 * (unit - 1) + row).to_string();
                let pad = contacts.terminal(&number).ok_or("missing socket contact")?;
                let expected = &wired.terminal(&number).ok_or("missing IC pin")?.name;
                let y = -2_540_000 * i32::from(row);
                assert_eq!(pad.position_nm, [-5_080_000, y]);
                for (value, height) in [(expected, y), (&number, y + 1_270_000)] {
                    assert!(
                        body.artwork
                            .graphics
                            .iter()
                            .any(|g| matches!(&g.geometry,Geometry::Text{label}
                     if label.at[1]==height && &label.value==value)),
                        "{value} on overlay unit {unit}"
                    );
                }
            }
        }
    }
    Ok(())
}
#[test]
fn cern_pic_socket_family_preserves_wiring_for_every_mode() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("pic.tsm");
    for (name, order, count) in DEVICES {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("KEB"), "{name}");
        let family = name.split('-').next().ok_or("part")?;
        let desc = symbol.field("Description");
        assert_eq!(
            desc.contains("not recommended for new designs"),
            order == SP
        );
        assert!(desc.contains("8192 x 14-bit flash"));
        let mut original = None;
        for (style, reference) in [(1, "IC1"), (2, "KEB1")] {
            let mut editor = crate::Editor::default();
            let state = editor.place_model(&placement(item, 1, style)?, Point::new(50, 50))?;
            assert_eq!(state.parts[0].label, reference);
            let (wires, body) = probe_groups(item, 1, style, &[], &saved, &[])?;
            verify_package(&body, order)?;
            assert_eq!(
                original.get_or_insert_with(|| wires.clone()),
                &wires,
                "{name}"
            );
            assert_eq!(labels(&body).contains(&family), style == 2);
            let mut choices = 0;
            // Select one function per terminal per pass, exercising every choice.
            for index in 1_u16.. {
                let modes: Vec<_> = body
                    .pins
                    .iter()
                    .filter(|pin| pin.functions.len() > usize::from(index))
                    .map(|pin| (pin.number.clone(), index))
                    .collect();
                if modes.is_empty() {
                    break;
                }
                choices += modes.len();
                let (selected, active) = probe_groups(item, 1, style, &modes, &saved, &[])?;
                assert_eq!(wires, selected, "{name}");
                for (number, choice) in modes {
                    let expected =
                        &body.terminal(&number).ok_or(name)?.functions[usize::from(choice)];
                    check(&active, &number, &expected.name, &expected.electrical)?;
                    assert_eq!(active.terminal(&number).ok_or(name)?.shape, expected.shape);
                }
            }
            assert_eq!(choices, count, "{name}");
        }
    }
    Ok(())
}
