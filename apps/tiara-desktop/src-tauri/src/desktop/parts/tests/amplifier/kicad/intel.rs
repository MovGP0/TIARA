mod embedded;
mod i386ex;
mod processors;

pub(super) use embedded::is_embedded;

const LIB: &str = "MCU_Intel";

#[test]
fn kicad_intel_pinout_and_memory_options() -> Result<(), String> {
    super::check_libraries([(LIB, 31)], |part, name, style| {
        if name == "I386EX_PQFP" {
            i386ex::check(part, style);
        } else if is_embedded(name) {
            embedded::check(part, name, style);
        } else if name.starts_with("808") {
            processors::check(part, name, style);
        } else if name.starts_with('P') {
            check_mcs51(part, name, style);
        } else {
            check_mcs48(part, name, style);
        }
    })
}

// Intel Embedded Controller Handbook (1988), pp. 101–103, 113 and 125.
fn check_mcs48(part: &tiara_parts::Component, name: &str, style: u16) {
    let (bits, programmable) = match name {
        "8035" | "8039" | "8040" => (0, false),
        "8048" => (10, false),
        "8049" => (11, false),
        "8050" => (12, false),
        "8748" => (10, true),
        "8749" => (11, true),
        _ => panic!("missing Intel device check for {name}"),
    };
    let pins: Vec<_> = part.pins.iter().filter(|p| p.style == style).collect();
    assert_eq!(pins.len(), 40);
    assert_eq!(part.field("Footprint"), "Package_DIP:DIP-40_W15.24mm");
    assert!(
        part.field("Description")
            .starts_with(&format!("Intel {name} "))
    );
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
    check(1, "T0", "bidirectional");
    check(2, "X1", "input");
    check(3, "X2", "output");
    check(4, "~{RESET}", "input");
    check(5, "~{SS}", "input");
    check(6, "~{INT}", "input");
    check(7, "EA", "input");
    check(8, "~{RD}", "output");
    check(9, "~{PSEN}", "output");
    check(10, "~{WR}", "output");
    check(11, "ALE", "output");
    check(20, "VSS", "power_in");
    check(
        25,
        "PROG",
        if programmable {
            "bidirectional"
        } else {
            "output"
        },
    );
    check(26, if programmable { "VDD/VPP" } else { "VDD" }, "power_in");
    check(39, "T1", "input");
    check(40, "VCC", "power_in");
    assert!(has(1, "CLKOUT", "output"));
    assert!(has(3, "~{CLKIN}", "input"));
    assert!(has(25, "PROG_8243", "output"));
    assert_eq!(has(25, "PGM_PULSE", "input"), programmable);
    assert_eq!(has(26, "VPP", "power_in"), programmable);
    assert_eq!(has(7, "EA_VER", "input"), bits > 0 && !programmable);
    for i in 0..8 {
        check(12 + i, &format!("DB.{i}"), "bidirectional");
        check(27 + i, &format!("P1.{i}"), "bidirectional");
        check(
            if i < 4 { 21 + i } else { 31 + i },
            &format!("P2.{i}"),
            "bidirectional",
        );
        assert!(has(12 + i, &format!("AD{i}"), "bidirectional"));
        assert_eq!(has(12 + i, &format!("MEM_A{i}"), "input"), bits > 0);
        assert_eq!(has(12 + i, &format!("VER_D{i}"), "output"), bits > 0);
        assert_eq!(has(12 + i, &format!("PGM_D{i}"), "input"), programmable);
    }
    for i in 8..12 {
        assert!(has(13 + i, &format!("A{i}"), "output"));
        assert_eq!(has(13 + i, &format!("MEM_A{i}"), "input"), i < bits);
    }
}

#[test]
fn kicad_intel_mcs48_bus_clock_expander_and_program_modes_survive_reload() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "8035",
                &[
                    ("1", "CLKOUT", "output"),
                    ("7", "EA_EXT", "input"),
                    ("12", "AD0", "bidirectional"),
                    ("24", "A11", "output"),
                ],
            ),
            (
                "8039",
                &[
                    ("2", "CLKIN", "input"),
                    ("3", "~{CLKIN}", "input"),
                    ("39", "CNT", "input"),
                ],
            ),
            (
                "8040",
                &[
                    ("21", "P2.0/8243", "bidirectional"),
                    ("25", "PROG_8243", "output"),
                ],
            ),
            (
                "8048",
                &[
                    ("7", "EA_VER", "input"),
                    ("23", "A10_LO", "input"),
                    ("24", "A11_LO", "input"),
                ],
            ),
            (
                "8049",
                &[
                    ("19", "VER_D7", "output"),
                    ("23", "MEM_A10", "input"),
                    ("24", "A11_LO", "input"),
                ],
            ),
            (
                "8050",
                &[
                    ("4", "ADDR_LATCH", "input"),
                    ("12", "MEM_A0", "input"),
                    ("24", "MEM_A11", "input"),
                ],
            ),
            (
                "8748",
                &[
                    ("1", "PGM_MODE", "input"),
                    ("7", "EA_PGM", "input"),
                    ("12", "PGM_D0", "input"),
                    ("25", "PGM_PULSE", "input"),
                    ("26", "VPP", "power_in"),
                ],
            ),
            (
                "8749",
                &[
                    ("23", "MEM_A10", "input"),
                    ("24", "A11_LO_H", "input"),
                    ("27", "P1.0_LO_H", "input"),
                    ("28", "P1.1_LO_H", "input"),
                ],
            ),
        ],
    )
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
