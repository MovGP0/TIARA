use tiara_parts::Component;

fn check_metadata(component: &Component, name: &str, family: &str, package: &str) {
    let desc = component.field("Description");
    let usb = family.ends_with('U');
    let nrnd = matches!(family, "A1" | "A3" | "A3B");
    for key in ["Description", "ki_keywords"] {
        let value = component.field(key);
        assert!(value.contains("PDI"), "{name}");
        assert_eq!(value.contains("USB"), usb, "{name}");
        assert_eq!(value.contains("JTAG"), family != "A4U", "{name}");
        assert_eq!(value.contains("NRND"), nrnd, "{name}");
        assert!(!value.to_ascii_lowercase().contains("obsolete"));
    }
    if nrnd {
        assert!(desc.contains("Atmel datasheet recommends"));
    }
    if family.starts_with("A1") {
        if package == "C" {
            assert!(desc.contains("CBGA-100"));
            assert!(component.field("Footprint").contains("P0.8mm"));
        }
        if package == "C7" {
            assert!(desc.contains("VFBGA-100"));
            assert!(component.field("Footprint").contains("P0.65mm"));
        }
    }
}

pub(super) fn check(component: &Component, name: &str, style: u16) {
    let (device, package) = name
        .split_once('-')
        .unwrap_or_else(|| panic!("{name} has no package"));
    let family = device
        .strip_prefix("ATxmega")
        .unwrap_or_default()
        .trim_start_matches(|c: char| c.is_ascii_digit());
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let pin = |pad: &str| {
        pins.iter()
            .find(|p| p.number == pad)
            .unwrap_or_else(|| panic!("{name} missing pad {pad}"))
    };
    let has = |pad: &str, signal: &str| pin(pad).functions.iter().any(|f| f.name == signal);
    let usb = family.ends_with('U');
    check_metadata(component, name, family, package);
    let (pads, alternates, reset, data) =
        match family {
            "A1" | "A1U" => {
                let bga = package != "A";
                let (ph0, ph2, pe4, pa2, pc7) = if bga {
                    ("B8", "B7", "E9", "H2", "J8")
                } else {
                    ("55", "57", "39", "97", "22")
                };
                assert!(has(ph0, "EBI_~{WE}"));
                assert_eq!(has(ph2, "EBI_A16"), usb);
                assert_eq!(has(pe4, "EBI_~{CS0}"), usb);
                assert!(has(pa2, "DACA_CH0"));
                assert_eq!(has(pc7, "SPIC_MOSI"), usb);
                (
                    100,
                    if usb { 409 } else { 232 },
                    if bga { "F3" } else { "90" },
                    if bga { "F4" } else { "89" },
                )
            }
            "A3" | "A3U" | "A3B" | "A3BU" => {
                let battery = family.starts_with("A3B");
                if battery {
                    assert_eq!(pin("51").name, "VBAT");
                    assert_eq!(pin("51").electrical, "power_in");
                    assert_eq!(pin("42").name, "TOSC2");
                    assert_eq!(pin("42").electrical, "output");
                    assert_eq!(pin("43").name, "TOSC1");
                    assert_eq!(pin("43").electrical, "input");
                } else {
                    assert!(has("42", "TOSC2") && has("43", "TOSC1"));
                }
                assert_eq!(has("50", "TCF0_CCA"), usb);
                assert_eq!(has("62", "ADCB_CH8"), family == "A3BU");
                assert_eq!(has("6", "ADCA_CH8"), usb);
                let count = match (battery, usb) {
                    (false, false) => 130,
                    (true, false) => 119,
                    (false, true) => 235,
                    (true, true) => 221,
                };
                (64 + usize::from(package == "M"), count, "57", "56")
            }
            "A4U" => {
                let bga = package == "C";
                assert!(has(if bga { "D2" } else { "6" }, "DACB_CH0"));
                assert!(!pins.iter().flat_map(|p| &p.functions).any(
                    |f| f.name.starts_with("ADCB_")
                        || f.name.starts_with("TCE2_")
                        || f.name == "TCK"
                ));
                if bga {
                    (49, 149, "B5", "A6")
                } else {
                    assert!(has("32", "TOSC2") && has("33", "TOSC1"));
                    (44 + usize::from(package == "M"), 149, "35", "34")
                }
            }
            _ => panic!("Unexpected XMEGA family {family}"),
        };
    assert_eq!(pins.len(), pads, "{name}");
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
fn xmega_external_bus_and_battery_variants_retain_selected_functions() -> Result<(), String> {
    super::super::check_functions(
        super::LIB,
        &[
            (
                "ATxmega64A1-A",
                &[
                    ("55", "EBI_~{WE}", "output"),
                    ("65", "EBI_D0", "bidirectional"),
                    ("82", "EBI_A23", "output"),
                    ("85", "TOSC1", "input"),
                ],
            ),
            (
                "ATxmega128A1U-C7",
                &[
                    ("E9", "EBI_~{CS0}", "output"),
                    ("B4", "EBI_A8", "output"),
                    ("G9", "USB_D-", "bidirectional"),
                    ("K1", "ACA_AC1OUT", "output"),
                ],
            ),
            (
                "ATxmega192A3-M",
                &[
                    ("21", "SPIC_MOSI", "bidirectional"),
                    ("22", "SPIC_MISO", "bidirectional"),
                    ("42", "TOSC2", "output"),
                    ("48", "USARTF0_RXD", "input"),
                ],
            ),
            (
                "ATxmega256A3B-A",
                &[
                    ("57", "PDI_CLK", "input"),
                    ("8", "DACB_CH0", "output"),
                    ("38", "TWIE_SDA_OUT", "output"),
                ],
            ),
            (
                "ATxmega256A3BU-M",
                &[
                    ("62", "ADCB_CH8", "input"),
                    ("32", "USB_D-", "bidirectional"),
                    ("33", "USB_D+", "bidirectional"),
                    ("50", "TCF0_CCA", "output"),
                ],
            ),
            (
                "ATxmega16A4U-C",
                &[
                    ("A4", "EXTCLK", "input"),
                    ("D2", "DACB_CH0", "output"),
                    ("F4", "RTCOUT", "output"),
                    ("E7", "USB_D-", "bidirectional"),
                ],
            ),
        ],
    )
}
