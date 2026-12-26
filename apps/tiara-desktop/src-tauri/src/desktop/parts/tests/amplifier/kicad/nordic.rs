use tiara_parts::Component;

const LIB: &str = "MCU_Nordic";

pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    match name {
        "nRF51x22-QFxx" => Some(&[&["1", "12"], &["13", "33", "34"], &["35", "36"]]),
        "nRF52810-QCxx" => Some(&[&["9", "25", "32"], &["20", "29", "33"]]),
        "nRF52810-QFxx" | "nRF52832-QFxx" => Some(&[&["13", "36", "48"], &["31", "45", "49"]]),
        "nRF52811-QCxx" => Some(&[&["20", "29", "33"]]),
        "nRF52820-QDxx" => Some(&[&["37", "41"]]),
        "nRF52833_QDxx" => Some(&[&["8", "18", "30", "40"], &["37", "41"]]),
        "nRF52833_QIxx" | "nRF52840" => {
            Some(&[&["A22", "AD14", "AD23", "B1", "W1"], &["B7", "EP"]])
        }
        "nRF5340-QKxx" => Some(&[&[
            "A19", "AC1", "AG1", "AJ31", "AL3", "AL7", "AL11", "AL17", "AL25", "B8", "B28", "C1",
            "E31", "L1", "N31", "U1",
        ]]),
        "nRF9151-LAxx" => Some(&[&[
            "1", "7", "13", "15", "20", "25", "30", "34", "36", "38", "39", "40", "41", "43", "46",
            "51", "55", "60", "66", "71", "76", "105", "106", "107", "108", "109", "110", "111",
            "112", "113",
        ]]),
        "nRF9160-SIxA" => Some(&[&[
            "1", "5", "6", "7", "8", "9", "11", "14", "17", "21", "27", "31", "36", "41", "44",
            "47", "50", "52", "56", "60", "62", "63", "65", "66", "68", "69", "72", "74", "75",
            "76", "77", "78", "79", "80", "81", "82", "85", "90", "94", "98", "103",
        ]]),
        _ => None,
    }
}

#[test]
fn kicad_nordic_preserves_package_wiring_and_reserved_pads() -> Result<(), String> {
    super::check_libraries([(LIB, 12)], check)
}

#[test]
fn kicad_nordic_routes_fixed_functions_and_selects_build_specific_dec5() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "nRF51x22-QFxx",
                &[
                    ("10", "AREF1", "input"),
                    ("23", "~{RESET}", "input"),
                    ("45", "XL2", "output"),
                    ("46", "XL1", "input"),
                ],
            ),
            (
                "nRF52810-QCxx",
                &[("16", "~{RESET}", "input"), ("4", "AIN2", "input")],
            ),
            (
                "nRF52810-QFxx",
                &[("24", "~{RESET}", "input"), ("4", "AIN0", "input")],
            ),
            ("nRF52811-QCxx", &[("16", "~{RESET}", "input")]),
            (
                "nRF52820-QDxx",
                &[("21", "NC", "no_connect"), ("36", "AIN0", "input")],
            ),
            (
                "nRF52832-QFxx",
                &[("11", "NFC1", "input"), ("21", "SWO", "output")],
            ),
            (
                "nRF52833_QDxx",
                &[("21", "NC", "no_connect"), ("22", "NFC1", "input")],
            ),
            (
                "nRF52833_QIxx",
                &[
                    ("N24", "NC", "no_connect"),
                    ("AD22", "TRACEDATA0", "output"),
                ],
            ),
            (
                "nRF52840",
                &[("AC13", "~{RESET}", "input"), ("N24", "NC", "no_connect")],
            ),
            (
                "nRF5340-QKxx",
                &[
                    ("AH2", "SPIM4_SCK", "output"),
                    ("AK2", "SPIM4_MISO", "input"),
                    ("AL5", "QSPI_IO0", "bidirectional"),
                    ("AE31", "AIN7", "input"),
                ],
            ),
            (
                "nRF9151-LAxx",
                &[
                    ("2", "AIN7", "input"),
                    ("6", "TRACEDATA0", "output"),
                    ("73", "AIN0", "input"),
                ],
            ),
            (
                "nRF9160-SIxA",
                &[
                    ("23", "AIN0", "input"),
                    ("35", "AIN7", "input"),
                    ("38", "TRACEDATA0", "output"),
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
    let (contacts, gpio, nc) = match name {
        "nRF51x22-QFxx" => {
            assert_eq!(pin("49").name, "VSS");
            assert_eq!(pin("38").electrical, "output");
            (49, 31, 0)
        }
        "nRF52810-QCxx" | "nRF52811-QCxx" => (33, 17, 0),
        "nRF52810-QFxx" | "nRF52832-QFxx" => (49, 32, 1),
        "nRF52820-QDxx" | "nRF52833_QDxx" => (41, 18, 0),
        "nRF52833_QIxx" => (74, 42, 8),
        "nRF52840" => (74, 48, 0),
        "nRF5340-QKxx" => {
            assert_eq!(pin("J1").electrical, "power_out");
            (95, 48, 11)
        }
        "nRF9151-LAxx" | "nRF9160-SIxA" => {
            let (gps, sim, first, last) = if name == "nRF9151-LAxx" {
                ("42", "26", 81, 104)
            } else {
                ("67", "45", 104, 127)
            };
            assert_eq!(pin(gps).electrical, "input");
            assert_eq!(pin(sim).electrical, "no_connect");
            for pad in first..=last {
                assert_eq!(pin(&pad.to_string()).electrical, "no_connect");
            }
            if name == "nRF9151-LAxx" {
                (113, 32, 28)
            } else {
                (127, 32, 30)
            }
        }
        _ => panic!("unchecked package {name}"),
    };
    assert_eq!(pins.len(), contacts, "{name}");
    assert_eq!(
        pins.iter()
            .filter(|p| p.name.starts_with("P0.") || p.name.starts_with("P1."))
            .count(),
        gpio,
        "{name}"
    );
    assert_eq!(
        pins.iter()
            .filter(|p| p.electrical == "no_connect" && p.hidden)
            .count(),
        nc,
        "{name}"
    );
}
