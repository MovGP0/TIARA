use tiara_parts::Component;

const LIB: &str = "MCU_Microchip_SAMV";

pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    match name {
        "ATSAMV71Q19B-A" | "ATSAMV71Q20B-A" | "ATSAMV71Q21B-A" => Some(&[
            &["29", "33", "50", "81", "107"],
            &["30", "43", "72", "80", "96"],
            &["44", "61", "95", "115", "135", "138"],
        ]),
        _ => None,
    }
}

#[test]
fn kicad_samv_preserve_supplies_and_reset_on_lqfp144() -> Result<(), String> {
    super::check_libraries([(LIB, 3)], check)
}

#[test]
fn kicad_samv_select_clocks_debug_and_network_functions() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "ATSAMV71Q19B-A",
                &[
                    ("35", "XIN32", "input"),
                    ("36", "XOUT32", "output"),
                    ("141", "XOUT", "output"),
                    ("142", "XIN", "input"),
                ],
            ),
            (
                "ATSAMV71Q20B-A",
                &[
                    ("79", "SWDIO", "bidirectional"),
                    ("89", "SWCLK", "input"),
                    ("87", "ERASE", "input"),
                    ("109", "TRACESWO", "output"),
                ],
            ),
            (
                "ATSAMV71Q21B-A",
                &[
                    ("1", "GREFCK", "input"),
                    ("126", "CRSDV", "input"),
                    ("144", "DAC0", "output"),
                    ("65", "SPI0_MISO", "bidirectional"),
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
    assert_eq!(pins.len(), 144);
    verify("3", "VDDOUT", "power_out");
    verify("5", "VDDIN", "power_in");
    verify("8", "VREFN", "input");
    verify("9", "VREFP", "input");
    verify("83", "~{NRST}", "bidirectional");
    verify("140", "VBG", "input");
    verify("108", "PD29", "bidirectional");
    // Microchip DS60001527J deprecates the SDRAM controller in the package tables.
    assert!(pins.iter().flat_map(|p| &p.functions).all(|f| !matches!(
        f.name.as_str(),
        "SDCK" | "SDCKE" | "SDA10" | "SDCS" | "SDWE" | "BA0" | "BA1" | "RAS" | "CAS"
    )));
}
