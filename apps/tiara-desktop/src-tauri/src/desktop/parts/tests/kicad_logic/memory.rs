use super::{Drawing, Geometry};

/// Check the placed drawing against the part's own density, including when
/// the library inherits its graphics from a different ordering code.
pub(super) fn check_capacity(body: &Drawing, name: &str, description: &str) {
    let labels: Vec<_> = body
        .artwork
        .graphics
        .iter()
        .filter_map(|graphic| {
            if let Geometry::Text { label } = &graphic.geometry {
                Some(label.value.as_str())
            } else {
                None
            }
        })
        .collect();
    if matches!(name, "DS2401P" | "DS2401Z") {
        // A single fixed registration number has no array of addressable words.
        assert!(labels.contains(&"64 bit"), "{name}");
        return;
    }
    // Generic part families have variable depth. DataFlash reserves extra
    // bytes in each page unless the binary page size has been selected.
    if let Some(expected) = special_organization(name) {
        let actual: Vec<_> = labels.into_iter().filter(|s| s.contains(" × ")).collect();
        assert_eq!(actual, expected, "{name}");
        return;
    }
    let density = description
        .split_once([' ', '-'])
        .and_then(|(count, unit)| {
            let scale = match unit.split_whitespace().next()? {
                "Mbit" => 1 << 20,
                "Gbit" => 1 << 30,
                "Kbit" => 1 << 10,
                "bit" => 1,
                _ => return None,
            };
            count.parse::<u64>().ok()?.checked_mul(scale)
        })
        .unwrap_or_else(|| panic!("{name} missing memory density in {description}"));
    let mut widths = Vec::new();
    for (depth, width) in labels.iter().filter_map(|s| s.split_once(" × ")) {
        let scale = match depth.as_bytes().last() {
            Some(b'M') => 1 << 20,
            Some(b'G') => 1 << 30,
            Some(b'k') => 1 << 10,
            _ => 1,
        };
        let words = depth.trim_end_matches(['k', 'M', 'G']);
        let count = words
            .parse::<u64>()
            .unwrap_or_else(|_| panic!("{name} depth {depth}"));
        let bits = width
            .parse::<u64>()
            .unwrap_or_else(|_| panic!("{name} width {width}"));
        // The two LPDDR4 channels are drawn as separate 16-bit units.
        let channels = if name.starts_with("IS43LQ32256A") {
            2
        } else {
            1
        };
        assert_eq!(
            count * scale * bits * channels,
            density,
            "{name} {depth} × {width}"
        );
        widths.push(bits);
    }
    widths.sort_unstable();
    let expected: &[u64] = match name {
        "XC18V01SO20" | "XCF08P" => &[1, 8],
        "AM29PDL128G" => &[16, 32],
        "AS6C1616" | "IDT7027_TQ100" | "H5AN8G6NAFR-xxC" => &[16],
        "IDT71V65903S" => &[18],
        _ if name.starts_with("IDT720") => &[9],
        _ if name.starts_with("MT48LC64M4") => &[4],
        _ if [
            "AS4C",
            "MT40A512M16",
            "MT41K256M16",
            "MT48LC16M16",
            "IS42S16400J",
            "IS43LQ32256A",
            "W9812G6KH",
        ]
        .iter()
        .any(|prefix| name.starts_with(prefix)) =>
        {
            &[16]
        }
        "MK4116N" | "MK4164N" | "HM50256P" | "TMM41256AP" | "EPC2Lx20" => &[1],
        "uPD41264C" | "TMS4C1050N" => &[4],
        _ if name == "28F400" || name.starts_with("AM29F400") => &[8, 16],
        _ => &[8],
    };
    assert_eq!(widths, expected, "{name}");
}

fn special_organization(name: &str) -> Option<&'static [&'static str]> {
    match name {
        "AT45DB161D-SU" => Some(&["4k × 528 B", "4k × 512 B"]),
        _ if name.starts_with("AT45DB161") => Some(&["4k × 528 B"]),
        _ if name.starts_with("93") && name.ends_with("xxC") => Some(&["2n × 8", "n × 16"]),
        _ if name.starts_with("93") && name.contains("xxB") => Some(&["n × 16"]),
        _ if [
            "93",
            "25LCxxx",
            "AT25xxx",
            "BR25",
            "CAT250xxx",
            "GD25Qxxx",
            "MT25QUxxxxxx",
        ]
        .iter()
        .any(|prefix| name.starts_with(prefix)) =>
        {
            Some(&["n × 8"])
        }
        _ => None,
    }
}

pub(super) fn check(body: &Drawing, lib: &str, name: &str) {
    if !lib.starts_with("Memory_") {
        return;
    }
    let pin = |number: &str| {
        body.terminal(number)
            .unwrap_or_else(|| panic!("{name} pad {number}"))
    };
    let signal = |number, label: &str, role: &str| {
        let p = pin(number);
        assert_eq!(p.name, label, "{name} pad {number}");
        assert_eq!(p.electrical, role, "{name} pad {number}");
    };
    let active_low = |number, label: &str| {
        let p = pin(number);
        assert_eq!(p.name, format!("~{{{label}}}"), "{name} pad {number}");
        assert_eq!(p.shape, "inverted", "{name} pad {number}");
    };
    match lib {
        "Memory_EPROM" => {
            assert_eq!(
                body.pins
                    .iter()
                    .filter(|p| p.electrical == "tri_state")
                    .count(),
                8
            );
            match name {
                "27C512PLCC" => signal("25", "~{OE}/VPP", "input"),
                "27C512" | "27512" => signal("22", "~{OE}/VPP", "input"),
                "27C080" => {
                    signal("1", "A19", "input");
                    signal("24", "~{OE}/VPP", "input");
                }
                _ => signal("1", "VPP", "power_in"),
            }
        }
        "Memory_ROM" => {
            let bga = name == "XCF08P";
            let (clk, ce, oe, ceo) = if bga {
                ("B3", "B4", "A3", "D2")
            } else {
                ("3", "10", "8", "13")
            };
            assert_eq!(pin(clk).shape, "clock");
            active_low(ce, "CE");
            signal(oe, "OE/~{RESET}", "bidirectional");
            active_low(ceo, "CEO");
            if bga {
                active_low("H4", "EN_EXT_SEL");
                signal("C2", "CLKOUT", "tri_state");
                signal("H2", "VCCJ", "power_in");
            } else {
                signal("7", "D4/~{CF}", "tri_state");
                signal("20", "VCCINT/NC", "passive");
            }
        }
        "Memory_NVRAM" if name.starts_with("47") || name.starts_with("FM24") => {
            signal("5", "SDA", "bidirectional");
            signal("6", "SCL", "input");
            if name.starts_with("47") {
                signal("1", "VCAP", "passive");
                signal("7", "HS", "input");
            } else {
                signal("7", "WP", "input");
            }
        }
        "Memory_NVRAM" if name.starts_with("MB") || name.starts_with("MR") => {
            active_low("1", "CS");
            signal("2", "SO", "tri_state");
            active_low("3", "WP");
            active_low("7", "HOLD");
            if name.starts_with("MR") {
                signal("9", "EP", "passive");
            }
        }
        "Memory_NVRAM" => {
            check_data_bus(body, name);
            if name.starts_with("FM") {
                active_low("20", "CE");
                active_low("22", "OE");
                active_low("27", "WE");
            } else {
                let (cap, hsb) = match name {
                    "CY14B256LA-SP" => ("1", "46"),
                    "CY14E256LA-ZS" | "CY14B256LA-ZS" => ("30", "44"),
                    "CY14U256LA-BA" | "CY14V256LA-BA" => ("E3", "G2"),
                    _ => ("1", "31"),
                };
                signal(cap, "VCAP", "passive");
                if cap == "E3" {
                    check_rails(body, name);
                }
                active_low(hsb, "HSB");
                assert_eq!(pin(hsb).electrical, "bidirectional");
            }
        }
        _ => {}
    }
}

fn check_data_bus(body: &Drawing, name: &str) {
    for i in 0..8 {
        let label = format!("DQ{i}");
        assert!(
            body.pins
                .iter()
                .any(|p| p.name == label && p.electrical == "bidirectional"),
            "{name} {label}"
        );
    }
}

fn check_rails(body: &Drawing, name: &str) {
    for rail in ["VCAP", "VCC", "VCCQ", "VSS"] {
        assert_eq!(
            body.artwork
                .graphics
                .iter()
                .filter(|g| matches!(
                    &g.geometry, Geometry::Text { label } if label.value == rail
                ))
                .count(),
            1,
            "{name} {rail}"
        );
    }
}
