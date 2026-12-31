use super::cern::{check, find, library};
use super::wiring::probe_unit;
use super::{Asset, Fixture};
use tiara_parts::drawing::{Drawing, Geometry};

fn labels(body: &Drawing) -> Vec<&str> {
    body.artwork
        .graphics
        .iter()
        .filter_map(|g| match &g.geometry {
            Geometry::Text { label } => Some(label.value.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn arduino_placement_overlays_label_headers_without_creating_connections() -> Result<(), String> {
    let items = library("PCB Modules")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("placement.tsm");
    for (name, positions, required) in [
        ("NANO", 36, &["ICSP", "USB", "D12/CIPO"][..]),
        (
            "NANO RP2040",
            30,
            &["VUSB/SJ1", "REC/BOOTSEL", "NC", "A6", "A7"],
        ),
        (
            "PRO MINI",
            30,
            &["D0/RXI", "A4/SDA", "A5/SCL", "A6", "A7", "GRN/DTR"],
        ),
        (
            "DUE",
            112,
            &["DAC0", "DAC1", "SCL1/D71", "SDA1/D70", "RESET2"],
        ),
        ("MEGA", 98, &["JP6", "RESET2", "D21/SCL"]),
        ("UNO R3", 44, &["IOH", "IOL", "RESET2", "D13/SCK"]),
        (
            "PORTENTA H7",
            188,
            &[
                "D8/PC3",
                "D13/PA10",
                "J1 PIN TABLE",
                "J2 PIN TABLE",
                "VSYS (RSVD)",
            ],
        ),
        (
            "YUN V2",
            43,
            &["5V_OUT (VIN)", "NC (ATN)", "ICSP (AVR ISP)"],
        ),
    ] {
        let item = find(&items, &format!("PCBM_ARDUINO {name}"))?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.to_owned());
        };
        assert!(
            symbol.pins.is_empty()
                && symbol.exclude_from_sim
                && symbol.on_board
                && symbol.include_in_bom
        );
        assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"]);
        let (_, standard) = probe_unit(item, 1, 1, &[], &saved)?;
        let (_, iec) = probe_unit(item, 1, 2, &[], &saved)?;
        assert!(standard.pins.is_empty() && iec.pins.is_empty());
        let names = labels(&iec);
        assert_eq!(labels(&standard), names, "{name}");
        assert_eq!(
            names.iter().filter(|s| s.parse::<u16>().is_ok()).count(),
            positions,
            "{name}"
        );
        if name == "PORTENTA H7" {
            assert_eq!(names.iter().filter(|&&s| s == "VSYS (RSVD)").count(), 2);
        }
        for value in required {
            assert!(names.contains(value), "{name} missing {value}");
        }
    }
    Ok(())
}

#[test]
fn classic_nano_keeps_both_header_rows_and_no_extra_icsp_terminals() -> Result<(), String> {
    let items = library("PCB Modules")?;
    let item = find(&items, "PCBM_ARDUINO NANO_a")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("nano.tsm");
    let (ends, a) = probe_unit(item, 1, 1, &[], &saved)?;
    let (other, b) = probe_unit(item, 1, 2, &[], &saved)?;
    assert_eq!(ends, other);
    assert_eq!(a.pins, b.pins);
    assert_eq!(b.pins.len(), 30);
    assert_eq!(labels(&a), labels(&b));
    assert!(labels(&b).contains(&"ICSP"));
    for pad in 1..=30 {
        let id = pad.to_string();
        let pin = b.terminal(&id).ok_or("lost Nano terminal")?;
        let left = pad <= 15;
        let row = if left { pad } else { 31 - pad };
        assert_eq!(
            pin.position_nm,
            [
                if left { -5_080_000 } else { 55_880_000 },
                -(8 + row) * 2_540_000
            ]
        );
        assert_eq!(pin.angle, if left { 0 } else { 180 });
        assert_eq!(pin.shape, "line");
        assert_eq!(pin.length_nm, 5_080_000);
        match pad {
            3 | 28 => check(&b, &id, "~{RESET}", "input")?,
            4 | 29 => check(&b, &id, "GND", "power_in")?,
            14 => check(&b, &id, "D11/COPI", "bidirectional")?,
            15 => check(&b, &id, "D12/CIPO", "bidirectional")?,
            17 => check(&b, &id, "+3V3", "power_out")?,
            18 => check(&b, &id, "AREF", "passive")?,
            25 | 26 => check(&b, &id, if pad == 25 { "A6" } else { "A7" }, "input")?,
            27 => check(&b, &id, "+5V", "passive")?,
            30 => check(&b, &id, "VIN", "power_in")?,
            _ => assert_eq!(pin.electrical, "bidirectional"),
        }
    }
    Ok(())
}
