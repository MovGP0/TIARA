use tiara_parts::Component;

pub(super) const LPC433X_POWER_STACKS: &[&[&str]] = &[
    &["C8", "D4", "D5", "G8", "J3", "J6"],
    &["E4", "E5", "F4"],
    &["F10", "K5"],
];

pub(super) fn check(component: &Component, name: &str, style: u16) {
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let has = |pad: &str, label: &str| {
        pins.iter()
            .any(|p| p.number == pad && p.functions.iter().any(|f| f.name == label))
    };
    let desc = component.field("Description");
    if name.starts_with("LPC176") {
        assert_eq!(pins.len(), 100);
        assert!(
            pins.iter()
                .any(|p| p.number == "13" && p.hidden && p.electrical == "no_connect")
        );
        let ethernet = !matches!(name, "LPC1763FBD100" | "LPC1765FBD100");
        let usb = !matches!(name, "LPC1763FBD100" | "LPC1767FBD100");
        let otg = usb && name != "LPC1764FBD100";
        assert_eq!(has("87", "ENET_MDC"), ethernet);
        assert_eq!(has("86", "ENET_MDIO"), ethernet);
        assert!(!has("65", "ENET_MDC"));
        assert_eq!(has("29", "USB_D+"), usb);
        assert_eq!(has("30", "USB_D-"), usb);
        assert_eq!(has("21", "VBUS"), usb);
        assert_eq!(has("46", "RD1"), usb);
        assert_eq!(has("33", "USB_PPWR"), otg);
        assert_eq!(has("25", "USB_SDA"), otg);
        assert_eq!(has("6", "AOUT"), name != "LPC1764FBD100");
        assert_eq!(has("81", "I2SRX_CLK"), name != "LPC1764FBD100");
        assert_eq!(
            has("82", "RX_MCLK"),
            !matches!(name, "LPC1763FBD100" | "LPC1764FBD100")
        );
        assert_eq!(desc.contains("120 MHz"), name == "LPC1769FBD100");
    } else if name.starts_with("LPC214") {
        assert_eq!(pins.len(), 64);
        let adc1 = !matches!(name, "LPC2141FBD64" | "LPC2142FBD64");
        assert_eq!(has("9", "AOUT"), name != "LPC2141FBD64");
        assert_eq!(has("30", "AD1.0"), adc1);
        assert_eq!(has("41", "~{DCD1}"), adc1);
        assert!(desc.contains("2 kB endpoint RAM"));
        assert_eq!(
            desc.contains("8 kB shared USB DMA RAM"),
            matches!(name, "LPC2146FBD64" | "LPC2148FBD64")
        );
        assert!(
            pins.iter()
                .any(|p| p.number == "3" && p.name == "RTCX1" && p.electrical == "input")
        );
        assert!(
            pins.iter()
                .any(|p| p.number == "5" && p.name == "RTCX2" && p.electrical == "output")
        );
        assert!(
            pins.iter()
                .any(|p| p.number == "17" && p.name == "P0.31" && p.electrical == "output")
        );
    } else {
        assert_eq!(name, "LPC433xxET100");
        assert_eq!(pins.len(), 100);
        assert_eq!(
            pins.iter()
                .filter(|p| p.functions.iter().any(|f| f.name.starts_with("GPIO")))
                .count(),
            49
        );
        assert!(!pins.iter().any(|p| {
            p.functions
                .iter()
                .any(|f| f.name.starts_with("LCD_") || f.name.contains("ULPI"))
        }));
        assert!(
            pins.iter()
                .any(|p| p.number == "E3" && p.name == "USB0_VBUS" && p.electrical == "input")
        );
        assert!(
            pins.iter()
                .any(|p| p.number == "F3" && p.name == "USB0_RREF" && p.electrical == "passive")
        );
        assert!(desc.contains("USB1 FS"));
    }
}

#[test]
fn kicad_lpc_large_selects_package_specific_boot_bus_and_analog_routes() -> Result<(), String> {
    super::check_functions(
        "MCU_NXP_LPC",
        &[
            (
                "LPC1764FBD100",
                &[
                    ("3", "SWDIO", "bidirectional"),
                    ("35", "~{MCABORT}", "input"),
                    ("53", "~{ISP}", "input"),
                    ("64", "USB_CONNECT", "output"),
                    ("95", "ENET_TXD0", "output"),
                ],
            ),
            (
                "LPC1769FBD100",
                &[
                    ("6", "AOUT", "output"),
                    ("24", "USB_SCL", "bidirectional"),
                    ("33", "USB_PPWR", "output"),
                    ("85", "TX_MCLK", "output"),
                ],
            ),
            (
                "LPC2141FBD64",
                &[
                    ("17", "CONNECT", "output"),
                    ("24", "RTCK", "bidirectional"),
                    ("26", "MAT0.0", "open_collector"),
                    ("41", "~{ISP}", "input"),
                    ("58", "VBUS", "input"),
                ],
            ),
            (
                "LPC2148FBD64",
                &[
                    ("9", "AOUT", "output"),
                    ("35", "~{RTS1}", "output"),
                    ("46", "EINT0", "input"),
                    ("2", "AD1.7", "input"),
                ],
            ),
            (
                "LPC433xxET100",
                &[
                    ("C10", "~{ISP/BOOT}", "input"),
                    ("K2", "BOOT0", "input"),
                    ("B10", "BOOT3", "input"),
                    ("A2", "DAC", "output"),
                    ("C4", "SWDIO", "bidirectional"),
                    ("G1", "ENET_TX_EN", "output"),
                    ("E7", "~{SPIFI_CS}", "output"),
                    ("J2", "EMC_D15", "bidirectional"),
                    ("K1", "EMC_A7", "output"),
                    ("D10", "USB1_VBUS", "input"),
                ],
            ),
        ],
    )
}
