use super::{Asset, Fixture, Path, Point, check_amplifier_wires, files, placement};

// DS14359 and DS14360, figure 12. The graphics pinout uses K3 for
// digital ground. Keep the regulator, analog and USB returns separate.
const GROUND: &[&str] = &[
    "A1", "A15", "C8", "D11", "D12", "D2", "D5", "D6", "D8", "E1", "E12", "E3", "E4", "F10", "F4",
    "F7", "F8", "F9", "G12", "G6", "G8", "H12", "H13", "H4", "H6", "H7", "H9", "J4", "J6", "J8",
    "K12", "K3", "K6", "K8", "L1", "L3", "M11", "M7", "M9", "N10", "R1", "R15",
];

#[test]
fn kicad_stm32h7_graphics_k3_joins_vss_after_reload() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/MCU_ST_STM32H7.kicad_sym");
    let items = files::load(&path, None)?;
    for name in ["STM32H7R7I8Kx", "STM32H7S7I8Kx"] {
        let item = items.iter().find(|i| i.name == name).ok_or(name)?;
        let Asset::Symbol(component) = &item.asset else {
            return Err(name.into());
        };
        let pins: Vec<_> = component.pins.iter().filter(|p| p.style <= 1).collect();
        assert_eq!(pins.len(), 201, "{name}");
        for p in &pins {
            assert_eq!(
                p.name == "VSS",
                GROUND.contains(&p.number.as_str()),
                "{name} {}",
                p.number
            );
        }
        for (number, signal) in [
            ("G1", "VSSSMPS"),
            ("J10", "VSSUSB"),
            ("L4", "VSSA"),
            ("N3", "VREFM"),
        ] {
            assert!(
                pins.iter().any(|p| p.number == number && p.name == signal),
                "{name} {number}"
            );
        }
        let entry = placement(item, 1, 1)?;
        let mut editor = crate::Editor::default();
        let state = editor.place_model(&entry, Point::new(100, 100))?;
        check_amplifier_wires(&fixture, &mut editor, &state.parts[0], &[GROUND], 0)?;
    }
    Ok(())
}

fn check_part(component: &tiara_parts::Component, name: &str, style: u16) {
    let desc = component.field("Description");
    let family = &name[7..9];
    let rs = matches!(family, "S3" | "S7" | "R3" | "R7");
    let dual = matches!(family, "45" | "47" | "55" | "57");
    assert_eq!(desc.contains("Cortex-M4"), dual, "{name}");
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let has = |label: &str| pins.iter().any(|p| p.name == label);
    assert_eq!(desc.contains("SMPS"), has("VLXSMPS"));
    assert_eq!(desc.contains("1.62 V"), has("PDR_ON") && !rs);
    if rs {
        assert!(desc.contains("VDD 1.71-3.6 V"));
        assert!(desc.contains("2.7 V max with HSLV"));
        assert!(desc.contains("600 MHz"));
    }
    for p in &pins {
        assert_eq!(
            p.name.matches('(').count(),
            p.name.matches(')').count(),
            "{name} {}",
            p.name
        );
        let port = p.name.split_once('(').map_or(p.name.as_str(), |(n, _)| n);
        let event = p
            .functions
            .iter()
            .any(|f| f.name == "EVENTOUT" && f.electrical == "output");
        let digital = matches!(port.as_bytes(), [b'P', b'A'..=b'K', b'0'..=b'9', ..]);
        let separate = port.strip_suffix("_C").is_some_and(has);
        assert_eq!(event, digital && !separate, "{name} {port}");
        match port {
            "VLXSMPS" => assert_eq!(p.electrical, "power_out"),
            "VFBSMPS" => assert_eq!(p.electrical, "input"),
            "NRST" => assert_eq!(p.electrical, "bidirectional"),
            "NC" | "DNC" => assert!(p.hidden && p.electrical == "no_connect"),
            "VREF+" | "VREFP" => assert!(
                p.functions
                    .iter()
                    .any(|f| f.name == "VREFBUF_OUT" && f.electrical == "output")
            ),
            s if s.starts_with("VCAP") || s.ends_with("_C") => assert_eq!(p.electrical, "passive"),
            _ => {}
        }
    }
    if name.ends_with("Vx") {
        assert_eq!(pins.len(), 69);
        assert!(
            pins.iter()
                .any(|p| p.number == "69" && p.name == "VSS" && p.hidden)
        );
    }
    if rs && name.as_bytes()[9] == b'L' {
        // DS14359 and DS14360 distinguish OCTO and HEXA at these coordinates.
        let hexa = name.ends_with("HxH");
        for (ball, oct, hex) in [
            ("M7", "PG6", "VSS"),
            ("M8", "VSS", "VDDXSPI1"),
            ("N8", "PP2", "VSS"),
            ("P11", "PO2", "PP0"),
        ] {
            assert!(
                pins.iter()
                    .any(|p| p.number == ball && p.name == if hexa { hex } else { oct }),
                "{name} {ball}"
            );
        }
    }
}

#[test]
fn kicad_stm32h7_verifies_all_package_and_ground_variants() -> Result<(), String> {
    super::check_libraries([("MCU_ST_STM32H7", 225)], check_part)
}

#[test]
fn kicad_stm32h7_keeps_package_specific_functions_on_reload() -> Result<(), String> {
    super::check_functions(
        "MCU_ST_STM32H7",
        &[
            (
                "STM32H735RGVx",
                &[
                    ("19", "SAI4_SCK_B", "bidirectional"),
                    ("32", "I2C2_SCL", "bidirectional"),
                    ("36", "I2C2_SMBA", "bidirectional"),
                    ("42", "I2C5_SDA", "bidirectional"),
                    ("43", "I2C5_SCL", "bidirectional"),
                    ("44", "I2C5_SMBA", "bidirectional"),
                ],
            ),
            (
                "STM32H743IIKx",
                &[
                    ("E15", "ETH_TX_ER", "output"),
                    ("A14", "DEBUG_JTCK-SWCLK", "input"),
                ],
            ),
            (
                "STM32H7S7I8Kx",
                &[
                    ("D14", "DEBUG_JTMS-SWDIO", "bidirectional"),
                    ("B4", "DEBUG_JTDO-SWO", "output"),
                    ("E14", "USART1_DE", "output"),
                    ("M3", "VREFBUF_OUT", "output"),
                ],
            ),
            (
                "STM32H7A3AGIxQ",
                &[("K2", "ADC2_INP0", "input"), ("H5", "EVENTOUT", "output")],
            ),
            ("STM32H7R7L8Hx", &[("N10", "XSPIM_P1_IO0", "bidirectional")]),
            (
                "STM32H7S7L8HxH",
                &[("P11", "XSPIM_P1_IO0", "bidirectional")],
            ),
        ],
    )
}

// Independent VSS and VSSDSI ball lists from ST's package pin data.
// Flash density does not affect the bond map. The final suffix does.
type Bonds = &'static [&'static [&'static str]];

pub(super) fn ground_bonds(name: &str) -> Bonds {
    let model = &name[7..9];
    let package = name.as_bytes()[9];
    let suffix = name.rsplit_once('_').map_or(&name[11..], |(_, code)| code);
    match (model, package, suffix) {
        ("23" | "30" | "33" | "42" | "43" | "53" | "A3" | "B3", b'V', "Hx") => PADS_H723VEHX,
        ("23" | "30" | "33" | "42" | "43" | "50" | "53" | "A3" | "B0" | "B3", b'V', "Tx") => {
            PADS_H723VETX
        }
        ("23" | "30" | "33", b'Z', "Ix") => PADS_H723ZEIX,
        ("23" | "30" | "33" | "42" | "43" | "50" | "53" | "A3" | "B0" | "B3", b'Z', "Tx") => {
            PADS_H723ZETX
        }
        ("25" | "35", b'A', "Ix") | ("30" | "A3" | "B0" | "B3", b'A', "IxQ") => PADS_H725AEIX,
        ("25" | "35" | "45" | "55", b'I', "Kx") | ("30" | "A3" | "B0" | "B3", b'I', "KxQ") => {
            PADS_H725IEKX
        }
        ("25" | "35" | "45" | "55", b'I', "Tx") | ("30" | "A3" | "B3", b'I', "TxQ") => {
            PADS_H725IETX
        }
        ("25" | "35", b'R', "Vx") => PADS_H725REVX,
        ("25" | "35", b'V', "Hx") | ("A3" | "B3", b'V', "HxQ") => PADS_H725VEHX,
        ("25" | "35", b'V', "Tx") | ("A3" | "B3", b'V', "TxQ") => PADS_H725VETX,
        ("25" | "35", b'V', "Yx") => PADS_H725VGYX,
        ("25" | "35" | "45" | "55", b'Z', "Tx") | ("A3" | "B3", b'Z', "TxQ") => PADS_H725ZETX,
        ("42" | "43" | "53", b'A', "Ix") => PADS_H742AGIX,
        ("42" | "43" | "53", b'B', "Tx") => PADS_H742BGTX,
        ("42" | "43" | "50" | "53" | "A3" | "B3", b'I', "Kx") => PADS_H742IGKX,
        ("42" | "43" | "50" | "53" | "A3" | "B0" | "B3", b'I', "Tx") => PADS_H742IGTX,
        ("42" | "43" | "50" | "53", b'X', "Hx") => PADS_H742XGHX,
        ("45" | "55", b'B', "Tx") => PADS_H745BGTX,
        ("45" | "55", b'X', "Hx") => PADS_H745XGHX,
        ("47" | "57", b'A', "Ix") => PADS_H747AGIX,
        ("47" | "57", b'B', "Tx") => PADS_H747BGTX,
        ("47" | "57", b'I', "Tx") => PADS_H747IGTX,
        ("47" | "57", b'X', "Hx") => PADS_H747XGHX,
        ("47" | "57", b'Z', "Yx") => PADS_H747ZIYX,
        ("A3" | "B3", b'L', "HxQ") => PADS_H7A3LGHXQ,
        ("A3" | "B3", b'N', "Hx") => PADS_H7A3NGHX,
        ("A3" | "B3", b'Q', "YxQ") => PADS_H7A3QIYXQ,
        ("A3" | "B0" | "B3", b'R', "Tx") => PADS_H7A3RGTX,
        ("R3" | "S3", b'A', "Ix") => PADS_H7R3A8IX,
        ("R3" | "S3", b'I', "Kx") => PADS_H7R3I8KX,
        ("R3" | "S3", b'I', "Tx") => PADS_H7R3I8TX,
        ("R3" | "R7" | "S3" | "S7", b'L', "Hx") => PADS_H7R3L8HX,
        ("R3" | "R7" | "S3" | "S7", b'L', "HxH") => PADS_H7R3L8HXH,
        ("R3" | "S3", b'R', "Vx") => PADS_H7R3R8VX,
        ("R3" | "S3", b'V', "Hx") => PADS_H7R3V8HX,
        ("R3" | "S3", b'V', "Tx") => PADS_H7R3V8TX,
        ("R3" | "S3", b'V', "Yx") => PADS_H7R3V8YX,
        ("R3" | "S3", b'Z', "Jx") => PADS_H7R3Z8JX,
        ("R3" | "S3", b'Z', "Tx") => PADS_H7R3Z8TX,
        ("R7" | "S7", b'A', "Ix") => PADS_H7R7A8IX,
        ("R7" | "S7", b'I', "Kx") => PADS_H7R7I8KX,
        ("R7" | "S7", b'I', "Tx") => PADS_H7R7I8TX,
        ("R7" | "S7", b'Z', "Jx") => PADS_H7R7Z8JX,
        _ => panic!("unknown H7 package {name}"),
    }
}

const PADS_H723VEHX: Bonds = &[&["C2", "E4", "E5", "E6", "J1"]];
const PADS_H723VETX: Bonds = &[&["10", "26", "49", "74", "99"]];
const PADS_H723ZEIX: Bonds = &[&["D2", "E6", "E7", "G10", "G4", "G8", "H5", "H6"]];
const PADS_H723ZETX: Bonds = &[&["107", "120", "130", "16", "38", "51", "61", "83", "94"]];
const PADS_H725AEIX: Bonds = &[&[
    "B10", "B3", "B7", "C12", "D2", "G2", "H12", "L12", "M11", "M2", "M4", "M7",
]];
const PADS_H725IEKX: Bonds = &[&[
    "A1", "A15", "C2", "D10", "D6", "E1", "F10", "F12", "F6", "F7", "F8", "F9", "G10", "G6", "G7",
    "G8", "G9", "H10", "H6", "H7", "H8", "H9", "J10", "J14", "J6", "J7", "J8", "J9", "K10", "K12",
    "K2", "K6", "K7", "K8", "K9", "M10", "M6", "R1", "R15",
]];
const PADS_H725IETX: Bonds = &[&[
    "100", "106", "112", "119", "12", "134", "137", "151", "159", "173", "24", "45", "47", "6",
    "64", "70", "81", "83", "93",
]];
const PADS_H725REVX: Bonds = &[&["21", "34", "50", "67", "69", "8"]];
const PADS_H725VEHX: Bonds = &[&["C1", "D5", "E7", "F5"]];
const PADS_H725VETX: Bonds = &[&["21", "29", "45", "58", "73", "98"]];
const PADS_H725VGYX: Bonds = &[&[
    "A10", "AA2", "B1", "B7", "C4", "C6", "F11", "G2", "M11", "P1", "U10", "U2", "V7", "Y5",
]];
const PADS_H725ZETX: Bonds = &[&[
    "104", "118", "12", "128", "141", "18", "33", "41", "55", "6", "69", "80", "89",
]];
const PADS_H742AGIX: Bonds = &[&[
    "B10", "B3", "C12", "D2", "G2", "H12", "L12", "M11", "M2", "M4", "M7",
]];
const PADS_H742BGTX: Bonds = &[&[
    "114", "125", "136", "14", "149", "170", "184", "202", "25", "51", "60", "72", "82", "93",
]];
const PADS_H742IGKX: Bonds = &[&[
    "D5", "D7", "D8", "D9", "F10", "F12", "F2", "F6", "F7", "F8", "F9", "G10", "G12", "G2", "G6",
    "G7", "G8", "G9", "H10", "H12", "H6", "H7", "H8", "H9", "J10", "J6", "J7", "J8", "J9", "K10",
    "K6", "K7", "K8", "K9", "L4", "M8", "M9",
]];
const PADS_H742IGTX: Bonds = &[&[
    "102", "113", "126", "135", "14", "148", "158", "22", "48", "61", "71", "90",
]];
const PADS_H742XGHX: Bonds = &[&[
    "A1", "A17", "B2", "B6", "C10", "C13", "C16", "F1", "F2", "G10", "G11", "G16", "G2", "G7",
    "G8", "G9", "H10", "H11", "H7", "H8", "H9", "J10", "J11", "J16", "J17", "J3", "J7", "J8", "J9",
    "K10", "K11", "K15", "K7", "K8", "K9", "L10", "L11", "L15", "L7", "L8", "L9", "M15", "N16",
    "R4", "R8", "T12", "U1", "U17",
]];
const PADS_H745BGTX: Bonds = &[&[
    "109", "113", "120", "126", "132", "139", "153", "16", "160", "178", "186", "200", "207", "28",
    "50", "55", "6", "73", "79", "90", "99",
]];
const PADS_H745XGHX: Bonds = &[&[
    "A1", "A17", "B2", "B6", "C10", "C13", "C16", "G10", "G11", "G16", "G7", "G8", "G9", "H10",
    "H11", "H7", "H8", "H9", "J10", "J11", "J16", "J17", "J3", "J7", "J8", "J9", "K10", "K11",
    "K15", "K7", "K8", "K9", "L10", "L11", "L15", "L7", "L8", "L9", "M15", "N16", "R4", "R8",
    "T12", "U1", "U17",
]];
const PADS_H747AGIX: Bonds = &[
    &[
        "A1", "A12", "A7", "B4", "B9", "C12", "D1", "E13", "H2", "L13", "M6", "M9", "N1",
    ],
    &["G12", "G13", "H11", "J11", "K11"],
];
const PADS_H747BGTX: Bonds = &[
    &[
        "109", "113", "118", "132", "139", "153", "16", "160", "178", "186", "200", "207", "28",
        "50", "55", "6", "73", "79", "90", "99",
    ],
    &["123", "129"],
];
const PADS_H747IGTX: Bonds = &[
    &[
        "100", "112", "119", "12", "134", "137", "151", "159", "173", "24", "45", "47", "6", "64",
        "70", "81", "83", "93",
    ],
    &["105", "109"],
];
const PADS_H747XGHX: Bonds = &[
    &[
        "A1", "A17", "B2", "B6", "C10", "C13", "C16", "G10", "G11", "G16", "G7", "G8", "G9", "H10",
        "H11", "H7", "H8", "H9", "J10", "J11", "J16", "J17", "J3", "J7", "J8", "J9", "K10", "K11",
        "K7", "K8", "K9", "L10", "L11", "L7", "L8", "L9", "N16", "R4", "R8", "T12", "U1", "U17",
    ],
    &["K15", "L15", "M15"],
];
const PADS_H747ZIYX: Bonds = &[&[
    "A1", "B6", "B9", "C10", "C4", "D11", "F3", "G12", "L1", "L11", "L5", "L7", "L9", "M1", "M13",
]];
const PADS_H7A3LGHXQ: Bonds = &[&[
    "A1", "A15", "D14", "E1", "F10", "F6", "F8", "G8", "H10", "H6", "H7", "H8", "H9", "J8", "K10",
    "K6", "K8", "M1", "R1", "R15",
]];
const PADS_H7A3NGHX: Bonds = &[&[
    "F10", "F2", "F6", "F7", "F8", "F9", "G10", "G6", "H10", "H6", "J10", "J6", "K10", "K6", "K7",
    "K8", "K9", "L5", "L6",
]];
const PADS_H7A3QIYXQ: Bonds = &[&[
    "A1", "A5", "B10", "B2", "B7", "C12", "F11", "G2", "H9", "K4", "K6", "L12", "L9",
]];
const PADS_H7A3RGTX: Bonds = &[&["18", "31", "47", "63"]];
const PADS_H7R3A8IX: Bonds = &[&[
    "B9", "C4", "C6", "C9", "D11", "F11", "F3", "F7", "G6", "G7", "G8", "H11", "H7", "J2", "K11",
    "L10", "L6", "L8",
]];
const PADS_H7R3I8KX: Bonds = &[&[
    "A1", "A15", "D11", "D2", "D5", "D6", "D8", "E1", "E12", "E3", "E4", "F10", "F4", "F7", "F8",
    "F9", "G12", "G6", "G8", "H10", "H12", "H13", "H4", "H6", "H7", "H9", "J10", "J4", "J6", "J8",
    "K12", "K3", "K6", "K8", "L1", "L3", "M11", "M7", "M9", "N10", "R1", "R15",
]];
const PADS_H7R3I8TX: Bonds = &[&[
    "108", "11", "118", "132", "167", "26", "40", "52", "6", "60", "64", "68", "74", "80", "88",
    "98",
]];
const PADS_H7R3L8HX: Bonds = &[&[
    "A1", "A11", "A15", "A8", "D3", "D6", "E3", "E9", "F15", "F6", "G10", "G12", "G8", "H11", "H7",
    "H8", "H9", "J1", "J10", "J12", "J15", "J8", "K7", "K9", "L11", "L6", "M15", "M8", "M9", "P9",
    "R1", "R12", "R15", "R6",
]];
const PADS_H7R3L8HXH: Bonds = &[&[
    "A1", "A11", "A15", "A8", "D3", "D6", "E3", "E9", "F15", "F6", "G10", "G12", "G8", "H11", "H7",
    "H8", "H9", "J1", "J10", "J12", "J15", "J8", "K7", "K9", "L11", "L6", "M15", "M7", "M9", "N8",
    "R1", "R12", "R15", "R6", "R9",
]];
const PADS_H7R3R8VX: Bonds = &[&["27", "32", "41", "52", "64", "69", "8"]];
const PADS_H7R3V8HX: Bonds = &[&["C1", "C5", "C7", "E4", "F6", "F8", "H4", "H6"]];
const PADS_H7R3V8TX: Bonds = &[&["20", "31", "35", "41", "47", "57", "68", "8", "95"]];
const PADS_H7R3V8YX: Bonds = &[&["B9", "C2", "E10", "R4", "T1", "T7", "V9"]];
const PADS_H7R3Z8JX: Bonds = &[&[
    "A1", "A12", "C9", "D2", "D5", "D7", "E7", "F5", "G1", "G8", "H4", "H7", "K10", "K6", "K8",
    "M1", "M12",
]];
const PADS_H7R3Z8TX: Bonds = &[&[
    "107", "132", "138", "16", "30", "42", "46", "50", "56", "62", "70", "8", "80", "89", "99",
]];
const PADS_H7R7A8IX: Bonds = &[&[
    "C4", "C6", "C9", "D11", "F11", "F3", "F7", "G6", "G7", "G8", "H11", "H7", "J2", "K11", "L10",
    "L6", "L8",
]];
const PADS_H7R7I8KX: Bonds = &[GROUND];
const PADS_H7R7I8TX: Bonds = &[&[
    "104", "11", "126", "140", "167", "26", "40", "52", "6", "60", "64", "68", "74", "80", "90",
    "94", "98",
]];
const PADS_H7R7Z8JX: Bonds = &[&[
    "A1", "A12", "C7", "D2", "E4", "E8", "F10", "F5", "G1", "G5", "G8", "H10", "H7", "J5", "K6",
    "K8", "M1", "M12",
]];
