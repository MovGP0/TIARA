use tiara_parts::Component;

pub(super) fn supports(model: &str) -> bool {
    matches!(model, "8U2" | "16U2" | "32U2" | "16U4" | "32U4")
}

pub(super) fn bonds(model: &str, package: &str) -> Option<&'static [&'static [&'static str]]> {
    Some(match (model.ends_with("U4"), package) {
        (false, "M") => &[&["3", "33"]],
        (true, "A") => &[&["14", "34"], &["15", "23", "35", "43"], &["24", "44"]],
        (true, "M") => &[
            &["14", "34"],
            &["15", "23", "35", "43", "45"],
            &["24", "44"],
        ],
        _ => return None,
    })
}

pub(super) fn check(component: &Component, name: &str, model: &str, style: u16) {
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let pin = |number: &str| {
        pins.iter()
            .find(|p| p.number == number)
            .unwrap_or_else(|| panic!("{name} missing pad {number}"))
    };
    let u4 = model.ends_with("U4");
    let (contacts, positive, negative, usb_ground, usb_supply, capacitor) = if u4 {
        assert_eq!(pin("7").name, "VBUS");
        assert_eq!(pin("7").electrical, "input");
        (44, "4", "3", "5", "2", "6")
    } else {
        assert_eq!(pin("24").name, "PC1/~{RESET}");
        (32, "29", "30", "28", "31", "27")
    };
    let exposed = name.ends_with('M');
    assert_eq!(pins.len(), contacts + usize::from(exposed), "{name}");
    if exposed {
        assert_eq!(pin(if u4 { "45" } else { "33" }).name, "GND");
    }
    for (number, role, kind) in [
        (positive, "D+", "bidirectional"),
        (negative, "D-", "bidirectional"),
        (usb_ground, "UGND", "power_in"),
        (usb_supply, "UVCC", "power_in"),
        (capacitor, "UCAP", "passive"),
    ] {
        let p = pin(number);
        assert_eq!(p.name, role, "{name} {number}");
        assert_eq!(p.electrical, kind, "{name} {number}");
        assert!(!p.hidden);
    }
    let desc = component.field("Description");
    assert!(desc.contains("USB 2.0"));
    assert_eq!(desc.contains("JTAG"), u4);
    assert_eq!(desc.contains("internal RC default"), name.contains("RC-"));
    assert!(pins.iter().all(|p| p.shape == "line"));
    assert_eq!(
        pins.iter()
            .map(|p| p.functions.len().saturating_sub(1))
            .sum::<usize>(),
        if u4 { 61 } else { 52 },
        "{name}"
    );
}

#[test]
fn usb_boot_clock_and_flow_control_survive_reload() -> Result<(), String> {
    super::super::check_functions(
        super::LIB,
        &[
            (
                "ATmega8U2-M",
                &[
                    ("2", "XTAL2", "output"),
                    ("24", "dW", "bidirectional"),
                    ("12", "~{RTS}", "output"),
                    ("13", "~{CTS}", "input"),
                ],
            ),
            (
                "ATmega32U2-A",
                &[
                    ("16", "PDI", "input"),
                    ("17", "PDO", "output"),
                    ("22", "CLKO", "output"),
                    ("24", "~{RESET}", "input"),
                ],
            ),
            (
                "ATmega16U4RC-A",
                &[
                    ("29", "~{OC4B}", "output"),
                    ("30", "ADC13", "input"),
                    ("31", "~{OC4A}", "output"),
                    ("26", "~{OC4D}", "output"),
                ],
            ),
            (
                "ATmega32U4-M",
                &[
                    ("12", "~{RTS}", "output"),
                    ("22", "~{CTS}", "input"),
                    ("33", "~{HWB}", "input"),
                    ("32", "CLKO", "output"),
                ],
            ),
        ],
    )
}
