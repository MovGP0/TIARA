use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture, placement};
use tiara_circuit::schematic_document::Point;
use tiara_parts::drawing::Drawing;

// Microchip top views in physical pad order. EP is the unnumbered
// exposed pad, numbered 29 by the CERN footprint.
const GP: &str = "VDD GP5 GP4 GP3 GP2 GP1 GP0 VSS";
const F1615: &str = "VDD RA5 RA4 RA3 RC5 RC4 RC3 RC2 RC1 RC0 RA2 RA1 RA0 VSS";
const F18855: &str = "RE3 RA0 RA1 RA2 RA3 RA4 RA5 VSS RA7 RA6 RC0 RC1 RC2 RC3 RC4 RC5 RC6 RC7 VSS VDD RB0 RB1 RB2 RB3 RB4 RB5 RB6 RB7";
const ML: &str = "RA5 NC VSS NC VSS NC RB0 RB1 RB2 RB3 NC RB4 RB5 NC RB6 RB7 VDD NC VDD RA6 RA7 NC RA0 RA1 NC RA2 RA3 RA4 EP";
const DIP: &str = "RA2 RA3 RA4 RA5 VSS RB0 RB1 RB2 RB3 RB4 RB5 RB6 RB7 VDD RA6 RA7 RA0 RA1";
const SS: &str = "RA2 RA3 RA4 RA5 VSS VSS RB0 RB1 RB2 RB3 RB4 RB5 RB6 RB7 VDD VDD RA6 RA7 RA0 RA1";
const F690: &str =
    "VDD RA5 RA4 RA3 RC5 RC4 RC3 RC6 RC7 RB7 RB6 RB5 RB4 RC2 RC1 RC0 RA2 RA1 RA0 VSS";

type Device = (&'static str, &'static str, &'static str, usize);
const DEVICES: [Device; 12] = [
    ("PIC12F683-E/SN", GP, "GP3", 28),
    ("PIC16F1615-E/P", F1615, "RA3", 73),
    ("PIC16F1615-I/P", F1615, "RA3", 73),
    ("PIC16F18855-SS", F18855, "RE3", 145),
    ("PIC16F628A-I/ML", ML, "RA5", 41),
    ("PIC16F628A-I/P", DIP, "RA5", 41),
    ("PIC16F628A-I/SO", DIP, "RA5", 41),
    ("PIC16F628A-I/SS", SS, "RA5", 41),
    ("PIC16F690-E/P", F690, "RA3", 67),
    ("PIC16F690-I/P", F690, "RA3", 67),
    ("PIC16F690-I/SO", F690, "RA3", 67),
    ("PIC16F690-I/SS", F690, "RA3", 67),
];

fn verify_package(body: &Drawing, order: &str, reset: &str) -> Result<(), String> {
    assert_eq!(body.pins.len(), order.split_whitespace().count());
    for (i, signal) in order.split_whitespace().enumerate() {
        let pad = (i + 1).to_string();
        let pin = body.terminal(&pad).ok_or("lost terminal")?;
        assert_eq!(pin.name.split('/').next(), Some(signal), "{pad}");
        let role = match signal {
            "VDD" | "VSS" => "power_in",
            "NC" => "no_connect",
            "EP" => "passive",
            _ if signal == reset => "input",
            _ => "bidirectional",
        };
        check(body, &pad, &pin.name, role)?;
        assert_eq!(pin.shape, "line");
        assert!(!pin.hidden);
        if signal == reset {
            assert_eq!(pin.name, format!("{signal}/~{{MCLR}}/VPP"));
            assert!(
                pin.functions
                    .iter()
                    .any(|f| f.name == "MCLR" && f.electrical == "input" && f.shape == "inverted")
            );
        }
        if order == F1615 && matches!(signal, "RC4" | "RC5") {
            assert_eq!(pin.name, signal);
            assert_eq!(pin.functions.first().ok_or(signal)?.name, signal);
            if signal == "RC5" {
                assert!(
                    pin.functions
                        .iter()
                        .any(|f| f.name == "DT" && f.electrical == "bidirectional")
                );
            }
        }
        if order == F18855 && signal.starts_with('R') {
            let ioc = format!("IOC{}", &signal[1..]);
            assert!(
                pin.functions
                    .iter()
                    .any(|f| f.name == ioc && f.electrical == "input")
            );
        }
        if signal == "GP0" {
            assert_eq!(pin.name, "GP0/AN0/CIN+/ICSPDAT/ULPWU");
        }
        if signal == "RA4" && reset == "RA5" {
            assert!(
                pin.functions
                    .iter()
                    .any(|f| f.name == "CMP2" && f.electrical == "open_collector")
            );
        }
        if pin.name.contains("ICSPCLK") || pin.name.contains("/PGC") {
            assert!(
                pin.functions
                    .iter()
                    .any(|f| matches!(f.name.as_str(), "PGC" | "ICSPCLK")
                        && f.electrical == "input"
                        && f.shape == "clock")
            );
        }
    }
    Ok(())
}

#[test]
fn cern_pic_midrange_preserves_wiring_for_every_mode() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("pic.tsm");
    for (name, order, reset, count) in DEVICES {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("KEB"), "{name}");
        let family = name.split('-').next().ok_or("part")?;
        let desc = symbol.field("Description");
        assert_eq!(desc.contains("check exposed pad"), order == ML);
        if order == GP {
            assert!(desc.contains("2048 x 14-bit flash"));
        }
        if order == F18855 {
            assert!(desc.contains("PIC16F18855-I/SS"));
        }
        let mut original = None;
        for (style, reference) in [(1, "IC1"), (2, "KEB1")] {
            let mut editor = crate::Editor::default();
            let state = editor.place_model(&placement(item, 1, style)?, Point::new(50, 50))?;
            assert_eq!(state.parts[0].label, reference);
            let (wires, body) = probe_groups(item, 1, style, &[], &saved, &[])?;
            verify_package(&body, order, reset)?;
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
