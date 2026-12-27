const LIBRARY: &str = "CPLD_Xilinx";

pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    Some(match name {
        "XC9536XL-xxPCx44" | "XC9572XL-xxPCx44" => &[&["10", "23", "31"], &["21", "41"]],
        "XC9536XL-xxVQx44" | "XC9572XL-xxVQx44" => &[&["4", "17", "25"], &["15", "35"]],
        "XC9536XL-xxVQx64" => &[&["3", "37"], &["21", "41", "54"]],
        "XC9572XL-xxVQx64" => &[&["3", "37"], &["14", "21", "41", "54"], &["26", "55"]],
        "XC9572XL-xxCSx48" => &[&["C1", "F7"], &["A5", "D1", "F3"]],
        "XC9572XL-xxTQx100" => &[
            &["5", "57", "98"],
            &["26", "38", "51", "88"],
            &["21", "31", "44", "62", "69", "75", "84", "100"],
        ],
        _ => return None,
    })
}

fn unconnected(name: &str) -> &'static [&'static str] {
    match name {
        // DS058 p. 6 differs from DS057 p. 7 even on the supply pads.
        "XC9536XL-xxVQx64" => &[
            "1", "4", "12", "13", "14", "18", "23", "26", "31", "32", "34", "40", "46", "47", "51",
            "52", "58", "59",
        ],
        "XC9572XL-xxTQx100" => &["2", "7", "19", "24", "34", "43", "46", "73", "80"],
        "XCR3064XL-VQ100" | "XCR3064-VQ100" => &[
            "1", "2", "5", "7", "22", "24", "27", "28", "49", "50", "53", "55", "70", "72", "77",
            "78",
        ],
        _ => &[],
    }
}

pub(super) fn check_placement(name: &str, pads: &[String]) {
    for &nc in unconnected(name) {
        assert!(
            !pads.iter().any(|pad| pad == nc),
            "{name} exposes NC pad {nc}"
        );
    }
    if name == "XC9536XL-xxVQx64" {
        assert!(pads.iter().any(|n| n == "21") && pads.iter().any(|n| n == "55"));
    }
}

#[test]
fn kicad_xilinx_checks_package_wiring_and_unbonded_pads() -> Result<(), String> {
    // Include the two historical aliases in reload coverage. Their maps are XL only.
    super::check_libraries([(LIBRARY, 22)], |part, name, style| {
        let pins: Vec<_> = part.pins.iter().filter(|p| p.style == style).collect();
        let pad = |n: &str, label: &str, role: &str| {
            pins.iter()
                .any(|p| p.number == n && p.name == label && p.electrical == role && !p.hidden)
        };
        let nc = unconnected(name);
        if name == "XC9536XL-xxVQx64" {
            assert!(pad("21", "GND", "power_in") && pad("55", "VCCIO", "power_in"));
            assert_eq!(
                pins.iter()
                    .filter(|p| p.electrical == "bidirectional")
                    .count(),
                36
            );
        }
        assert_eq!(
            pins.iter().filter(|p| p.electrical == "no_connect").count(),
            nc.len()
        );
        for &n in nc {
            assert!(
                pins.iter()
                    .any(|p| p.number == n && p.hidden && p.electrical == "no_connect"),
                "{name} {n}"
            );
        }
        let count = match name {
            "XC7336" | "XCR3064-VQ44" | "XCR3064XL-VQ44" => 44,
            "XC95108PC84" => 84,
            "XC9572XL-xxCSx48" => 48,
            "XC95144XL-TQ144" | "XCR3256XL-TQ144" | "XCR3256-TQ144" => 144,
            _ if name.ends_with("x44") => 44,
            _ if name.ends_with("x64") => 64,
            _ => 100,
        };
        assert_eq!(pins.len(), count, "{name}");
        let unique: std::collections::BTreeSet<_> =
            pins.iter().map(|p| p.number.as_str()).collect();
        assert_eq!(unique.len(), count);
        if count != 48 {
            assert!((1..=count).all(|n| unique.contains(n.to_string().as_str())));
        }
        if name.starts_with("XC9536XL") {
            assert!(part.field("Description").contains("36 Macrocells"));
        }
        match name {
            "XC7336" => assert!(pad("28", "I/FI_A", "input") && pad("42", "I/FI_B", "input")),
            "XC9572XL-xxVQx64" => {
                assert!(pad("14", "GND", "power_in") && pad("26", "VCCIO", "power_in"));
            }
            "XC95144XL-TQ144" => assert!(
                pad("63", "TDI", "input")
                    && pad("65", "TMS", "input")
                    && pad("67", "TCK", "input")
                    && pad("122", "TDO", "output")
            ),
            "XCR3064-VQ44" => {
                assert!(pad("4", "GND", "power_in") && pad("1", "A8", "bidirectional"));
            }
            "XCR3064XL-VQ44" => {
                assert!(pad("4", "PORT_EN", "input") && pad("40", "CLK0/IN0", "input"));
            }
            "XCR3128-VQ100" => {
                assert!(pad("11", "GND", "power_in") && pad("4", "B15/TDI", "bidirectional"));
            }
            "XCR3128XL-VQ100" => {
                assert!(pad("11", "PORT_EN", "input") && pad("4", "F1/TDI", "bidirectional"));
            }
            "XCR3256XL-TQ144" => assert!(pad("81", "G0", "bidirectional")),
            "XCR3064-VQ100" | "XCR3256-TQ144" => assert!(
                part.field("Description")
                    .contains("non-XL package unverified")
            ),
            _ => {}
        }
    })
}

#[test]
fn kicad_xilinx_selects_clock_reset_and_jtag_functions_on_reload() -> Result<(), String> {
    super::check_functions(
        LIBRARY,
        &[
            (
                "XC7336",
                &[
                    ("1", "~{MR}", "input"),
                    ("5", "FCLK0", "input"),
                    ("6", "MC3-1", "output"),
                    ("40", "FOE0", "input"),
                ],
            ),
            (
                "XC9536XL-xxVQx64",
                &[
                    ("15", "GCK1", "input"),
                    ("5", "GTS1", "input"),
                    ("64", "GSR", "input"),
                ],
            ),
            (
                "XC95108PC84",
                &[("9", "GCK1", "input"), ("77", "GTS2", "input")],
            ),
            (
                "XC95108PQ100",
                &[("1", "GSR", "input"), ("29", "GCK3", "input")],
            ),
            (
                "XC95144PQ100",
                &[("3", "GTS3", "input"), ("4", "GTS4", "input")],
            ),
            (
                "XCR3064-VQ44",
                &[("42", "CLK3", "input"), ("38", "~{GTS}", "input")],
            ),
            (
                "XCR3064XL-VQ44",
                &[("1", "TDI", "input"), ("32", "TDO", "output")],
            ),
            (
                "XCR3128-VQ100",
                &[
                    ("37", "CLK2", "input"),
                    ("40", "CLK1", "input"),
                    ("73", "TDO", "output"),
                    ("88", "~{GTS}", "input"),
                    ("92", "CLK3", "input"),
                ],
            ),
            (
                "XCR3128XL-VQ100",
                &[("87", "CLK3", "input"), ("90", "CLK0", "input")],
            ),
            (
                "XCR3256XL-TQ144",
                &[
                    ("4", "J0", "bidirectional"),
                    ("89", "TCK", "input"),
                    ("104", "TDO", "output"),
                ],
            ),
        ],
    )
}
