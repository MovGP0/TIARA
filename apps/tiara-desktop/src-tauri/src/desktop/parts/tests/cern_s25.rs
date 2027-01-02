use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture};
use tiara_parts::drawing::Drawing;

// Ascending lead order for the 8- and 16-lead parts. The BGA map is the
// manufacturer's top view with balls down. Only A1 is unpopulated.
const RESET: &str = "/CS IO1 /WP VSS IO0 SCK /RESET VCC";
const HOLD: &str = "/CS IO1 /WP VSS IO0 SCK /HOLD VCC";
const WSON: &str = "/CS IO1 /WP VSS IO0 SCK /RESET VCC EP";
const FIXED: &str = "/HOLD VCC RFU DNU DNU RFU /CS IO1 /WP VSS DNU DNU NC RFU IO0 SCK";
const VARIABLE: &str = "/HOLD VCC /RESET DNU DNU RFU /CS IO1 /WP VSS DNU DNU NC VIO IO0 SCK";
const A0: &str = "NC NC /RESET NC
 DNU SCK VSS VCC NC
 DNU /CS RFU /WP NC
 DNU IO1 IO0 /HOLD NC
 NC NC NC VIO NC";
const C1: &str = "NC NC /RESET NC
 DNU SCK VSS VCC NC
 DNU /CS RFU /WP NC
 DNU IO1 IO0 /HOLD NC
 NC NC NC RFU NC";
const BALLS: &str = "A2 A3 A4 A5 B1 B2 B3 B4 B5 C1 C2 C3 C4 C5 D1 D2 D3 D4 D5 E1 E2 E3 E4 E5";

fn leads(map: &str) -> Vec<String> {
    if matches!(map, A0 | C1) {
        BALLS.split_ascii_whitespace().map(str::to_owned).collect()
    } else {
        (1..=map.split_ascii_whitespace().count())
            .map(|n| n.to_string())
            .collect()
    }
}

fn contacts(body: &Drawing, map: &str, functions: &[(String, u16)]) -> Result<(), String> {
    let pads = leads(map);
    assert_eq!(body.pins.len(), pads.len());
    for (pad, default) in pads.iter().zip(map.split_ascii_whitespace()) {
        let choice = functions
            .iter()
            .find(|(k, _)| k == pad)
            .map_or(0, |(_, n)| *n);
        let entry = match (choice, default) {
            (0, _) => default,
            (1, "IO0") => "SI",
            (1, "IO1") => "SO",
            (1, "/WP") => "IO2",
            (1, "/HOLD" | "/RESET") => "IO3",
            (2, "/HOLD") => "/RESET",
            _ => return Err(format!("unknown function {choice} on {pad}")),
        };
        let sig = entry.trim_start_matches('/');
        let role = match sig {
            "VCC" | "VSS" | "VIO" => "power_in",
            "NC" | "RFU" => "free",
            "EP" | "DNU" => "passive",
            "IO0" | "IO1" | "IO2" | "IO3" => "bidirectional",
            "SO" => "tri_state",
            _ => "input",
        };
        check(body, pad, sig, role)?;
        let pin = body.terminal(pad).ok_or("lost S25 contact")?;
        let shape = if entry.starts_with('/') {
            "inverted"
        } else if sig == "SCK" {
            "clock"
        } else {
            "line"
        };
        assert_eq!(pin.shape, shape, "{sig} {pad}");
        assert!(!pin.hidden);
        assert_eq!(pin.length_nm, 5_080_000);
    }
    Ok(())
}

#[test]
fn cern_s25_checks_package_options_and_selectable_spi_signals() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("s25.tsm");
    for (name, map, size) in [
        ("S25FL064LABMFI01", RESET, "8M×8"),
        ("S25FL064LABMFI01 [alt]", RESET, "8M×8"),
        ("S25FL116K0XMFI010", HOLD, "2M×8"),
        ("S25FL127SABMFV10", HOLD, "16M×8"),
        ("S25FL128LAGNFV01", WSON, "16M×8"),
        ("S25FL128LAGNFV01 [alt]", WSON, "16M×8"),
        ("S25FL128SAGBHIA00", A0, "16M×8"),
        ("S25FL128SAGBHNA00", A0, "16M×8"),
        ("S25FL128SAGMFI001", FIXED, "16M×8"),
        ("S25FL128SAGMFIR01", VARIABLE, "16M×8"),
        ("S25FL256LAGNFV01", WSON, "32M×8"),
        ("S25FL256LAGNFV01 [alt]", WSON, "32M×8"),
        ("S25FL256SAGMFIR01", VARIABLE, "32M×8"),
        ("S25FL512SAGBHIC10", C1, "64M×8"),
        ("S25FL512SAGMFIR1", VARIABLE, "64M×8"),
        ("S25FS512SAGNFI01", WSON, "64M×8"),
        ("S25FS512SAGNFI01 [alt]", WSON, "64M×8"),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("CFA"), "{name}");
        let [si, so, wp, io3] = match map {
            FIXED | VARIABLE => ["15", "8", "9", "1"],
            A0 | C1 => ["D3", "D2", "C4", "D4"],
            _ => ["5", "2", "3", "7"],
        };
        let mut modes = vec![
            vec![],
            vec![(si.to_owned(), 1), (so.to_owned(), 1)],
            vec![(wp.to_owned(), 1), (io3.to_owned(), 1)],
        ];
        if name == "S25FL127SABMFV10" {
            modes.push(vec![("7".to_owned(), 2)]);
        }
        for choices in &modes {
            let (wires, standard) = probe_groups(item, 1, 1, choices, &saved, &[])?;
            let (connections, iec) = probe_groups(item, 1, 2, choices, &saved, &[])?;
            assert_eq!(wires, connections, "{name}");
            for body in [&standard, &iec] {
                contacts(body, map, choices)?;
            }
            let texts = labels(&iec);
            for m in ["NOR FLASH", "SPI ×1/×2/×4", size] {
                assert!(texts.contains(&m), "{name} {m}");
            }
        }
    }
    Ok(())
}
