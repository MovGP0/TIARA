use tiara_parts::Component;

const LIB: &str = "MCU_Microchip_PIC10";

#[test]
fn kicad_pic10_keep_package_wiring_and_input_only_reset() -> Result<(), String> {
    super::check_libraries([(LIB, 24)], check)
}

#[test]
fn kicad_pic10_select_programming_and_peripheral_functions() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "PIC10F202-IOT",
                &[
                    ("1", "ICSPDAT", "bidirectional"),
                    ("3", "ICSPCLK", "input"),
                    ("6", "~{MCLR}", "input"),
                ],
            ),
            (
                "PIC10F206-IMC",
                &[
                    ("5", "CIN+", "input"),
                    ("4", "CIN-", "input"),
                    ("3", "COUT", "output"),
                ],
            ),
            (
                "PIC10F222-IP",
                &[
                    ("5", "AN0", "input"),
                    ("4", "AN1", "input"),
                    ("3", "FOSC4", "output"),
                ],
            ),
            (
                "PIC10F320-IMC",
                &[
                    ("5", "PWM1", "output"),
                    ("4", "NCO1CLK", "input"),
                    ("3", "NCO1", "output"),
                ],
            ),
            (
                "PIC10F322-IOT",
                &[
                    ("1", "CWG1A", "output"),
                    ("3", "CWG1B", "output"),
                    ("4", "CWG1FLT", "input"),
                    ("6", "VPP", "input"),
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
    let sot = name.ends_with("-IOT");
    let dfn = name.ends_with("-IMC");
    assert_eq!(
        pins.len(),
        if sot {
            6
        } else if dfn {
            9
        } else {
            8
        }
    );
    let port = if name.starts_with("PIC10F3") {
        "RA"
    } else {
        "GP"
    };
    let numbers = if sot {
        ["1", "3", "4", "6"]
    } else {
        ["5", "4", "3", "8"]
    };
    for (i, n) in numbers.into_iter().enumerate() {
        verify(
            n,
            &format!("{port}{i}"),
            if i == 3 { "input" } else { "bidirectional" },
        );
    }
    verify(if sot { "5" } else { "2" }, "VDD", "power_in");
    verify(if sot { "2" } else { "7" }, "VSS", "power_in");
    if !sot {
        for n in ["1", "6"] {
            assert!(pin(n).hidden);
            assert_eq!(pin(n).electrical, "no_connect");
        }
    }
    if dfn {
        verify("9", "EP", "passive");
    }
}
