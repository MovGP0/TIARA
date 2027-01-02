use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_unit;
use super::{Asset, Fixture, placement};
use tiara_circuit::schematic_document::Point;
use tiara_parts::drawing::Drawing;

const PART: &str = "PIC32CZ8110CA90208";

// DS60001749L table 5-5 in port-bit order. PC16 and PD22 are absent.
fn gpio(body: &Drawing, unit: u16) -> Result<(), String> {
    let ports: &[(&str, &str)] = if unit == 1 {
        &[
            (
                "PA",
                "E4 C2 C1 D2 D1 E2 E1 K1 K2 L1 L2 P1 P2 R1 R2 U1 U2 V3 U3 N4 P4 F1 G4 G1 M1 M2 N1 N2 T1 T2 F2 G2",
            ),
            (
                "PB",
                "M7 N7 R5 U4 U6 V5 V7 V9 U9 U12 V13 V14 R13 U16 V17 U17 U18 N12 V2 U5 V4 V6 V8 U8 U15 V16 R11 V10 U11 U13 U14 V15",
            ),
            (
                "PC",
                "P15 T17 T18 R17 R18 N15 N17 N18 M13 M18 H17 H15 F18 F17 E17 G12 - D17 C18 C17 D14 P17 P18 M15 M17 K17 K18 G15 G18 E18 K15 L18",
            ),
            (
                "PD",
                "A12 A11 B10 A9 A6 B5 A4 F7 A3 B3 A2 B2 B1 B11 A10 D8 A7 B7 B6 A5 B4 D6 - D10 D11 D5 B9 A8 B8 D9",
            ),
        ]
    } else {
        &[
            ("PE", "H1 H2 J1 M4 F4 G6 H4 J2 J4 K4 L4 M6"),
            ("PF", "U7 R8 R9 V11 U10 V12 R10 M11 M12"),
            ("PG", "J18 J15 H18 G17 R14 J17 L15 L12 L17 K12 G13 G11"),
        ]
    };
    let mut count = 0;
    for &(prefix, balls) in ports {
        for (bit, ball) in balls.split_whitespace().enumerate() {
            if ball == "-" {
                continue;
            }
            let name = format!("{prefix}{bit}");
            check(body, ball, &name, "bidirectional")?;
            let gpio = body.terminal(ball).ok_or(ball)?;
            assert_eq!(gpio.shape, "line");
            assert_eq!(gpio.functions.iter().filter(|f| f.name == name).count(), 1);
            let options: std::collections::BTreeSet<_> =
                gpio.functions.iter().map(|f| &f.name).collect();
            assert_eq!(options.len(), gpio.functions.len(), "{ball}");
            count += 1;
        }
    }
    assert_eq!(body.pins.len(), count);
    Ok(())
}

fn dedicated(body: &Drawing) -> Result<(), String> {
    assert_eq!(body.pins.len(), 51);
    // USB0 polarity follows the package map and the device pack.
    for (name, role, balls) in [
        ("RESET", "input", "D18"),
        ("D0-", "bidirectional", "B18"),
        ("D0+", "bidirectional", "B17"),
        ("D1-", "bidirectional", "B14"),
        ("D1+", "bidirectional", "A14"),
        ("VBUS0", "input", "B15"),
        ("VBUS1", "input", "F12"),
        ("USBID0", "input", "A17"),
        ("USBID1", "input", "D12"),
        ("USBRBIAS0", "passive", "A15"),
        ("USBRBIAS1", "passive", "B12"),
        ("VUSB3V3_0", "power_in", "B16"),
        ("VUSB3V3_1", "power_in", "B13"),
        ("AVDD", "power_in", "R7"),
        ("AVSS", "power_in", "R6"),
        ("VDDREG", "power_in", "D7 D13 R12"),
        (
            "VDDIO",
            "power_in",
            "F15 G7 G9 G10 H7 H9 H11 J9 J11 K7 K10 L7 L10 M8 M10",
        ),
        (
            "VSS",
            "power_in",
            "A13 A16 E15 G8 H8 H10 H12 J7 J8 J10 J12 K8 K9 K11 L8 L9 L11 M9",
        ),
    ] {
        for ball in balls.split_whitespace() {
            check(body, ball, name, role)?;
            assert_eq!(
                body.terminal(ball).ok_or(ball)?.shape,
                if name == "RESET" { "inverted" } else { "line" }
            );
        }
    }
    Ok(())
}

fn critical_modes(body: &Drawing, unit: u16) -> Result<(), String> {
    let checks: &[(&str, &str, &str, &str)] = if unit == 1 {
        &[
            ("A3", "EBI_NWAIT", "input", "inverted"),
            ("M15", "EBI_NBS0", "output", "inverted"),
            ("M15", "EBI_A0", "output", "line"),
            ("G12", "SDHC0_SDCD", "input", "inverted"),
            ("G15", "SDHC1_SDWP", "input", "inverted"),
            ("D14", "SWCLK", "input", "clock"),
            ("D14", "TCC9_WO5", "bidirectional", "line"),
            ("C17", "CAN0_RX", "input", "line"),
            ("F1", "CAN5_TX", "output", "line"),
            ("B1", "GMAC_GRXCK", "input", "clock"),
            ("B5", "GMAC_GTXCK", "output", "line"),
            ("V15", "PTCXY18", "bidirectional", "line"),
            ("U16", "TRACE_CLK", "output", "line"),
            ("V9", "SUPC_OUT0", "output", "line"),
            ("R5", "ADC_VREFH", "input", "line"),
            ("U12", "RTC_IN0", "input", "line"),
        ]
    } else {
        &[
            ("R14", "EBI_NWR0", "output", "inverted"),
            ("G17", "SQI1_CS0", "output", "inverted"),
            ("J18", "SERCOM6_PAD2", "bidirectional", "line"),
            ("M6", "EIC_EXTINT11", "input", "line"),
        ]
    };
    for &(ball, name, role, shape) in checks {
        let pin = body.terminal(ball).ok_or(ball)?;
        let f = pin
            .functions
            .iter()
            .find(|f| f.name == name)
            .ok_or_else(|| format!("{ball} lacks {name}"))?;
        assert_eq!(
            (f.electrical.as_str(), f.shape.as_str()),
            (role, shape),
            "{ball} {name}"
        );
    }
    Ok(())
}

#[test]
fn cern_pic32cz_three_units_preserve_every_ball_and_mux_route() -> Result<(), String> {
    let items = library("Logic")?;
    let item = find(&items, PART)?;
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(PART.into());
    };
    assert_eq!(iec_prefix(symbol), Some("KEB"));
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("pic32cz.tsm");
    let mut original = Vec::new();
    for (style, reference) in [(1, "IC1"), (2, "KEB1")] {
        let mut editor = crate::Editor::default();
        let state = editor.place_model(&placement(item, 1, style)?, Point::new(50, 50))?;
        assert_eq!(state.parts[0].label, reference);
        let mut balls = std::collections::BTreeSet::new();
        let mut selections = 0;
        for unit in 1..=3 {
            let (wires, body) = probe_unit(item, unit, style, &[], &saved)?;
            if style == 1 {
                original.push(wires.clone());
            } else {
                assert_eq!(original[usize::from(unit - 1)], wires);
            }
            assert_eq!(labels(&body).contains(&PART), style == 2);
            for pin in &body.pins {
                assert!(!pin.hidden && balls.insert(pin.number.clone()));
            }
            if unit == 3 {
                dedicated(&body)?;
                continue;
            }
            gpio(&body, unit)?;
            critical_modes(&body, unit)?;
            // Visit every route by selecting one function on each ball per pass.
            let passes = body
                .pins
                .iter()
                .map(|p| p.functions.len())
                .max()
                .ok_or("no GPIO")?;
            for i in 0..passes {
                let index = u16::try_from(i).map_err(|e| e.to_string())?;
                let modes: Vec<_> = body
                    .pins
                    .iter()
                    .filter(|p| p.functions.len() > i)
                    .map(|p| (p.number.clone(), index))
                    .collect();
                selections += modes.len();
                let (after, active) = probe_unit(item, unit, style, &modes, &saved)?;
                assert_eq!(after, wires);
                for (ball, _) in modes {
                    let expected = &body.terminal(&ball).ok_or("source")?.functions[i];
                    let pin = active.terminal(&ball).ok_or("lost ball")?;
                    assert_eq!(
                        (&pin.name, &pin.electrical, &pin.shape),
                        (&expected.name, &expected.electrical, &expected.shape)
                    );
                }
            }
        }
        assert_eq!((balls.len(), selections), (208, 699));
    }
    Ok(())
}
