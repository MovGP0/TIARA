use super::packages::{PinCheck, check_packages};

// AD8015 p3, AD8021 Rev F Table 5, ADL5303 Rev D Table 3 and
// HMC799LP3E p6. The ADL5303 board connects EP_VSUM to the guard.
#[test]
fn adi_amplifier_packages_keep_optical_inputs_guards_and_logic_references() -> Result<(), String> {
    check_packages(
        &[
            ("AD8015", "2 4 5 6 7 8", "1 3"),
            ("AD8021AR AD8021ARM", "3 2 6 1 4 5 7 8", ""),
            (
                "ADL5303ACP",
                "3 2,4 17 1 5 6 7 8 9 10 11 12 13 14,15 16",
                "",
            ),
            ("HMC799LP3E", "3 10 2 4 1,12,14 17", "5 6 7 8 9 11 13 15 16"),
        ],
        optical_pins,
    )
}

fn optical_pins(name: &str) -> &'static [PinCheck] {
    match name {
        "AD8015" => &[
            ("2", "IIN", "input"),
            ("4", "VBYP", "passive"),
            ("6", "OUT-", "output"),
            ("7", "OUT+", "output"),
        ],
        "AD8021AR" | "AD8021ARM" => &[
            ("1", "LOGIC_REF", "input"),
            ("5", "C_{COMP}", "passive"),
            ("6", "OUT", "tri_state"),
            ("8", "~{DISABLE}", "input"),
        ],
        "ADL5303ACP" => &[
            ("1", "NC", "passive"),
            ("2", "VSUM", "output"),
            ("3", "INPT", "input"),
            ("4", "VSUM", "passive"),
            ("5", "VPDB", "output"),
            ("9", "BFIN", "input"),
            ("13", "BFNG", "input"),
            ("16", "PWDN", "input"),
            ("17", "EP_VSUM", "passive"),
        ],
        "HMC799LP3E" => &[
            ("1", "VCC", "power_in"),
            ("2", "CFILT", "passive"),
            ("3", "RFIN", "input"),
            ("4", "CEXT", "passive"),
            ("10", "RFOUT", "output"),
            ("17", "GND", "power_in"),
        ],
        _ => panic!("Missing optical amplifier checks for {name}"),
    }
}

// ADI ADA4530-1 Rev D Fig. 98, ADA4622-4 Rev G Table 10 and
// ADA4691-2/4 Rev E p7. Shared shutdown signals occur on one unit.
#[test]
fn adi_amplifier_packages_keep_guard_and_shutdown_connections() -> Result<(), String> {
    check_packages(
        &[
            ("ADA4530-1", "1 8 6 2,7 3 4 5", ""),
            (
                "ADA4622-4xCP",
                "2 1 15|4 5 6|9 8 7|11 12 14|3,17 10",
                "13 16",
            ),
            ("ADA4691-2ACBZ", "C3 B3 A3 B2|C1 B1 A1|A2 C2", ""),
            ("ADA4691-2ACPZ", "2 1 10 4|6 7 8 5|9 3", ""),
            (
                "ADA4691-4ACPZ",
                "1 16 15 6|3 4 5|10 9 8 7|12 13 14|2 11,17",
                "",
            ),
        ],
        |name| match name {
            "ADA4530-1" => &[
                ("2", "GRD", "output"),
                ("7", "GRD", "bidirectional"),
                ("3", "IC", "passive"),
                ("6", "", "output"),
            ],
            "ADA4622-4xCP" => &[
                ("3", "V+", "power_in"),
                ("17", "V+", "passive"),
                ("13", "NIC", "free"),
                ("16", "NIC", "free"),
            ],
            "ADA4691-2ACBZ" => &[
                ("B2", "~{SD_A/B}", "input"),
                ("A1", "", "tri_state"),
                ("A3", "", "tri_state"),
            ],
            "ADA4691-2ACPZ" => &[
                ("4", "~{SD_A}", "input"),
                ("5", "~{SD_B}", "input"),
                ("10", "", "tri_state"),
                ("8", "", "tri_state"),
            ],
            "ADA4691-4ACPZ" => &[
                ("6", "~{SD_A/B}", "input"),
                ("7", "~{SD_C/D}", "input"),
                ("15", "", "tri_state"),
                ("5", "", "tri_state"),
                ("8", "", "tri_state"),
                ("14", "", "tri_state"),
                ("11", "V-", "power_in"),
                ("17", "V-", "passive"),
            ],
            _ => &[],
        },
    )
}

// Pin tables in ADI ADA4817 Rev I pp8–9, ADA4807 Rev B p11,
// ADA4898 Rev F p7, ADA4841 Rev G p1 and ADA4870 RR-20-1 Rev 0 p7.
// For the 20-lead ADA4870, pad 8 is the feedback takeoff. Route the
// load from the four output pins on the opposite side of the package.
#[test]
fn adi_amplifier_packages_keep_feedback_controls_and_pad_groups() -> Result<(), String> {
    check_packages(
        &[
            ("ADA4817-1ACP", "3 4 7,2 1 5 8 9", "6"),
            ("ADA4817-1ARD", "2 3 6,1 8 4 7 9", "5"),
            (
                "ADA4817-2ACP",
                "1 2 13,16 15 12 14 17|9 10 5,8 7 4 6",
                "3 11",
            ),
            ("ADA4807-2ACP", "2 3 1 5|8 7 9 6|4 10 11", ""),
            ("ADA4898-1YRDZ", "2 3 6 4 7 8 9", "1 5"),
            ("ADA4841-1YRJ", "4 3 1 5 2 6", ""),
            (
                "ADA4870ARRZ",
                "6 7 14,8,15,16,17 2 3 4 1,18,19,20 10,11,12,13 21",
                "5 9",
            ),
        ],
        special_pins,
    )
}

fn special_pins(name: &str) -> &'static [PinCheck] {
    match name {
        "ADA4817-1ACP" => &[
            ("1", "~{PD}", "input"),
            ("2", "FB", "bidirectional"),
            ("6", "NIC", "no_connect"),
            ("9", "EP", "passive"),
        ],
        "ADA4817-1ARD" => &[
            ("8", "~{PD}", "input"),
            ("1", "FB", "bidirectional"),
            ("5", "NIC", "no_connect"),
            ("9", "EP", "passive"),
        ],
        "ADA4817-2ACP" => &[
            ("15", "~{PD}", "input"),
            ("7", "~{PD}", "input"),
            ("16", "FB", "bidirectional"),
            ("8", "FB", "bidirectional"),
            ("17", "EP", "passive"),
        ],
        "ADA4807-2ACP" => &[
            ("5", "~{DISABLE1}", "input"),
            ("6", "~{DISABLE2}", "input"),
            ("11", "EPAD", "passive"),
        ],
        "ADA4898-1YRDZ" => &[
            ("1", "NC", "no_connect"),
            ("5", "NC", "no_connect"),
            ("8", "~{PD}", "input"),
            ("9", "EP", "passive"),
        ],
        "ADA4841-1YRJ" => &[("1", "", "output"), ("5", "~{PD}", "input")],
        "ADA4870ARRZ" => &[
            ("2", "TFL", "output"),
            ("3", "~{SD}", "input"),
            ("4", "~{ON}", "input"),
            ("8", "FB", "bidirectional"),
            ("14", "OUT", "output"),
            ("21", "PAD", "passive"),
        ],
        _ => panic!("Missing pin checks for {name}"),
    }
}

#[test]
fn adi_amplifier_packages_distinguish_rd_8_4_from_other_exposed_pads() -> Result<(), String> {
    use super::{Asset, Path, files};
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Amplifier_Operational.kicad_sym");
    let items = files::load(&path, None)?;
    for (name, package, land) in [
        ("ADA4817-1ARD", "RD-8-4", ""),
        ("ADA4898-1YRDZ", "RD-8-4", ""),
        ("ADA4807-2ACP", "LFCSP-10", "LFCSP-WD-10-1EP"),
        ("ADA4870ARRZ", "RR-20-1", "HSOP-20-1EP"),
    ] {
        let item = items.iter().find(|it| it.name == name).ok_or(name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        let field = |key: &str| {
            symbol
                .fields
                .iter()
                .find(|f| f.name == key)
                .map(|f| f.value.as_str())
                .ok_or(name)
        };
        assert!(field("Description")?.contains(package), "{name}");
        let fp = field("Footprint")?;
        if land.is_empty() {
            assert!(fp.is_empty(), "{name}");
        } else {
            assert!(fp.contains(land), "{name}");
        }
    }
    Ok(())
}
