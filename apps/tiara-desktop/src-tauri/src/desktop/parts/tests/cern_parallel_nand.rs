use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture};
use tiara_parts::drawing::Drawing;

const TWO: &str = "MT29F2G08ABAEAH4-IT{colon}E";
const WIDE: &str = "MT29F4G16ABBDAHC{colon}D";
const SINGLE: &str = "MT29F8G08ABBCAH4-IT{colon}C";
const DUAL: &str = "MT29F8G08ADBDAH4-IT{colon}D";
const CYPRESS: &str = "S34ML02G100BHI000";

// Top views, balls down. Micron m69a Fig. 3, m60a Figs. 3–4,
// 8 Gbit Rev L Fig. 3 and SkyHigh 002-00676 Fig. 3.
fn ball(name: &str, pad: &str) -> (&'static str, &'static str, &'static str) {
    let signal = match pad {
        "C3" => "/WP",
        "C4" => "ALE",
        "C6" => "/CE",
        "C7" => "/WE",
        "C8" => "R/~{B}",
        "D4" => "/RE",
        "D5" => "CLE",
        "D3" | "G4" | "H8" | "J6" => "VCC",
        "C5" | "F7" | "K3" | "K8" => "VSS",
        "G5" if matches!(name, WIDE | SINGLE | DUAL) => "LOCK",
        "G3" | "G5" | "G8" if name != CYPRESS => "DNU",
        "H4" => "I/O0",
        "J4" => "I/O1",
        "K4" => "I/O2",
        "K5" => "I/O3",
        "K6" => "I/O4",
        "J7" => "I/O5",
        "K7" => "I/O6",
        "J8" => "I/O7",
        "H3" if name == WIDE => "I/O8",
        "J3" if name == WIDE => "I/O9",
        "H5" if name == WIDE => "I/O10",
        "J5" if name == WIDE => "I/O11",
        "H6" if name == WIDE => "I/O12",
        "G6" if name == WIDE => "I/O13",
        "H7" if name == WIDE => "I/O14",
        "G7" if name == WIDE => "I/O15",
        _ => "NC",
    };
    let role = match signal {
        "VCC" | "VSS" => "power_in",
        "NC" if name != CYPRESS => "free",
        "NC" | "DNU" => "no_connect",
        "R/~{B}" => "open_collector",
        s if s.starts_with("I/O") => "bidirectional",
        _ => "input",
    };
    let style = if signal.starts_with('/') {
        "inverted"
    } else {
        "line"
    };
    (signal.trim_start_matches('/'), role, style)
}

fn verify_package(body: &Drawing, name: &str) -> Result<(), String> {
    assert_eq!(body.pins.len(), 63);
    for row in "ABCDEFGHJKLM".chars() {
        let columns: &[u8] = match row {
            'A' | 'L' | 'M' => &[1, 2, 9, 10],
            'B' => &[1, 9, 10],
            _ => &[3, 4, 5, 6, 7, 8],
        };
        for col in columns {
            let pad = format!("{row}{col}");
            let (signal, role, shape) = ball(name, &pad);
            check(body, &pad, signal, role)?;
            let pin = body.terminal(&pad).ok_or("lost NAND ball")?;
            assert_eq!(pin.shape, shape, "{name} {pad}");
            assert_eq!(pin.length_nm, 7_620_000);
            assert!(!pin.hidden);
        }
    }
    Ok(())
}

#[test]
fn cern_parallel_nand_preserves_ball_maps_and_page_organization() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("parallel-nand.tsm");
    for (name, capacity, page, blocks, voltage) in [
        (TWO, "256M × 8", "2048 + 64 B", "2048 BLK", "3.3 V"),
        (WIDE, "256M × 16", "1024 + 32 words", "4096 BLK", "1.8 V"),
        (SINGLE, "1G × 8", "4096 + 224 B", "4096 BLK", "1.8 V"),
        (DUAL, "1G × 8", "2048 + 64 B", "2 × 4096 BLK", "1.8 V"),
        (CYPRESS, "256M × 8", "2048 + 64 B", "2048 BLK", "3 V"),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("CFA"), "{name}");
        let description = symbol.field("Description");
        assert!(description.contains(&name.replace("{colon}", ":")));
        assert_eq!(description.starts_with("Obsolete,"), name == DUAL);
        assert_eq!(description.starts_with("End of life,"), name == TWO);
        let (wires, standard) = probe_groups(item, 1, 1, &[], &saved, &[])?;
        let (connections, iec) = probe_groups(item, 1, 2, &[], &saved, &[])?;
        assert_eq!(wires, connections, "{name}");
        verify_package(&standard, name)?;
        verify_package(&iec, name)?;
        let marks = labels(&iec);
        for mark in [
            "SLC NAND",
            capacity,
            "A / CMD",
            "I/O0–7",
            "PAGE",
            page,
            blocks,
            "64 PAGES / BLK",
            voltage,
            "EN",
            "WRITE",
            "READ",
            "PROTECT",
        ] {
            assert!(marks.contains(&mark), "{name} {mark}");
        }
        assert_eq!(
            marks.contains(&"POWER-UP"),
            matches!(name, WIDE | SINGLE | DUAL)
        );
        assert_eq!(marks.contains(&"D0–15"), name == WIDE);
    }
    Ok(())
}
