use tiara_parts::Component;

const LIB: &str = "MCU_NXP_LPC";

pub(super) fn check(component: &Component, name: &str, style: u16) {
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let large = name.contains("BD64");
    let verify = |pad: &str, label: &str, role: &str| {
        let p = pins
            .iter()
            .find(|p| p.number == pad)
            .unwrap_or_else(|| panic!("{name} pad {pad}"));
        assert_eq!(p.name, label);
        assert_eq!(p.electrical, role);
    };
    assert_eq!(pins.len(), if large { 64 } else { 48 });
    assert_eq!(
        pins.iter().filter(|p| p.name.starts_with("PIO2_")).count(),
        if large { 16 } else { 0 }
    );
    verify("1", "XTALIN", "input");
    verify("2", "XTALOUT", "output");
    verify("3", "VREF_CMP", "input");
    verify(if large { "55" } else { "43" }, "VSS", "power_in");
    verify(if large { "56" } else { "44" }, "VDD", "power_in");
    verify(if large { "57" } else { "45" }, "RTCXOUT", "output");
    verify(if large { "58" } else { "46" }, "RTCXIN", "input");
    verify(if large { "63" } else { "47" }, "VDDIO", "power_in");
    verify(if large { "64" } else { "48" }, "VSSIO", "power_in");
}

#[test]
fn kicad_lpc122x_selects_debug_comparator_and_serial_routes() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "LPC1224FBD48-121",
                &[
                    ("4", "ACMP0_I0", "input"),
                    ("10", "ACMP1_I2", "input"),
                    ("11", "ACMP1_I3", "input"),
                    ("13", "ACMP1_O", "output"),
                    ("14", "ROSC", "bidirectional"),
                    ("27", "~{ISP}", "input"),
                    ("28", "~{RESET}", "input"),
                    ("33", "SWCLK", "input"),
                    ("38", "SWDIO", "bidirectional"),
                    ("39", "~{WAKEUP}", "input"),
                ],
            ),
            (
                "LPC1227FBD64-301",
                &[
                    ("10", "SWDIO", "bidirectional"),
                    ("11", "SWCLK", "input"),
                    ("37", "SCL", "bidirectional"),
                    ("38", "SDA", "bidirectional"),
                    ("51", "AD5", "input"),
                    ("59", "CT32B1_MAT0", "output"),
                    ("60", "CT32B1_CAP1", "input"),
                    ("61", "TXD1", "output"),
                    ("62", "RXD1", "input"),
                ],
            ),
        ],
    )
}
