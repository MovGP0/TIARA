use tiara_parts::Component;

const LIB: &str = "MCU_Microchip_SAML";

pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    match name.get(..9)? {
        "ATSAML21E" if name.ends_with("-MUT") => Some(&[&["10", "28", "33"]]),
        "ATSAML21E" => Some(&[&["10", "28"]]),
        "ATSAML21G" => Some(&[&["17", "36"], &["18", "35", "42"]]),
        "ATSAML21J" => Some(&[&["21", "34", "48"], &["22", "33", "47", "54"]]),
        _ => None,
    }
}

#[test]
fn kicad_saml_distinguishes_ground_bonds_from_isolated_pads() -> Result<(), String> {
    super::check_libraries([(LIB, 20)], check)
}

#[test]
fn kicad_saml_selects_references_debug_and_battery_pins() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "ATSAML21E15B-AUT",
                &[
                    ("3", "OANEG0", "input"),
                    ("4", "VREFA", "input"),
                    ("5", "VREFB", "input"),
                    ("8", "RSTC_EXTWAKE7", "input"),
                ],
            ),
            (
                "ATSAML21E18B-MUT",
                &[
                    ("15", "XIN", "input"),
                    ("16", "XOUT", "output"),
                    ("31", "SWCLK", "input"),
                    ("32", "SWDIO", "bidirectional"),
                ],
            ),
            (
                "ATSAML21G17B-AUT",
                &[
                    ("1", "XIN32", "input"),
                    ("3", "DAC_VOUT0", "output"),
                    ("9", "OAOUT2", "output"),
                    ("16", "ADC_AIN19", "input"),
                ],
            ),
            (
                "ATSAML21G16B-MUT",
                &[
                    ("33", "USB_DM", "bidirectional"),
                    ("34", "USB_DP", "bidirectional"),
                    ("48", "VBAT", "power_in"),
                ],
            ),
            (
                "ATSAML21J16B-AUT",
                &[
                    ("13", "VREFB", "input"),
                    ("57", "SWCLK", "input"),
                    ("58", "SWDIO", "bidirectional"),
                ],
            ),
            (
                "ATSAML21J18B-MUT",
                &[
                    ("59", "SERCOM5_PAD0", "bidirectional"),
                    ("61", "PSOK", "input"),
                    ("64", "VBAT", "power_in"),
                ],
            ),
        ],
    )
}

fn check(component: &Component, name: &str, style: u16) {
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let pin = |n: &str| {
        pins.iter()
            .find(|p| p.number == n)
            .unwrap_or_else(|| panic!("{name} pad {n}"))
    };
    let verify = |n: &str, label: &str, role: &str| {
        let p = pin(n);
        assert_eq!(p.name, label, "{name} pad {n}");
        assert_eq!(p.electrical, role, "{name} pad {n}");
        assert!(!p.hidden, "{name} pad {n}");
    };
    let qfn = name.ends_with("-MUT");
    let (leads, reset, core, sw, input) = match name.get(..9) {
        Some("ATSAML21E") => (32, "26", "27", "29", "30"),
        Some("ATSAML21G") => (48, "40", "41", "43", "44"),
        Some("ATSAML21J") => (64, "52", "53", "55", "56"),
        _ => panic!("unchecked package {name}"),
    };
    assert_eq!(pins.len(), leads + usize::from(qfn));
    verify(reset, "~{RESET}", "input");
    verify(core, "VDDCORE", "power_out");
    verify(sw, "VSW", "power_out");
    verify(input, "VDDIN", "power_in");
    // Microchip DS60001477E sections 50.2.3, 50.2.5 and 50.2.7.
    if qfn {
        if leads == 32 {
            assert_eq!(pin("33").name, "GND");
            assert!(pin("33").hidden);
        } else {
            verify(if leads == 48 { "49" } else { "65" }, "EP", "passive");
        }
    }
}
