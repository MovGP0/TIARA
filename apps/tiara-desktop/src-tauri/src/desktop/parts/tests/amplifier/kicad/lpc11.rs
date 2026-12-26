use tiara_parts::Component;

const LIB: &str = "MCU_NXP_LPC";

#[test]
fn kicad_lpc11_preserves_package_wiring_and_series_options() -> Result<(), String> {
    super::check_libraries([(LIB, 55)], check)
}

fn check(component: &Component, name: &str, style: u16) {
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let has = |pad: &str, label: &str| {
        pins.iter()
            .any(|p| p.number == pad && p.functions.iter().any(|f| f.name == label))
    };
    if matches!(name, "LPC1102UK" | "LPC1104UK") {
        assert_eq!(pins.len(), 16);
        let isp = name == "LPC1104UK";
        assert_eq!(has("C1", "~{ISP}"), isp);
        assert!(has(if isp { "B2" } else { "C1" }, "~{RESET}"));
        assert_eq!(has("A1", "SCK0"), isp);
        return;
    }
    if !name.starts_with("LPC111") {
        return;
    }
    let xl = name.ends_with('3');
    let qfp = name.contains("BD48");
    let desc = component.field("Description");
    assert_eq!(desc.contains("LPC1100XL"), xl);
    assert_eq!(desc.contains("2 SPI"), qfp || xl);
    assert_eq!(pins.len(), if qfp { 48 } else { 33 });
    assert_eq!(has(if qfp { "17" } else { "12" }, "MOSI1"), xl);
    assert_eq!(has(if qfp { "30" } else { "20" }, "MISO1"), xl);
    if qfp {
        assert!(has("13", "SCK1"));
        assert_eq!(has("43", "SCK1"), xl);
        assert_eq!(has("31", "CT32B0_CAP1"), xl);
    } else {
        assert!(
            pins.iter()
                .any(|p| p.number == "33" && p.name == "VSS" && p.electrical == "power_in")
        );
        assert_eq!(has("28", "SCK1"), xl);
        assert_eq!(has("1", "~{SSEL1}"), xl);
    }
    if name.ends_with("-323") {
        assert!(desc.contains("48 kB flash"));
    }
    if name.ends_with("-333") {
        assert!(desc.contains("56 kB flash"));
    }
}

#[test]
fn kicad_lpc11_selects_package_specific_boot_spi_and_timer_pins() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "LPC1102UK",
                &[
                    ("A4", "SWCLK", "input"),
                    ("B3", "CT32B1_CAP0", "input"),
                    ("C1", "~{RESET}", "input"),
                    ("D4", "SWDIO", "bidirectional"),
                ],
            ),
            (
                "LPC1104UK",
                &[
                    ("A1", "SCK0", "bidirectional"),
                    ("A3", "MISO0", "bidirectional"),
                    ("B2", "~{RESET}", "input"),
                    ("C1", "~{ISP}", "input"),
                ],
            ),
            (
                "LPC1111FHN33-101",
                &[
                    ("1", "~{DTR}", "output"),
                    ("3", "~{ISP}", "input"),
                    ("10", "SCL", "bidirectional"),
                    ("11", "SDA", "bidirectional"),
                    ("26", "~{WAKEUP}", "input"),
                ],
            ),
            (
                "LPC1114JHI33-303",
                &[
                    ("1", "~{SSEL1}", "bidirectional"),
                    ("12", "MOSI1", "bidirectional"),
                    ("20", "MISO1", "bidirectional"),
                    ("28", "SCK1", "bidirectional"),
                ],
            ),
            (
                "LPC1114JBD48-323",
                &[
                    ("18", "RXD", "input"),
                    ("19", "~{SSEL1}", "output"),
                    ("21", "TXD", "output"),
                    ("31", "CT32B0_CAP1", "input"),
                    ("40", "AD5", "input"),
                ],
            ),
        ],
    )
}
