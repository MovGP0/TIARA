use tiara_parts::Component;

const LIB: &str = "MCU_Microchip_PIC12";

#[test]
fn kicad_pic12_keep_power_and_gpio_wiring_across_packages() -> Result<(), String> {
    super::check_libraries([(LIB, 114)], check)
}

#[test]
fn kicad_pic12_select_peripherals_without_moving_terminals() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "PIC12CE674-xJW",
                &[
                    ("7", "AN0", "input"),
                    ("6", "VREF", "input"),
                    ("3", "CLKOUT", "output"),
                ],
            ),
            (
                "PIC12F519-xMS",
                &[
                    ("7", "ICSPDAT", "bidirectional"),
                    ("6", "ICSPCLK", "input"),
                    ("4", "~{MCLR}", "input"),
                ],
            ),
            (
                "PIC12HV615-xSN",
                &[
                    ("2", "P1A", "output"),
                    ("3", "P1B", "output"),
                    ("5", "CCP1", "bidirectional"),
                ],
            ),
            (
                "PIC12F683-xMC",
                &[
                    ("7", "ULPWU", "input"),
                    ("5", "COUT", "output"),
                    ("3", "T1G", "input"),
                ],
            ),
            (
                "PIC12HV752-xMC",
                &[
                    ("7", "DACOUT", "output"),
                    ("6", "VREF+", "input"),
                    ("2", "COG1OUT0", "output"),
                ],
            ),
            (
                "PIC12LF1501-xMC",
                &[
                    ("7", "PWM2", "output"),
                    ("6", "NCO1", "output"),
                    ("2", "NCO1CLK", "input"),
                ],
            ),
            (
                "PIC12F1822-xP",
                &[("6", "SCL", "bidirectional"), ("5", "SDA", "bidirectional")],
            ),
            (
                "PIC12LF1840-xSN",
                &[
                    ("4", "~{SS}", "input"),
                    ("6", "SCK", "bidirectional"),
                    ("5", "SDI", "input"),
                    ("3", "SDO", "output"),
                ],
            ),
            (
                "PIC12LF1840T48-xST",
                &[
                    ("13", "TX", "output"),
                    ("12", "RX", "input"),
                    ("11", "INT", "input"),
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
    let radio = name.ends_with("-xST");
    let dfn = name.ends_with("-xMC");
    assert_eq!(
        pins.len(),
        if radio {
            14
        } else if dfn {
            9
        } else {
            8
        }
    );
    let port =
        if name.starts_with("PIC12F1") || name.starts_with("PIC12LF") || name.contains("752-") {
            "RA"
        } else {
            "GP"
        };
    let numbers = if radio {
        ["13", "12", "11", "4", "3", "2"]
    } else {
        ["7", "6", "5", "4", "3", "2"]
    };
    for (i, n) in numbers.into_iter().enumerate() {
        verify(
            n,
            &format!("{port}{i}"),
            if i == 3 { "input" } else { "bidirectional" },
        );
    }
    verify("1", "VDD", "power_in");
    verify(if radio { "14" } else { "8" }, "VSS", "power_in");
    if dfn {
        verify("9", "EP", "passive");
    }
    if radio {
        verify("5", "VDDRF", "power_in");
        verify("6", "CTRL", "input");
        verify("7", "RFOUT", "output");
        verify("8", "VSSRF", "power_in");
        verify("9", "DATA", "bidirectional");
        verify("10", "XTAL", "passive");
    }
    if name.starts_with("PIC12CR509A") {
        assert!(
            pins.iter()
                .flat_map(|p| &p.functions)
                .all(|f| !f.name.starts_with("ICSP"))
        );
    }
}
