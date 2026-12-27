const LIB: &str = "MCU_Intel";

#[test]
fn kicad_intel_hmos_dip_pinout_and_memory_options() -> Result<(), String> {
    super::check_libraries([(LIB, 5)], check_mcs51)
}

// Intel 272318-002, figure 2 and the port descriptions on pages 4 and 5.
fn check_mcs51(part: &tiara_parts::Component, name: &str, style: u16) {
    let pins: Vec<_> = part.pins.iter().filter(|p| p.style == style).collect();
    assert_eq!(pins.len(), 40);
    assert_eq!(part.field("Footprint"), "Package_DIP:DIP-40_W15.24mm");
    let pin = |n: u8| {
        let number = n.to_string();
        pins.iter()
            .copied()
            .find(|p| p.number == number)
            .unwrap_or_else(|| panic!("{name} lost pad {n}"))
    };
    let check = |n, label: &str, role: &str| {
        let p = pin(n);
        assert_eq!(p.name, label, "{name} pad {n}");
        assert_eq!(p.electrical, role, "{name} pad {n}");
        assert!(!p.hidden, "{name} pad {n}");
    };
    let has = |n, label: &str, role: &str| {
        pin(n)
            .functions
            .iter()
            .any(|f| f.name == label && f.electrical == role)
    };
    let eprom = matches!(name, "P8751BH" | "P8752BH");
    let timer2 = matches!(name, "P8052AH" | "P8752BH");
    let internal = name != "P8031AH";
    for i in 0..8 {
        let timer = match (timer2, i) {
            (true, 0) => "/T2",
            (true, 1) => "/T2EX",
            _ => "",
        };
        check(1 + i, &format!("P1.{i}{timer}"), "bidirectional");
        check(21 + i, &format!("P2.{i}/A{}", i + 8), "bidirectional");
        check(39 - i, &format!("P0.{i}/AD{i}"), "bidirectional");
        assert!(has(39 - i, &format!("AD{i}"), "bidirectional"));
        assert!(has(39 - i, &format!("P0.{i}/OD"), "open_collector"));
        assert!(has(21 + i, &format!("A{}", i + 8), "output"));
        assert_eq!(has(1 + i, &format!("MEM_A{i}"), "input"), internal);
        assert_eq!(
            has(21 + i, &format!("MEM_A{}", i + 8), "input"),
            internal && i < 4 + u8::from(timer2)
        );
        assert_eq!(has(39 - i, &format!("PGM_D{i}"), "input"), eprom);
        assert_eq!(
            has(39 - i, &format!("VER_D{i}"), "open_collector"),
            internal
        );
    }
    for (i, label) in (0_u8..).zip([
        "RXD", "TXD", "~{INT0}", "~{INT1}", "T0", "T1", "~{WR}", "~{RD}",
    ]) {
        check(10 + i, &format!("P3.{i}/{label}"), "bidirectional");
        assert!(has(
            10 + i,
            label,
            if matches!(i, 1 | 6 | 7) {
                "output"
            } else {
                "input"
            }
        ));
    }
    check(9, "RST", "input");
    check(18, "XTAL2", "output");
    check(19, "XTAL1", "input");
    check(20, "VSS", "power_in");
    check(29, "~{PSEN}", "output");
    check(40, "VCC", "power_in");
    if eprom {
        check(30, "ALE/~{PROG}", "bidirectional");
        check(31, "~{EA}/VPP", "input");
    } else {
        check(30, "ALE", "output");
        check(31, "~{EA}", "input");
    }
    assert_eq!(has(1, "T2", "input"), timer2);
    assert_eq!(has(2, "T2EX", "input"), timer2);
    assert_eq!(has(30, "~{PROG}", "input"), eprom);
    assert_eq!(has(31, "VPP", "power_in"), eprom);
    assert_eq!(has(31, "EA_LO", "input"), !internal);
    assert!(
        pins.iter()
            .flat_map(|p| &p.functions)
            .all(|f| !matches!(f.name.as_str(), "MOSI" | "MISO" | "SCK"))
    );
}

#[test]
fn kicad_intel_hmos_clock_bus_and_programming_choices_survive_reload() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "P8031AH",
                &[
                    ("18", "CLKIN", "input"),
                    ("19", "GND_EXT", "input"),
                    ("31", "EA_LO", "input"),
                    ("39", "AD0", "bidirectional"),
                    ("28", "A15", "output"),
                ],
            ),
            (
                "P8051AH",
                &[
                    ("10", "RXD_M0", "bidirectional"),
                    ("11", "TXD_CLK", "output"),
                    ("32", "P0.7/OD", "open_collector"),
                ],
            ),
            (
                "P8052AH",
                &[
                    ("1", "T2", "input"),
                    ("2", "T2EX", "input"),
                    ("16", "~{WR}", "output"),
                    ("17", "~{RD}", "output"),
                ],
            ),
            (
                "P8751BH",
                &[
                    ("1", "MEM_A0", "input"),
                    ("24", "MEM_A11", "input"),
                    ("29", "PSEN_LO", "input"),
                    ("30", "~{PROG}", "input"),
                    ("31", "VPP", "power_in"),
                    ("32", "PGM_D7", "input"),
                ],
            ),
            (
                "P8752BH",
                &[
                    ("25", "MEM_A12", "input"),
                    ("28", "~{VERIFY}", "input"),
                    ("39", "VER_D0", "open_collector"),
                ],
            ),
            (
                "P8752BH",
                &[("30", "ALE", "output"), ("31", "~{EA}", "input")],
            ),
        ],
    )
}
