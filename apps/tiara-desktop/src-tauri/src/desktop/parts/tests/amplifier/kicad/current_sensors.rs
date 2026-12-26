use tiara_parts::Component;

// Each primary conductor terminates in one group of pads at either end.
// The EX package already numbers the overlapping copper as single pads.
pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    let series = name.split_once('x').map_or(name, |(family, _)| family);
    Some(match series {
        "ACS709" | "ACS726" => &[
            &["1", "2", "3", "4", "5", "6"],
            &["7", "8", "9", "10", "11", "12"],
        ],
        "ACS732" | "ACS733" => &[
            &["1", "2", "3", "4"],
            &["5", "6", "7", "8"],
            &["9", "10"],
            &["15", "16"],
        ],
        _ if name.starts_with("MCA1101-") => &[
            &["1", "2", "3", "4"],
            &["5", "6", "7", "8"],
            &["11", "14", "15"],
        ],
        _ if name.starts_with("CQ-3") || name.starts_with("CZ-38") => &[&["1", "8"]],
        _ if name.starts_with("ACS7") && name.contains("xLC") => &[&["1", "2"], &["3", "4"]],
        _ if name.starts_with("ACS7") && (name.contains("xLA") || name.contains("xMA")) => {
            &[&["1", "2", "3", "4"], &["5", "6", "7", "8"]]
        }
        _ => return None,
    })
}

#[test]
fn kicad_current_sensors_keep_primary_windings_and_variant_roles() -> Result<(), String> {
    super::check_libraries([("Sensor_Current", 261)], check)
}

fn check(component: &Component, name: &str, style: u16) {
    let pad = |number: &str| {
        component
            .pins
            .iter()
            .find(|p| p.number == number && p.style == style)
            .unwrap_or_else(|| panic!("{name} pad {number}"))
    };
    let check_pin = |n: &str, label: &str, role: &str| {
        let p = pad(n);
        assert_eq!(p.name, label, "{name} pad {n}");
        assert_eq!(p.electrical, role, "{name} pad {n}");
    };

    let description = component.field("Description");
    match name {
        "ACS711xEXLT-15AB" | "ACS711xEXLT-31AB" => {
            check_pin("2", "IP-", "passive");
            check_pin("4", "~{FAULT}", "open_collector");
            check_pin("10", "VCC", "power_in");
        }
        "ACS709xLFTR-6BB" => {
            check_pin("16", "VZCR", "output");
            check_pin("19", "~{FAULT}", "open_collector");
        }
        "ACS722xMATR-10AB" | "ACS724xMATR-12AB" => {
            for n in ["9", "16"] {
                check_pin(n, "NC", "no_connect");
            }
            check_pin("11", "NC", "passive");
            if name.starts_with("ACS722") {
                check_pin("13", "BW_SEL", "input");
            } else {
                check_pin("13", "FILTER", "passive");
            }
        }
        "ACS770xCB-150B-PSF" | "ACS770xCB-200U-PFF" => {
            assert!(description.contains(if name.contains("150B") {
                "±150 A"
            } else {
                "0 to 200 A"
            }));
            assert!(component.field("Datasheet").contains("770"));
        }
        "ACS781xLRTR-150B" => assert!(description.contains("±100 A continuous")),
        "CKSR_50-NP-SP1" => {
            for n in ["1", "2", "9", "10"] {
                check_pin(n, "NC", "no_connect");
                assert!(pad(n).hidden);
            }
            check_pin("3", "IN1", "passive");
            check_pin("8", "OUT1", "passive");
        }
        "LA25-NP" => {
            check_pin("1", "IN1", "passive");
            check_pin("10", "OUT1", "passive");
            check_pin("13", "M", "output");
        }
        "HO15-NPxSP33" | "HO25-NPxSP33" => {
            assert!(description.contains("3.3 V"));
            check_pin("4", "VREF", "bidirectional");
            check_pin("7", "GND", "passive");
        }
        "HX05-P-SP2" => {
            check_pin("1", "GND", "power_in");
            assert!(description.contains("single +12 to +15 V"));
        }
        "IR2175" => {
            check_pin("2", "PO", "open_collector");
            check_pin("4", "~{OC}", "open_collector");
            check_pin("8", "VIN+", "input");
        }
        _ if name.starts_with("MCA1101-") => check_pin("13", "VREF", "output"),
        _ if name.starts_with("CZ-38") => {
            check_pin("2", "OCD", "tri_state");
            assert!(description.contains("SSOP-10"));
        }
        _ => {}
    }
}
