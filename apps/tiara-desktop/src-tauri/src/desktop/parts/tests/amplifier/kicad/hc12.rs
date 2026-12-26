use tiara_parts::Component;

const HC12: &str = "MCU_NXP_HC12";
const HCS12: &str = "MCU_NXP_HCS12";

#[test]
fn kicad_hc12_keeps_supply_and_analog_pins_on_both_styles() -> Result<(), String> {
    super::check_libraries([(HC12, 2), (HCS12, 1)], check)
}

fn check(component: &Component, name: &str, style: u16) {
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let verify = |n: &str, label: &str, role: &str| {
        let p = pins
            .iter()
            .find(|p| p.number == n)
            .unwrap_or_else(|| panic!("{name} pad {n}"));
        assert_eq!(p.name, label, "{name} pad {n}");
        assert_eq!(p.electrical, role, "{name} pad {n}");
    };
    assert!(pins.iter().all(|p| !p.hidden));
    let (total, reset, channels) = match name {
        "MC68HC812A4" => {
            verify("43", "VDDPLL", "power_in");
            verify("44", "XFC", "passive");
            verify("45", "VSSPLL", "power_in");
            verify("88", "PAD1", "input");
            verify("95", "VDDA", "power_in");
            verify("96", "VSSA", "power_in");
            (112, "40", 8)
        }
        "MC68HC912" => {
            assert!(component.field("Description").contains("MC68HC912B32"));
            verify("4", "PP2", "bidirectional");
            verify("52", "PAD1", "input");
            verify("69", "VFP", "power_in");
            verify("70", "PDLC6", "bidirectional");
            (80, "32", 8)
        }
        "MC9S12DT256" => {
            verify("13", "VDD1", "passive");
            verify("43", "VDDPLL", "passive");
            verify("45", "VSSPLL", "power_in");
            verify("48", "TEST", "input");
            verify("65", "VDD2", "passive");
            verify("97", "VREGEN", "input");
            for f in pins.iter().flat_map(|p| &p.functions) {
                assert!(
                    !f.name.contains("BF") && !matches!(f.name.as_str(), "TXB" | "RXB"),
                    "{}",
                    f.name
                );
            }
            (112, "42", 16)
        }
        _ => panic!("unchecked package {name}"),
    };
    assert_eq!(pins.len(), total);
    verify(reset, "~{RESET}", "bidirectional");
    let adc: Vec<_> = pins.iter().filter(|p| p.name.starts_with("PAD")).collect();
    assert_eq!(adc.len(), channels);
    assert!(adc.iter().all(|p| p.electrical == "input"));
}

#[test]
fn kicad_hc12_selects_narrow_bus_debug_and_serial_pins() -> Result<(), String> {
    super::check_functions(
        HC12,
        &[
            (
                "MC68HC812A4",
                &[
                    ("18", "A21", "output"),
                    ("19", "~{TAGHI}", "input"),
                    ("20", "KWD0", "input"),
                    ("28", "D0", "bidirectional"),
                    ("35", "D7", "bidirectional"),
                    ("39", "~{TAGLO}", "input"),
                    ("51", "ARST", "input"),
                    ("74", "~{CSP1}", "output"),
                    ("94", "VSTBY", "power_in"),
                    ("112", "PAI", "input"),
                ],
            ),
            (
                "MC68HC912",
                &[
                    ("3", "PW3", "output"),
                    ("4", "PW2", "output"),
                    ("26", "~{DBE}", "output"),
                    ("40", "AD9", "bidirectional"),
                    ("65", "SDI", "input"),
                    ("66", "SDO", "output"),
                    ("75", "DLCTX", "output"),
                    ("76", "DLCRX", "input"),
                ],
            ),
        ],
    )
}

#[test]
fn kicad_hc12_dt256_routes_spi2_can_and_external_power() -> Result<(), String> {
    super::check_functions(
        HCS12,
        &[
            (
                "MC9S12DT256",
                &[
                    ("13", "VDD1_EXT", "power_in"),
                    ("32", "~{SS2}", "bidirectional"),
                    ("33", "SCK2", "bidirectional"),
                    ("43", "VDDPLL_EXT", "power_in"),
                    ("65", "VDD2_EXT", "power_in"),
                    ("68", "AN08", "input"),
                    ("81", "ETRIG0", "input"),
                    ("82", "ETRIG1", "input"),
                    ("87", "TXCAN4", "output"),
                    ("98", "SCL", "bidirectional"),
                    ("102", "TXCAN1", "output"),
                    ("105", "RXCAN0", "input"),
                    ("108", "~{ECS}", "output"),
                ],
            ),
            (
                "MC9S12DT256",
                &[
                    ("109", "SCK2", "bidirectional"),
                    ("110", "~{SS2}", "bidirectional"),
                    ("111", "MOSI2", "bidirectional"),
                    ("112", "MISO2", "bidirectional"),
                ],
            ),
        ],
    )
}
