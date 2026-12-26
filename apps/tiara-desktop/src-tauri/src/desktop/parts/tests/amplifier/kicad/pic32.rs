use tiara_parts::Component;

const LIB: &str = "MCU_Microchip_PIC32";

pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    let model = name.strip_prefix("PIC32")?;
    Some(if model.starts_with("MK1024") {
        &[&["15", "36", "45", "65", "75", "85"]]
    } else if model.starts_with("MX795") {
        &[&["15", "36", "45", "65", "75"]]
    } else if model.starts_with("MX575") {
        &[&["9", "25", "41"], &["10", "26", "38", "57"]]
    } else if model.starts_with("MX") && model.ends_with("D-IPT") {
        &[&["6", "29", "39"], &["28", "40"]]
    } else {
        return None;
    })
}

#[test]
fn kicad_pic32_keep_supply_and_programming_pins_by_device() -> Result<(), String> {
    super::check_libraries([(LIB, 17)], check)
}

#[test]
fn kicad_pic32_select_usb_clock_and_network_signals() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "PIC32MK1024GPE100-xPT",
                &[
                    ("69", "USBID1", "input"),
                    ("77", "USBID2", "input"),
                    ("74", "SOSCO", "output"),
                    ("26", "PGEC1", "input"),
                ],
            ),
            (
                "PIC32MM0064GPL028x-ML",
                &[
                    ("1", "PGED1", "bidirectional"),
                    ("2", "PGEC1", "input"),
                    ("6", "OSC1", "input"),
                    ("7", "OSC2", "output"),
                ],
            ),
            (
                "PIC32MX230F064D-IPT",
                &[
                    ("8", "D+", "bidirectional"),
                    ("9", "D-", "bidirectional"),
                    ("12", "PGED4", "bidirectional"),
                    ("13", "PGEC4", "input"),
                ],
            ),
            (
                "PIC32MX575F512H",
                &[
                    ("36", "RG3", "input"),
                    ("37", "D+", "bidirectional"),
                    ("58", "C1RX", "input"),
                    ("59", "C1TX", "output"),
                ],
            ),
            (
                "PIC32MX795F512L-80x-PT",
                &[
                    ("51", "USBID", "input"),
                    ("57", "RG2", "input"),
                    ("87", "ETXD1", "output"),
                    ("88", "ETXD0", "output"),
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
    let has = |n: &str, label: &str| pin(n).functions.iter().any(|f| f.name == label);
    if name.starts_with("PIC32MM") {
        verify("1", "RB0", "bidirectional");
        verify("17", "VCAP", "passive");
        verify("29", "EP", "passive");
    } else if name.starts_with("PIC32MK") {
        verify("68", "VBAT/VDD", "power_in");
        verify("73", "RC13/SOSCI", "input");
        verify("74", "RB8", "input");
    } else if name.starts_with("PIC32MX795") {
        verify("38", "RA1/TCK", "bidirectional");
        verify("63", "RC12/OSC1/CLKI", "bidirectional");
        verify("85", "VCAP/VDDCORE", "passive");
    } else if name.starts_with("PIC32MX575") {
        verify("35", "VUSB3V3", "power_in");
        verify("56", "VCAP", "passive");
        assert_eq!(pins.len(), 64);
    } else {
        let fourth = !name.contains("F016D") && !name.contains("F032D");
        let usb = name.starts_with("PIC32MX2");
        verify("7", "VCAP", "passive");
        verify("19", "RA0", "bidirectional");
        assert_eq!(has("12", "PGED4"), fourth);
        assert_eq!(has("13", "PGEC4"), fourth);
        assert_eq!(has("8", "D+"), usb);
        assert_eq!(has("9", "D-"), usb);
        if usb {
            verify("10", "VUSB3V3", "power_in");
            verify("42", "VBUS", "input");
        } else {
            verify("10", "RB12", "bidirectional");
        }
    }
}
