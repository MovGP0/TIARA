const LIBRARY: &str = "CPLD_Altera";

// Altera PT-EPM570-1.4 and PT-EPM570Z-1.0, dedicated pins, page 1.
fn unconnected(name: &str) -> &'static str {
    match name {
        "EPM570F256" => {
            "D6 D7 D8 D9 D10 E5 E6 E7 E8 E9 E10 E11 E12 F4 F5 F6 F7 F10 F11 F12
            G4 G5 G6 G11 G12 G13 H4 H13 J4 J13 K4 K5 K6 K11 K12 K13 L5 L7 L10 L11 L12
            M6 M7 M10 M11 M12 N6 N7 N8 N9 N10 N11"
        }
        "EPM570M256" | "EPM570ZM256" => {
            "D5 C7 D8 D14 C14 C4 D6 C6 B10 B11 D16 D15 F18 D4
            H4 G4 D7 D13 G17 D17 E4 G3 F4 H17 G18 F17 K2 K19 L2 L19 R4 P4 N4 N17 P18 R17
            P3 U8 U16 T17 P17 U6 U7 U13 U14 U15 U5 V7 W9 W10 V15 V14"
        }
        _ => "",
    }
}

pub(super) fn check_placement(name: &str, pads: &[String]) {
    for nc in unconnected(name).split_whitespace() {
        assert!(
            !pads.iter().any(|pad| pad == nc),
            "{name} exposes NC ball {nc}"
        );
    }
}

fn package(name: &str) -> (usize, [usize; 4]) {
    match name {
        "EPM1270F256" | "EPM1270M256" => (256, [51, 53, 55, 53]),
        "EPM1270T144" => (144, [26, 30, 30, 30]),
        "EPM2210F256" => (256, [49, 51, 53, 51]),
        "EPM2210F324" => (324, [68, 66, 72, 66]),
        "EPM240ZM68" => (68, [27, 27, 0, 0]),
        "EPM570T144" | "EPM570ZM144" => (144, [56, 60, 0, 0]),
        "EPM570F256" | "EPM570M256" | "EPM570ZM256" => (256, [78, 82, 0, 0]),
        _ if name.starts_with("EPM240") => (100, [38, 42, 0, 0]),
        _ => (100, [36, 40, 0, 0]),
    }
}

#[test]
fn kicad_altera_checks_banks_and_legacy_io() -> Result<(), String> {
    super::check_libraries([(LIBRARY, 25)], |part, name, style| {
        let pins: Vec<_> = part.pins.iter().filter(|p| p.style == style).collect();
        let pad = |n: &str, label: &str, role: &str| {
            pins.iter()
                .any(|p| p.number == n && p.name == label && p.electrical == role && !p.hidden)
        };
        let io = pins.iter().filter(|p| p.electrical == "bidirectional");
        if name.starts_with("EPM") {
            let (total, banks) = package(name);
            assert_eq!(pins.len(), total, "{name}");
            assert_eq!(
                pins.iter()
                    .map(|p| &p.number)
                    .collect::<std::collections::BTreeSet<_>>()
                    .len(),
                total
            );
            assert_eq!(io.clone().count(), banks.iter().sum::<usize>());
            for (i, count) in banks.into_iter().enumerate() {
                let prefix = format!("IO{}_", i + 1);
                assert_eq!(
                    io.clone().filter(|p| p.name.starts_with(&prefix)).count(),
                    count,
                    "{name} {prefix}"
                );
            }
            let nc = unconnected(name).split_whitespace();
            assert_eq!(
                pins.iter().filter(|p| p.electrical == "no_connect").count(),
                nc.clone().count()
            );
            for n in nc {
                assert!(
                    pins.iter()
                        .any(|p| p.number == n && p.hidden && p.electrical == "no_connect"),
                    "{name} {n}"
                );
            }
        } else {
            let (total, count) = match name {
                "EP310" | "EP320" => {
                    assert!(pad("11", "IN11", "input") && pad("20", "VCC", "power_in"));
                    (20, 8)
                }
                "EP600" => (24, 16),
                "EP1810" => (68, 48),
                "EP1210" | "EP910" => (40, 24),
                _ => unreachable!("unexpected EPLD {name}"),
            };
            assert_eq!(pins.len(), total);
            assert_eq!(io.count(), count, "{name}");
        }
    })
}

#[test]
fn kicad_altera_reloads_shared_functions() -> Result<(), String> {
    super::check_unit_functions(
        LIBRARY,
        &[
            ("EP310", 1, &[("1", "CLK", "input")]),
            ("EP320", 1, &[("1", "IN", "input")]),
            (
                "EP1210",
                1,
                &[("38", "CLK2", "input"), ("40", "VPP", "power_in")],
            ),
            (
                "EP1810",
                1,
                &[("17", "CLK1", "input"), ("53", "INP13", "input")],
            ),
            (
                "EPM570F256",
                1,
                &[
                    ("H5", "GCLK0", "input"),
                    ("M8", "DEV_OE", "input"),
                    ("M9", "DEV_CLRn", "input"),
                ],
            ),
            ("EPM570ZM144", 1, &[("A8", "IO1_A8", "bidirectional")]),
            ("EPM1270F256", 2, &[("M9", "DEV_CLRn", "input")]),
        ],
    )
}
