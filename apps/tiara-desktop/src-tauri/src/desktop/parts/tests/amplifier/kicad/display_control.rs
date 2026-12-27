use super::{Asset, Path, files};

pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    match name {
        "ADS7843E" | "ADS7843E-2K5" | "ADS7843EG4" | "ADS7843IDBQRQ1" => Some(&[&["1", "10"]]),
        _ => None,
    }
}

const LIBRARY: &str = "Driver_Display";
const YZG: &str = "Texas_YZG-12_2.11x1.61mm_P0.5mm";

#[test]
fn kicad_display_bus_and_touch_inputs() -> Result<(), String> {
    super::check_libraries([(LIBRARY, 13)], |part, name, style| {
        let pins: Vec<_> = part.pins.iter().filter(|p| p.style == style).collect();
        let pad = |number: &str, label: &str, role: &str| {
            assert!(
                pins.iter().any(|p| p.number == number
                    && p.name == label
                    && p.electrical == role
                    && !p.hidden),
                "{name} {number} {label}"
            );
        };
        match name {
            "82720" => {
                assert_eq!(pins.len(), 40);
                for i in 0..16 {
                    pad(&(22 + i).to_string(), &format!("AD{i}"), "bidirectional");
                }
                pad("2", "~{DBIN}", "output");
                pad("7", "DRQ", "output");
            }
            "XPT2046QF" | "XPT2046TS" => {
                let q = name.ends_with("QF");
                pad(if q { "11" } else { "7" }, "VBAT", "input");
                pad(if q { "12" } else { "8" }, "AUX", "input");
                pad(if q { "1" } else { "13" }, "BUSY", "tri_state");
                pad(if q { "16" } else { "12" }, "DOUT", "tri_state");
                if q {
                    assert!(
                        pins.iter()
                            .any(|p| p.hidden && p.number == "17" && p.electrical == "no_connect")
                    );
                }
            }
            "TSC2007xPW" => {
                pad("12", "SCL", "bidirectional");
                for n in ["7", "8", "9", "15"] {
                    assert!(
                        pins.iter()
                            .any(|p| p.number == n && p.hidden && p.electrical == "no_connect")
                    );
                }
            }
            "TSC2007xYZG" => {
                assert_eq!(part.field("Footprint"), format!("TIARA:{YZG}"));
                assert_eq!(pins.len(), 12);
                for (n, label) in [
                    ("A3", "X+"),
                    ("B3", "Y+"),
                    ("C3", "X-"),
                    ("D3", "Y-"),
                    ("A2", "VDD/REF"),
                    ("B2", "A0"),
                    ("C2", "A1"),
                    ("D2", "GND"),
                    ("A1", "AUX"),
                    ("B1", "~{PENIRQ}"),
                    ("C1", "SDA"),
                    ("D1", "SCL"),
                ] {
                    assert!(pins.iter().any(|p| p.number == n && p.name == label));
                }
                pad("D1", "SCL", "bidirectional");
            }
            _ if name.starts_with("ADS7843") => {
                pad("10", "+VCC", "power_in");
                pad("12", "DOUT", "tri_state");
                pad("13", "BUSY", "tri_state");
                assert!(part.field("Description").contains("2.7 to 5.25 V"));
            }
            "AY0438X-L" | "AY0438X-P" | "HV5622PG" | "HD44780UxxxFS" => {
                check_lcd_driver(part, style);
            }
            _ => {}
        }
    })
}

fn check_lcd_driver(part: &tiara_parts::Component, style: u16) {
    use tiara_parts::drawing::Geometry;
    let pins: Vec<_> = part.pins.iter().filter(|pin| pin.style == style).collect();
    let pin = |n: u16| {
        pins.iter()
            .find(|p| p.number == n.to_string())
            .copied()
            .unwrap_or_else(|| panic!("missing pad {n}"))
    };
    let clock = |n| {
        assert_eq!(pin(n).shape, "inverted_clock");
        assert_eq!(pin(n).electrical, "input");
    };
    let nc = |pads: &[u16]| {
        assert_eq!(pins.iter().filter(|p| p.hidden).count(), pads.len());
        for &n in pads {
            assert!(pin(n).hidden && pin(n).electrical == "no_connect");
        }
    };
    match part.name.as_str() {
        "AY0438X-L" | "AY0438X-P" => {
            let plcc = part.name.ends_with("-L");
            assert_eq!(pins.len(), if plcc { 44 } else { 40 });
            clock(if plcc { 44 } else { 40 });
            nc(if plcc { &[6, 28, 29, 39] } else { &[] });
            assert_eq!(pin(if plcc { 34 } else { 31 }).name, "LCDΦ");
            for i in 1..=32 {
                let pdip = match i {
                    1..=3 => 40 - i,
                    4..=5 => 37 - i,
                    _ => 35 - i,
                };
                let n = if plcc {
                    match pdip {
                        3..=5 => pdip,
                        6..=26 => pdip + 1,
                        27..=35 => pdip + 3,
                        _ => pdip + 4,
                    }
                } else {
                    pdip
                };
                assert_eq!(pin(n).name, format!("SEG_{i}"));
                assert_eq!(pin(n).electrical, "output");
            }
        }
        "HV5622PG" => {
            assert_eq!(pins.len(), 44);
            clock(28);
            nc(&[24, 25, 26, 34]);
            assert_eq!(pin(31).name, "LE");
            assert_eq!(
                part.field("Footprint"),
                "Package_QFP:Microchip_PQFP-44_10x10mm_P0.8mm"
            );
            for i in 1..=32 {
                let p = pin(if i <= 22 { 23 - i } else { 67 - i });
                assert_eq!(p.name, format!("HVOUT{i}"));
                assert_eq!(p.electrical, "open_collector");
                assert_eq!(p.unit, (i - 1) / 8 + 1);
            }
            let diamonds=part.artwork.graphics.iter().filter(|g|g.style==style && matches!(&g.geometry,Geometry::Polyline{points}if points.len()==5 && points.first()==points.last())).count();
            assert_eq!(diamonds, if style == 2 { 32 } else { 0 });
        }
        "HD44780UxxxFS" => {
            assert_eq!(pins.len(), 80);
            for i in 1..=5 {
                assert_eq!(pin(25 + i).name, format!("V{i}"));
                assert_eq!(pin(25 + i).electrical, "power_in");
            }
            for i in 1..=16 {
                assert_eq!(pin(46 + i).name, format!("COM{i}"));
                assert_eq!(pin(46 + i).unit, 2 + (i - 1) / 8);
            }
            for i in 1..=40 {
                let p = pin(if i <= 22 { 23 - i } else { 103 - i });
                assert_eq!(p.name, format!("SEG{i}"));
                assert_eq!(p.unit, 4 + (i - 1) / 5);
            }
            for n in [31, 32, 34, 35] {
                assert_eq!(pin(n).unit, 12);
            }
            assert_eq!(pin(46).electrical, "bidirectional");
        }
        _ => unreachable!("unexpected LCD driver"),
    }
}

#[test]
fn kicad_display_selects_sync_and_memory_modes() -> Result<(), String> {
    super::check_functions(
        LIBRARY,
        &[
            (
                "HD44780UxxxFS",
                &[("46", "BF", "tri_state"), ("24", "EXT_CLK", "input")],
            ),
            (
                "82720",
                &[("4", "EXT_SYNC", "input"), ("6", "ALE", "output")],
            ),
        ],
    )
}

#[test]
fn kicad_yzg_top_view_follows_ti_sbas405a_page_5() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/TIARA.pretty")
        .join(format!("{YZG}.kicad_mod"));
    let items = files::load(&path, None)?;
    let Asset::Footprint(model) = &items.first().ok_or("missing YZG")?.asset else {
        return Err("expected YZG footprint".into());
    };
    assert_eq!(model.pads.len(), 12);
    // KiCad board coordinates increase downwards. TI puts A1 at bottom left.
    for (row, y) in [(3, -0.5), (2, 0.0), (1, 0.5)] {
        for (col, x) in [('A', -0.75), ('B', -0.25), ('C', 0.25), ('D', 0.75)] {
            let n = format!("{col}{row}");
            let p = model
                .pads
                .iter()
                .find(|p| p.number == n)
                .ok_or("missing YZG ball")?;
            assert!(
                (p.position_mm[0] - x).abs() < 1e-6 && (p.position_mm[1] - y).abs() < 1e-6,
                "{n}"
            );
        }
    }
    Ok(())
}
