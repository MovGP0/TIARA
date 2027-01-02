use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture};
use tiara_parts::drawing::Drawing;

// Top views in Kingston Table 8 and ISSI section 2. D4 is populated,
// L4 is absent. The two packages differ in height, not ball coordinates.
const ACTIVE: &[(&str, &str, &str, &str)] = &[
    ("DAT0", "bidirectional", "line", "A3"),
    ("DAT1", "bidirectional", "line", "A4"),
    ("DAT2", "bidirectional", "line", "A5"),
    ("DAT3", "bidirectional", "line", "B2"),
    ("DAT4", "bidirectional", "line", "B3"),
    ("DAT5", "bidirectional", "line", "B4"),
    ("DAT6", "bidirectional", "line", "B5"),
    ("DAT7", "bidirectional", "line", "B6"),
    ("CMD", "bidirectional", "line", "M5"),
    ("CLK", "input", "clock", "M6"),
    ("RST", "input", "inverted", "K5"),
    ("DS", "output", "line", "H5"),
    ("VDDI", "power_out", "line", "C2"),
    ("VCC", "power_in", "line", "E6 F5 J10 K9"),
    ("VCCQ", "power_in", "line", "C6 M4 N4 P3 P5"),
    ("VSS", "power_in", "line", "A6 E7 G5 H10 J5 K8"),
    ("VSSQ", "power_in", "line", "C4 N2 N5 P4 P6"),
];

fn verify_controller(body: &Drawing) -> Result<(), String> {
    assert_eq!(body.pins.len(), 33);
    for &(signal, role, shape, balls) in ACTIVE {
        for pad in balls.split_whitespace() {
            check(body, pad, signal, role)?;
            let terminal = body.terminal(pad).ok_or("lost controller ball")?;
            assert_eq!(terminal.shape, shape, "{pad}");
            assert_eq!(terminal.length_nm, 5_080_000);
            assert!(!terminal.hidden);
        }
    }
    Ok(())
}

fn unused(name: &str, pad: &str) -> (&'static str, &'static str) {
    match pad {
        "A7" | "E5" | "G3" | "K6" | "K7" | "P7" | "P10" if name.starts_with("EMMC") => {
            ("RFU", "no_connect")
        }
        "E8" | "E9" | "E10" | "F10" | "G10" | "K10" if name.starts_with("EMMC") => {
            ("VSF", "no_connect")
        }
        "A7" | "E5" | "G3" | "K6" | "K7" | "P7" | "P10" | "E8" | "E9" | "E10" | "F10" | "G10"
        | "K10"
            if name == "IS21ES08GA-JCLI" =>
        {
            ("RFU", "no_connect")
        }
        _ => ("NC", "free"),
    }
}

fn verify_unused(body: &Drawing, name: &str) -> Result<(), String> {
    assert_eq!(body.pins.len(), 120);
    for row in "ABCDEFGHJKLMNP".chars() {
        for column in 1..=14 {
            let present = match row {
                'D' => column <= 4 || column >= 12,
                'E' | 'K' => column != 4 && column != 11,
                'F' | 'G' | 'H' | 'J' => column <= 3 || column >= 12 || matches!(column, 5 | 10),
                'L' => column <= 3 || column >= 12,
                _ => true,
            };
            let pad = format!("{row}{column}");
            if !present
                || ACTIVE
                    .iter()
                    .any(|entry| entry.3.split_whitespace().any(|p| p == pad))
            {
                continue;
            }
            let (signal, role) = unused(name, &pad);
            check(body, &pad, signal, role)?;
            let pin = body.terminal(&pad).ok_or("lost spare ball")?;
            assert!(!pin.hidden);
            assert_eq!(pin.shape, "line");
            assert_eq!(pin.length_nm, 5_080_000);
        }
    }
    Ok(())
}

#[test]
fn cern_emmc_preserves_153_ball_maps_and_control_functions() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("emmc.tsm");
    for (name, version, storage) in [
        ("EMMC16G-TB29-70H01", "eMMC 5.1", "16 GB NAND"),
        ("EMMC64G-M525-X01U", "eMMC 5.0", "64 GB NAND"),
        ("IS21ES04G-JCLI", "eMMC 5.0", "4 GB NAND"),
        ("IS21ES08G-JCLI", "eMMC 5.0", "8 GB NAND"),
        ("IS21ES08GA-JCLI", "eMMC 5.0", "8 GB NAND"),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("CFA"), "{name}");
        let desc = symbol.field("Description");
        assert!(desc.contains(version) && desc.contains(name));
        assert_eq!(desc.starts_with("Obsolete,"), name == "EMMC64G-M525-X01U");
        for unit in [1, 2] {
            let (wires, standard) = probe_groups(item, unit, 1, &[], &saved, &[])?;
            let (connections, iec) = probe_groups(item, unit, 2, &[], &saved, &[])?;
            assert_eq!(wires, connections, "{name} unit {unit}");
            let marks = labels(&iec);
            if unit == 1 {
                verify_controller(&standard)?;
                verify_controller(&iec)?;
                for mark in [version, storage, "D", "RESET", "STROBE", "CAP ONLY"] {
                    assert!(marks.contains(&mark), "{name} {mark}");
                }
            } else {
                verify_unused(&standard, name)?;
                verify_unused(&iec, name)?;
                assert!(marks.contains(&"BGA153"));
                assert_eq!(
                    marks.contains(&"KEEP OPEN"),
                    unused(name, "E9").1 == "no_connect"
                );
            }
        }
    }
    Ok(())
}
