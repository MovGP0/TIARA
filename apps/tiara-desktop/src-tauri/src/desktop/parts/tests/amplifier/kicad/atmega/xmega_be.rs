use tiara_parts::Component;

pub(super) fn supports(name: &str) -> bool {
    ["B1-", "B3-", "E5-"]
        .iter()
        .any(|suffix| name.contains(suffix))
}

pub(super) fn bonds(part: &str) -> Option<&'static [&'static [&'static str]]> {
    let (device, package) = part.split_once('-')?;
    let family = device.trim_start_matches(|c: char| c.is_ascii_digit());
    Some(match (family, package) {
        ("B1", "A") => &[
            &["1", "11", "18", "28", "70"],
            &["10", "17", "27", "69", "100"],
        ],
        ("B1", "C") => &[
            &["A2", "D1", "D10", "F1", "K2"],
            &["B2", "D2", "D9", "F2", "K1"],
        ],
        ("B3", "A") => &[&["10", "16", "43"], &["9", "15", "42"]],
        ("B3", "M") => &[&["10", "16", "43"], &["9", "15", "42", "65"]],
        ("B3", "MC") => &[&["A6", "A23", "B8"], &["A8", "B4", "B20", "EP"]],
        ("E5", "A") => &[&["1", "18"]],
        ("E5", "M" | "M4") => &[&["1", "18", "33"]],
        _ => return None,
    })
}

pub(super) fn check(component: &Component, name: &str, style: u16) {
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let pin = |pad: &str| {
        pins.iter()
            .find(|p| p.number == pad)
            .unwrap_or_else(|| panic!("{name} missing pad {pad}"))
    };
    let e5 = name.contains("E5-");
    for key in ["Description", "ki_keywords"] {
        let value = component.field(key);
        assert!(value.contains("PDI"), "{name}");
        for feature in ["USB", "LCD", "JTAG"] {
            assert_eq!(value.contains(feature), !e5, "{name} {key} {feature}");
        }
    }
    let (pads, alternates, reset, data) = if e5 {
        let pkg = if name.ends_with("M4") {
            "UQFN-32"
        } else if name.ends_with('M') {
            "VQFN-32"
        } else {
            "TQFP-32"
        };
        assert!(component.field("Description").ends_with(pkg));
        assert_eq!(pin("6").name, "AREFA/PA0");
        assert_eq!(pin("28").name, "PD0/AREFD");
        assert!(!pin("11").functions.iter().any(|f| f.name == "SPIC_MOSI"));
        (32, 137, "8", "7")
    } else if name.contains("B1-") {
        if name.ends_with('C') {
            assert_eq!(pin("D5").name, "PB0/AREFB");
            (100, 271, "E2", "F3")
        } else {
            // The B1 pack calls pad 1 GND. Table 32-3 and the pinout show VCC.
            assert_eq!(pin("1").name, "VCC");
            (100, 271, "15", "16")
        }
    } else {
        assert!(name.contains("B3-"));
        assert!(
            !pins
                .iter()
                .flat_map(|p| &p.functions)
                .any(|f| f.name.starts_with("ADCA_"))
        );
        let (tck, tdo, reset, data) = if name.ends_with("MC") {
            assert_eq!(pin("EP").name, "GND");
            ("A34", "B30", "B6", "B7")
        } else {
            // Table 32-1 repeats pad 64. Use the actual PB6/PB7 package diagram.
            ("63", "64", "13", "14")
        };
        assert_eq!(pin(tck).name, "PB6");
        assert_eq!(pin(tdo).name, "PB7");
        (64, 181, reset, data)
    };
    assert_eq!(
        pins.len(),
        pads + usize::from(name.contains("-M")),
        "{name}"
    );
    assert_eq!(pin(reset).name, "~{RESET}/PDI_CLK");
    assert_eq!(pin(data).name, "PDI_DATA");
    assert!(pins.iter().all(|p| p.shape == "line"));
    assert_eq!(
        pins.iter()
            .map(|p| p.functions.len().saturating_sub(1))
            .sum::<usize>(),
        alternates,
        "{name}"
    );
}

#[test]
fn xmega_lcd_mirror_bias_and_e5_bridge_routes_survive_reload() -> Result<(), String> {
    super::super::check_functions(
        super::LIB,
        &[
            (
                "ATxmega128B1-C",
                &[
                    ("B7", "ADCB_CH8", "input"),
                    ("D5", "ADCA_CH8", "input"),
                    ("D3", "USB_D-", "bidirectional"),
                    ("J1", "TOSC1", "input"),
                    ("D7", "PG0", "bidirectional"),
                ],
            ),
            (
                "ATxmega64B1-A",
                &[
                    ("29", "SEG0", "output"),
                    ("68", "SEG39", "output"),
                    ("76", "COM3", "output"),
                    ("73", "VLCD_EXT", "power_in"),
                    ("25", "TOSC2", "output"),
                ],
            ),
            (
                "ATxmega64B3-M",
                &[
                    ("57", "ADCB_CH0", "input"),
                    ("63", "TCK", "input"),
                    ("64", "TDO", "output"),
                    ("17", "SEG0_BLINK", "output"),
                    ("41", "PG0", "bidirectional"),
                ],
            ),
            (
                "ATxmega128B3-MC",
                &[
                    ("A34", "TCK", "input"),
                    ("B6", "PDI_CLK", "input"),
                    ("B21", "BIAS1_EXT", "power_in"),
                    ("A7", "USB_D+", "bidirectional"),
                    ("A9", "SEG0", "output"),
                ],
            ),
            (
                "ATxmega8E5-M4",
                &[
                    ("28", "TWIC_BRIDGE_SDA_IN", "input"),
                    ("25", "TWIC_BRIDGE_SCL_OUT", "output"),
                    ("9", "SPIC_MOSI", "bidirectional"),
                    ("11", "SPIC_SCK", "bidirectional"),
                    ("20", "RTCOUT", "output"),
                ],
            ),
            (
                "ATxmega32E5-A",
                &[
                    ("3", "DACA_CH1", "output"),
                    ("16", "XCL_OUT0", "output"),
                    ("26", "XCL_OC0", "output"),
                    ("10", "RTCOUT", "output"),
                    ("21", "ADCA_CH15", "input"),
                ],
            ),
        ],
    )
}
