use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_unit;
use super::{Asset, Fixture, placement};
use tiara_circuit::schematic_document::Point;
use tiara_parts::drawing::Drawing;

// Manufacturer package diagrams, physical pad order. A GPIO shares its
// pad with the other names. Tables 4 and 5 in DS30010074G are different.
const F6527: &str = "RE1 RE0 RG0 RG1 RG2 RG3 RG5 RG4 VSS VDD RF7 RF6 RF5 RF4 RF3 RF2 RF1 RF0 AVDD AVSS RA3 RA2 RA1 RA0 VSS VDD RA5 RA4 RC1 RC0 RC6 RC7 RC2 RC3 RC4 RC5 RB7 VDD RA7 RA6 VSS RB6 RB5 RB4 RB3 RB2 RB1 RB0 RD7 RD6 RD5 RD4 RD3 RD2 RD1 VSS VDD RD0 RE7 RE6 RE5 RE4 RE3 RE2";
const K40: &str = "RE1 RE0 RG0 RG1 RG2 RG3 RG5 RG4 VSS VDD RF7 RF6 RF5 RF4 RF3 RF2 RF1 RF0 RG7 RG6 RA3 RA2 RA1 RA0 RH1 RH0 RA5 RA4 RC1 RC0 RC6 RC7 RC2 RC3 RC4 RC5 RB7 VDD RA7 RA6 VSS RB6 RB5 RB4 RB3 RB2 RB1 RB0 RD7 RD6 RD5 RD4 RD3 RD2 RD1 RH3 RH2 RD0 RE7 RE6 RE5 RE4 RE3 RE2";
const KA101: &str =
    "RA5 RA0 RA1 RB0 RB1 RB2 RA2 RA3 RB4 RA4 RB7 RB8 RB9 RA6 RB12 RB13 RB14 RB15 VSS VDD";
const KA102: &str = "RA5 RA0 RA1 RB0 RB1 RB2 RB3 VSS RA2 RA3 RB4 RA4 VDD RB5 RB6 RB7 RB8 RB9 RA7 RA6 RB10 RB11 RB12 RB13 RB14 RB15 VSS VDD";
const GB610: &str = "RG15 VDD RE5 RE6 RE7 RC1 RC2 RC3 RC4 RG6 RG7 RG8 MCLR RG9 VSS VDD RA0 RE8 RE9 RB5 RB4 RB3 RB2 RB1 RB0 RB6 RB7 RA9 RA10 AVDD AVSS RB8 RB9 RB10 RB11 VSS VDD RA1 RF13 RF12 RB12 RB13 RB14 RB15 VSS VDD RD14 RD15 RF4 RF5 RF3 RF2 RF8 RF7 VUSB3V3 RG3 RG2 RA2 RA3 RA4 RA5 VDD RC12 RC15 VSS RA14 RA15 RD8 RD9 RD10 RD11 RD0 RC13 RC14 VSS RD1 RD2 RD3 RD12 RD13 RD4 RD5 RD6 RD7 VCAP NC RF0 RF1 RG1 RG0 RA6 RA7 RE0 RE1 RG14 RG12 RG13 RE2 RE3 RE4";
const GB110: &str = "RG15 VDD RE5 RE6 RE7 RC1 RC2 RC3 RC4 RG6 RG7 RG8 MCLR RG9 VSS VDD RA0 RE8 RE9 RB5 RB4 RB3 RB2 RB1 RB0 RB6 RB7 RA9 RA10 AVDD AVSS RB8 RB9 RB10 RB11 VSS VDD RA1 RF13 RF12 RB12 RB13 RB14 RB15 VSS VDD RD14 RD15 RF4 RF5 RF3 RF2 RF8 VBUS VUSB RG3 RG2 RA2 RA3 RA4 RA5 VDD RC12 RC15 VSS RA14 RA15 RD8 RD9 RD10 RD11 RD0 RC13 RC14 VSS RD1 RD2 RD3 RD12 RD13 RD4 RD5 RD6 RD7 VCAP/VDDCORE ENVREG RF0 RF1 RG1 RG0 RA6 RA7 RE0 RE1 RG14 RG12 RG13 RE2 RE3 RE4";

fn verify_package(body: &Drawing, order: &str) -> Result<(), String> {
    let mut pins = body.pins.clone();
    assert_eq!(pins.len(), order.split_whitespace().count());
    for (i, key) in order.split_whitespace().enumerate() {
        let pad = (i + 1).to_string();
        let pin = body.terminal(&pad).ok_or("lost pad")?;
        assert!(
            pin.name == key || pin.name.split('/').any(|name| name == key),
            "{pad}: {}",
            pin.name
        );
        let role = match key {
            "VDD" | "VSS" | "AVDD" | "AVSS" | "VUSB" | "VUSB3V3" | "VBUS" => "power_in",
            "NC" => "no_connect",
            "VCAP" | "VCAP/VDDCORE" => "passive",
            "MCLR" | "ENVREG" | "RG5" => "input",
            "RA5" if matches!(order, KA101 | KA102) => "input",
            _ => "bidirectional",
        };
        check(body, &pad, &pin.name, role)?;
        assert_eq!(pin.shape, if key == "MCLR" { "inverted" } else { "line" });
        assert!(!pin.hidden);
        let names: std::collections::BTreeSet<_> = pin.functions.iter().map(|f| &f.name).collect();
        assert_eq!(names.len(), pin.functions.len(), "duplicate on {pad}");
        for (choice, mode) in pin.functions.iter().enumerate() {
            tiara_parts::select_function(
                &mut pins,
                &pad,
                u16::try_from(choice).map_err(|e| e.to_string())?,
            )?;
            let active = pins
                .iter()
                .find(|p| p.number == pad)
                .ok_or("pin disappeared")?;
            assert_eq!(active.position_nm, pin.position_nm);
            assert_eq!(
                (&active.name, &active.electrical, &active.shape),
                (&mode.name, &mode.electrical, &mode.shape)
            );
        }
    }
    Ok(())
}

type Selection = (&'static str, &'static str, &'static str, &'static str);
fn choices(order: &str) -> &'static [Selection] {
    match order {
        F6527 => &[
            ("7", "MCLR", "input", "inverted"),
            ("48", "FLT0", "input", "line"),
            ("30", "T13CKI", "input", "clock"),
        ],
        K40 => &[
            ("7", "RG5", "input", "line"),
            ("39", "CLKIN", "input", "clock"),
            ("40", "CLKOUT", "output", "line"),
            ("42", "ICSPCLK", "input", "clock"),
            ("48", "TX1", "output", "line"),
            ("11", "SS1", "input", "inverted"),
            ("26", "ADCACT", "input", "line"),
            ("34", "SCL1", "bidirectional", "line"),
        ],
        KA101 => &[
            ("5", "U2RX", "input", "line"),
            ("6", "U1RX", "input", "line"),
            ("9", "U2BCLK", "output", "line"),
            ("13", "U1BCLK", "output", "line"),
        ],
        KA102 => &[
            ("5", "U2RX", "input", "line"),
            ("6", "U1RX", "input", "line"),
            ("11", "U2BCLK", "output", "line"),
            ("18", "U1BCLK", "output", "line"),
            ("14", "SDA1", "bidirectional", "line"),
            ("15", "SCL1", "bidirectional", "line"),
        ],
        GB610 => &[
            ("54", "VBUS", "input", "line"),
            ("56", "D-", "bidirectional", "line"),
            ("57", "D+", "bidirectional", "line"),
            ("59", "SDA2", "bidirectional", "line"),
            ("66", "SCL1", "bidirectional", "line"),
            ("67", "SDA1", "bidirectional", "line"),
            ("72", "INT0", "input", "line"),
            ("24", "PGEC1", "input", "clock"),
            ("35", "REFI", "input", "clock"),
            ("82", "PMWR", "bidirectional", "inverted"),
        ],
        _ => &[
            ("24", "PGEC1", "bidirectional", "clock"),
            ("56", "RG3", "input", "line"),
            ("57", "RG2", "input", "line"),
            ("59", "SDA2", "bidirectional", "line"),
            ("85", "VDDCORE", "power_in", "line"),
            ("74", "T1CK", "input", "clock"),
            ("51", "U2BCLK", "output", "line"),
        ],
    }
}

fn routing(body: &Drawing, order: &str) -> Result<(), String> {
    let has = |pad: &str, name: &str| {
        body.terminal(pad)
            .is_some_and(|p| p.functions.iter().any(|f| f.name == name))
    };
    if matches!(order, KA101 | KA102) {
        assert!(body.terminal("1").is_some_and(|p| {
            p.functions
                .iter()
                .any(|f| f.name == "RA5" && f.electrical == "input")
        }));
        for (pad, baud) in [("5", "U2BCLK"), ("6", "U1BCLK")] {
            assert!(!has(pad, baud));
        }
    }
    if order == K40 {
        assert!(!has("7", "TX2") && !has("24", "TX1"));
    }
    if order == GB610 {
        check(body, "55", "VUSB3V3", "power_in")?;
        assert!(!has("55", "RF6") && !has("56", "SDA1") && !has("57", "SCL1"));
    }
    if matches!(order, GB610 | GB110) {
        let mut input_only = 0;
        let mut outputs = 0;
        for p in &body.pins {
            let rpi = p.name.split('/').any(|s| s.starts_with("RPI"));
            let rp = p
                .name
                .split('/')
                .any(|s| s.starts_with("RP") && !s.starts_with("RPI"));
            assert_eq!(has(&p.number, "U1TX"), rp);
            assert_eq!(has(&p.number, "U1RX"), rp || rpi);
            input_only += usize::from(rpi);
            outputs += usize::from(rp);
        }
        assert_eq!((input_only, outputs), (12, 32));
    }
    Ok(())
}

#[test]
fn cern_pic_routing_preserves_package_and_wire_positions() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("pic-routes.tsm");
    for (name, order) in [
        ("PIC18F6527", F6527),
        ("PIC18F67K40", K40),
        ("PIC24F08KA101-I/SO", KA101),
        ("PIC24F16KA102-I/SS", KA102),
        ("PIC24FJ1024GB610-I/PT", GB610),
        ("PIC24FJ256GB110-I/PF", GB110),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("KEB"), "{name}");
        let desc = symbol.field("Description");
        assert_eq!(
            desc.contains("not recommended for new designs"),
            order == GB610
        );
        if order == F6527 {
            assert!(desc.contains("48 KiB flash"));
        }
        let mut original = None;
        for (style, reference) in [(1, "IC1"), (2, "KEB1")] {
            let mut editor = crate::Editor::default();
            let state = editor.place_model(&placement(item, 1, style)?, Point::new(50, 50))?;
            assert_eq!(state.parts[0].label, reference);
            let (wires, body) = probe_unit(item, 1, style, &[], &saved)?;
            verify_package(&body, order)?;
            routing(&body, order)?;
            assert_eq!(
                original.get_or_insert_with(|| wires.clone()),
                &wires,
                "{name}"
            );
            assert_eq!(
                labels(&body).contains(&name.split('-').next().ok_or("part")?),
                style == 2
            );
            let mut modes = Vec::new();
            for &(pad, function, _, _) in choices(order) {
                let pin = body.terminal(pad).ok_or(name)?;
                let index = pin
                    .functions
                    .iter()
                    .position(|f| f.name == function)
                    .ok_or_else(|| format!("{name} pin {pad} lacks {function}"))?;
                modes.push((
                    pad.to_owned(),
                    u16::try_from(index).map_err(|e| e.to_string())?,
                ));
            }
            let (selected, active) = probe_unit(item, 1, style, &modes, &saved)?;
            assert_eq!(wires, selected, "{name}");
            for &(pad, function, role, shape) in choices(order) {
                check(&active, pad, function, role)?;
                assert_eq!(active.terminal(pad).ok_or(name)?.shape, shape);
            }
        }
    }
    Ok(())
}

#[test]
fn cern_pic_k40_embedded_choices_keep_their_own_indices() -> Result<(), String> {
    let items = library("Logic")?;
    let item = find(&items, "PIC18F67K40")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("k40-embedded.tsm");
    let mut previous = item.clone();
    let Asset::Symbol(symbol) = &mut previous.asset else {
        return Err("expected K40 symbol".into());
    };
    // Older drawings stored RH0 as both the default and the first alternate.
    for pin in symbol.pins.iter_mut().filter(|pin| pin.number == "26") {
        assert_eq!(pin.functions[0].name, "RH0");
        assert_eq!(pin.functions[1].name, "ADCACT");
        pin.functions.insert(1, pin.functions[0].clone());
    }
    for style in [1, 2] {
        let (old_wires, legacy) = probe_unit(&previous, 1, style, &[("26".into(), 2)], &saved)?;
        let (new_wires, current) = probe_unit(item, 1, style, &[("26".into(), 1)], &saved)?;
        assert_eq!(old_wires, new_wires);
        for (drawing, choice) in [(&legacy, 2), (&current, 1)] {
            check(drawing, "26", "ADCACT", "input")?;
            assert_eq!(drawing.terminal("26").ok_or("lost RH0")?.function, choice);
        }
    }
    Ok(())
}
