use tiara_parts::Component;

const LIB: &str = "Video";

pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    Some(match name {
        "AD9984AKST" => &[
            &["1", "5", "9", "13"],
            &[
                "3", "7", "11", "15", "27", "39", "40", "53", "65", "75", "77", "80",
            ],
            &["26", "38", "52", "64"],
            &["74", "76", "79"],
        ],
        "HD63484P" => &[&["14", "49"], &["16", "51"]],
        "ADV7280xCP" => &[&["1", "4", "33"]],
        "ADV7390BCPZ" | "ADV7391BCPZ" => &[&["5", "28"], &["6", "29"], &["18", "33"]],
        "TFP410PAP" => &[
            &["1", "12", "33"],
            &["16", "48", "64"],
            &["20", "26", "32"],
            &["23", "29"],
        ],
        _ => return None,
    })
}

#[test]
fn kicad_video_preserves_pad_maps_in_both_styles() -> Result<(), String> {
    super::check_libraries([(LIB, 32)], check)
}

#[test]
fn kicad_video_selects_sync_readback_reference_and_bus_modes() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            ("AD725", &[("16", "~{CSYNC}", "input")]),
            ("AD9708AR", &[("17", "REFOUT", "output")]),
            ("AD9708AR", &[("17", "REFIN", "input")]),
            (
                "AD9891",
                &[
                    ("F2", "SDO", "output"),
                    ("A1", "VD_IN", "input"),
                    ("K7", "V5", "output"),
                ],
            ),
            (
                "AD9895",
                &[
                    ("F2", "SDO", "output"),
                    ("B1", "HD_OUT", "output"),
                    ("J8", "V8", "output"),
                ],
            ),
            (
                "AD9984AKST",
                &[("22", "A0", "input"), ("72", "COAST", "input")],
            ),
            ("HD63484P", &[("7", "~{DONE_OD}", "open_collector")]),
            ("HD63484_PLCC", &[("8", "~{DONE_OD}", "open_collector")]),
            (
                "TFP410PAP",
                &[
                    ("6", "A3", "input"),
                    ("7", "A2", "input"),
                    ("8", "A1", "input"),
                    ("9", "HTPLG", "input"),
                    ("11", "PO1", "open_collector"),
                    ("14", "SDA", "bidirectional"),
                    ("15", "SCL", "input"),
                ],
            ),
        ],
    )
}

// The same grid positions carry different bits on the two CCD processors.
fn check_ccd(component: &Component, name: &str, style: u16) {
    let count = if name == "AD9891" { 10 } else { 12 };
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    assert_eq!(pins.len(), 64);
    for (index, n) in [
        "K1", "K2", "J1", "J2", "H1", "H2", "G1", "G2", "F1", "F2", "E1", "E2",
    ]
    .into_iter()
    .enumerate()
    {
        let p = pins
            .iter()
            .find(|p| p.number == n)
            .unwrap_or_else(|| panic!("{name} {n}"));
        if index < count {
            let suffix = if n == "F2" { "/SDO" } else { "" };
            assert_eq!(p.name, format!("D{}{suffix}", count - index - 1));
            assert_eq!(p.electrical, "output");
        } else {
            assert!(p.hidden && p.electrical == "no_connect");
        }
    }
}

fn check(component: &Component, name: &str, style: u16) {
    let pad = |number: &str| {
        component
            .pins
            .iter()
            .find(|p| p.number == number && p.style == style)
            .unwrap_or_else(|| panic!("{name} pad {number}"))
    };
    let check_pin = |n: &str, label: &str, role: &str| {
        let p = pad(n);
        assert_eq!(p.name, label, "{name} pad {n}");
        assert_eq!(p.electrical, role, "{name} pad {n}");
    };

    let nc = |numbers: &[&str]| {
        for n in numbers {
            check_pin(n, "NC", "no_connect");
            assert!(pad(n).hidden);
        }
    };
    match name {
        "AD725" => check_pin("12", "YTRAP", "passive"),
        "AD9708AR" => {
            nc(&["9", "10", "11", "12", "13", "14", "25"]);
            check_pin("17", "REFIO", "bidirectional");
        }
        "AD9891" | "AD9895" => {
            check_ccd(component, name, style);
            check_pin("A8", "CCDIN", "input");
        }
        "AD9984AKST" => check_pin("22", "VSOUT/A0", "bidirectional"),
        "ADA4430-1YKSZ" | "ADA4430-1WYRTZ" => check_pin("5", "~{DIS}", "input"),
        "ADV7280xCP" => {
            for (n, label) in [
                ("17", "AIN1"),
                ("18", "AIN2"),
                ("22", "AIN3"),
                ("23", "AIN4"),
            ] {
                check_pin(n, label, "input");
            }
            check_pin("14", "XTALP", "output");
            check_pin("15", "XTALN", "input");
        }
        "ADV7390BCPZ" | "ADV7391BCPZ" => check_pin("25", "SFL", "bidirectional"),
        "AV9173" => {
            check_pin("6", "CLK1", "tri_state");
            check_pin("8", "CLK2", "tri_state");
        }
        "CX7930" => nc(&["11", "13", "17", "18"]),
        "CXA1145P" => check_pin("6", "XOIN", "input"),
        "CXD3400N" => check_pin("18", "VL", "power_in"),
        "HD63484P" | "HD63484_PLCC" => {
            let [dma, ack, irq] = if name == "HD63484P" {
                ["8", "10", "11"]
            } else {
                ["9", "11", "12"]
            };
            check_pin(dma, "~{DREQ}", "output");
            check_pin(ack, "~{DTACK}", "tri_state");
            check_pin(irq, "~{IRQ}", "open_collector");
        }
        "ICX415AQ" => nc(&["1", "2", "6", "8", "11", "18", "19", "22"]),
        "ISL59885" => check_pin("5", "~{HD}", "output"),
        "LM1881" => check_pin("7", "OEOUT", "output"),
        "MAX310" => check_pin("16", "GND", "power_in"),
        "MAX311" => check_pin("16", "OUTA", "passive"),
        "MB88303P" => {
            for (n, label) in [("2", "DO0"), ("3", "DO1"), ("4", "DO2")] {
                check_pin(n, label, "open_collector");
                assert!(!pad(n).hidden);
            }
        }
        "SAA7182" => {
            nc(&["2", "23", "40", "43", "46", "56", "59", "62", "65", "66"]);
            check_pin("37", "RTCI", "input");
            assert!(!pad("37").hidden);
            check_pin("48", "LLC", "bidirectional");
        }
        "TDA2593" => check_pin("5", "DECOUP", "passive"),
        "TDA7260" => check_pin("9", "VREG10", "power_out"),
        "TDA8501" => check_pin("4", "H/2", "bidirectional"),
        "TDA8702" | "TDA8702T" => check_pin("15", "~{VOUT}", "output"),
        "TDA8772" => check_pin("12", "~{BLANK}", "input"),
        "TEA2014" => nc(&["4"]),
        "TEA5115" => check_pin("4", "GOUT", "output"),
        "TFP410PAP" => {
            check_pin("11", "MSEN/PO1", "open_collector");
            check_pin("34", "RSV_GND", "input");
            check_pin("49", "NC", "passive");
            assert!(!pad("49").hidden);
            check_pin("65", "GND", "power_in");
        }
        _ => panic!("unreviewed video symbol {name}"),
    }
}
