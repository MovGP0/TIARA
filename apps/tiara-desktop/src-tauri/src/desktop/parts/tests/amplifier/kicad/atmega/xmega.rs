use tiara_parts::Component;

pub(super) fn bonds(part: &str) -> Option<&'static [&'static [&'static str]]> {
    let (device, package) = part.split_once('-')?;
    let family = device.trim_start_matches(|c: char| c.is_ascii_digit());
    // The A, C and D parts share supply locations within each package size.
    let contacts = match family {
        "A1" | "A1U" => 100,
        "A3" | "A3U" | "A3B" | "A3BU" | "C3" | "D3" => 64,
        "A4U" | "C4" | "D4" => 44,
        _ => return None,
    };
    Some(match (contacts, package) {
        (100, "A") => &[
            &["14", "24", "34", "44", "54", "64", "74", "83"],
            &["3", "13", "23", "33", "43", "53", "63", "73", "84", "93"],
            &["4", "94"],
        ],
        (100, "C" | "C7") => &[
            &["A2", "A5", "A9", "C1", "C10", "F10", "K6", "K8"],
            &["A3", "A6", "A8", "D1", "D10", "G1", "G10", "K3", "K7", "K9"],
            &["H1", "K4"],
        ],
        (64, "A") => &[
            &["15", "25", "35", "45", "53"],
            &["14", "24", "34", "44", "52", "60"],
        ],
        (64, "M") => &[
            &["15", "25", "35", "45", "53"],
            &["14", "24", "34", "44", "52", "60", "65"],
        ],
        (44, "A") => &[&["9", "19", "31"], &["8", "18", "30", "38"]],
        (44, "M") => &[&["9", "19", "31"], &["8", "18", "30", "38", "45"]],
        (44, "C") => &[
            &["B7", "F1", "G6"],
            &["A3", "B4", "C5", "C7", "D5", "E1", "E2", "E4", "G5"],
        ],
        _ => return None,
    })
}

pub(super) fn check(component: &Component, name: &str, style: u16) {
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let pin = |number: &str| {
        pins.iter()
            .find(|p| p.number == number)
            .unwrap_or_else(|| panic!("{name} missing pad {number}"))
    };
    let (family, contacts, functions) = if name.contains("C3-") {
        ("C3", 64, 175)
    } else if name.contains("D3-") {
        ("D3", 64, 173)
    } else if name.contains("C4-") {
        ("C4", 44, 138)
    } else {
        assert!(name.contains("D4-"));
        ("D4", 44, 136)
    };
    let usb = family.starts_with('C');
    let exposed = name.ends_with('M');
    let bga = name.ends_with('C');
    for field in ["Description", "ki_keywords"] {
        let value = component.field(field);
        assert!(
            value.contains("PDI") && !value.contains("JTAG"),
            "{name} {field}"
        );
        assert_eq!(value.contains("USB"), usb, "{name} {field}");
    }
    let (data, reset, pr0, pr1, pa6, pe2) = if bga {
        ("A6", "B5", "A5", "A4", "C3", "B6")
    } else if contacts == 64 {
        ("56", "57", "58", "59", "4", "38")
    } else {
        ("34", "35", "36", "37", "2", "32")
    };
    assert_eq!(
        pins.len(),
        if bga {
            49
        } else {
            contacts + usize::from(exposed)
        },
        "{name}"
    );
    if exposed {
        assert_eq!(pin(if contacts == 64 { "65" } else { "45" }).name, "GND");
    }
    assert_eq!(pin(data).name, "PDI_DATA");
    assert_eq!(pin(data).electrical, "bidirectional");
    assert_eq!(pin(reset).name, "~{RESET}/PDI_CLK");
    assert_eq!(pin(reset).electrical, "input");
    assert_eq!(pin(pr0).name, "PR0/XTAL2");
    assert_eq!(pin(pr1).name, "PR1/XTAL1");
    let has = |pad: &str, signal: &str| pin(pad).functions.iter().any(|f| f.name == signal);
    assert_eq!(has(pa6, "ACA_AC1OUT"), family != "D4");
    assert_eq!(has(pe2, "TCE2_LCCC"), family != "C4");
    // The 64-pin devices route TOSC2 to PE6, despite some device files listing PE2.
    assert_eq!(has(pe2, "TOSC2"), contacts == 44);
    assert_eq!(has(pr0, "TOSC2"), contacts == 44);
    if contacts == 64 {
        assert!(has("42", "TOSC2") && has("43", "TOSC1"));
    }
    assert!(pins.iter().all(|p| p.shape == "line"));
    assert_eq!(
        pins.iter()
            .flat_map(|p| &p.functions)
            .filter(|f| f.name.starts_with("USB_") && f.electrical == "bidirectional")
            .count(),
        if usb { 2 } else { 0 }
    );
    assert_eq!(
        pins.iter()
            .map(|p| p.functions.len().saturating_sub(1))
            .sum::<usize>(),
        functions,
        "{name}"
    );
}

#[test]
fn xmega_oscillator_and_remapped_peripherals_survive_reload() -> Result<(), String> {
    super::super::check_functions(
        super::LIB,
        &[
            (
                "ATxmega192C3-M",
                &[
                    ("32", "USB_D-", "bidirectional"),
                    ("33", "USB_D+", "bidirectional"),
                    ("42", "TOSC2", "output"),
                    ("57", "PDI_CLK", "input"),
                ],
            ),
            (
                "ATxmega384C3-A",
                &[
                    ("16", "AWEXC_OC0ALS", "output"),
                    ("17", "TWIC_SCL_IN", "input"),
                    ("20", "SPIC_~{SS}", "input"),
                    ("22", "RTCOUT", "output"),
                ],
            ),
            (
                "ATxmega16C4-C",
                &[
                    ("A4", "XTAL1", "input"),
                    ("A5", "XTAL2", "output"),
                    ("B6", "TWIE_SDA_OUT", "output"),
                    ("E7", "USB_D-", "bidirectional"),
                ],
            ),
            (
                "ATxmega32C4-M",
                &[
                    ("16", "USARTC1_RXD", "input"),
                    ("27", "SPID_MOSI", "bidirectional"),
                    ("36", "TOSC2", "output"),
                ],
            ),
            (
                "ATxmega128D3-M",
                &[
                    ("6", "ADCA_CH8", "input"),
                    ("33", "USARTD0_TXD", "output"),
                    ("38", "TCE2_LCCC", "output"),
                    ("62", "ACA_AC0CURR", "output"),
                ],
            ),
            (
                "ATxmega128D4-C",
                &[
                    ("B5", "~{RESET}", "input"),
                    ("D4", "AREFB", "input"),
                    ("B6", "TOSC2", "output"),
                    ("F3", "TCC0_CCA", "output"),
                ],
            ),
        ],
    )
}
