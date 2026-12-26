use tiara_parts::Component;

#[test]
fn kicad_rf_ic_ports_and_bias_connections_survive_style_changes() -> Result<(), String> {
    super::check_libraries([("RF", 66), ("RF_Amplifier", 78), ("RF_Switch", 31)], check)
}

// Groups follow the manufacturer reference circuits. The GaN devices and
// HMC849A also ground unbonded leads in their characterized layouts.
pub(super) fn connected_pads(name: &str) -> &'static [&'static [&'static str]] {
    match name {
        "AD8302xRU" => &[&["1", "7"]],
        "ADL5904" => &[&["5", "7"], &["11", "17"]],
        "CC1190" => &[&["1", "3", "9", "12", "17"]],
        "CC2500" => &[&["9", "11", "14", "15"], &["16", "19", "21"]],
        "HMC394LP4" => &[&[
            "6", "9", "10", "11", "12", "15", "18", "19", "20", "21", "22", "25",
        ]],
        "HMC431" => &[&["15", "25"]],
        "HMC1099PM5E" | "HMC8500PM5E" => &[
            &["4", "5"],
            &["20", "21"],
            &["1", "8", "9", "16", "17", "24", "25", "32", "33"],
            &[
                "2", "3", "6", "7", "10", "11", "12", "13", "14", "15", "18", "19", "22", "23",
                "26", "27", "28", "29", "30", "31",
            ],
        ],
        "ADG901BCPZ" => &[&["3", "5", "6", "7", "9"]],
        "ADG901BRMZ" | "ADG902BRMZ" => &[&["3", "5", "6", "7"]],
        "ADG918BCPZ" | "ADG919BCPZ" => &[&["3", "6", "7", "9"]],
        "ADG918BRM" | "ADG919BRMZ" => &[&["3", "6", "7"]],
        "HMC7992" => &[&["2", "3", "5", "10", "11", "13", "14", "16", "17"]],
        "HMC849A" => &[
            &["4", "6", "7", "8", "13", "14", "15", "16"],
            &["10", "11", "17"],
        ],
        "0900PC15J0013" => &[&["5", "6", "8", "9", "10"]],
        "DC4759J5020AHF-1" | "DC4759J5020AHF-2" => &[&["3", "4"]],
        "AX5043" => &[&["2", "6", "29"]],
        "DW1000" => &[&["32", "43"]],
        "MRF89XA" => &[&["1", "2", "8", "9", "12", "24", "25", "30", "32", "33"]],
        "Si4460" | "Si4461" | "Si4463" | "Si4464" => &[&["18", "21"]],
        "SX1231IMLTRT" => &[&["14", "20", "22", "25"]],
        "SX1261IMLTRT" | "SX1262IMLTRT" => &[&["2", "5", "8", "20", "25"]],
        "SX1272" | "SX1273" => &[&["16", "22", "26", "29"]],
        "SX1276" | "SX1277" | "SX1279" => &[&["15", "23", "26", "29"]],
        "SX1278" => &[&["15", "21", "22", "23", "26", "29"]],
        "MICRF220AYQS" => &[&["2", "4"]],
        "MAAVSS0004" => &[&["2", "3", "4", "5", "6", "7", "9", "10", "11", "12", "13"]],
        "PD4859J5050S2HF" => &[&["1", "3", "5"]],
        "SE5004L" => &[&["2", "4", "11", "12", "14", "15", "16", "17", "21"]],
        "MASWSS0178" => &[&["4", "6", "7", "9"]],
        "SKY13380-350LF" => &[&["1", "5", "7", "9", "10", "12", "14", "17"]],
        "SKY13575-639LF" => &[&["1", "3", "4", "6", "11", "13", "15"]],
        "CMX901" => &[
            &[
                "2", "4", "6", "7", "9", "10", "11", "12", "13", "15", "21", "22", "23", "25",
                "27", "29",
            ],
            &["3", "5"],
            &["16", "17", "18", "19", "20"],
        ],
        "SGL0622Z" => &[&["2", "9"]],
        "SKY65404" => &[&["2", "5"]],
        n if n.starts_with("BGA28") => &[&["2", "5"]],
        "TA0232A" | "STA0232A" => &[&["3", "4", "7", "8"]],
        "TA0970B" | "STA1090EC" | "B3715" => &[&["1", "3", "4", "6"]],
        _ => super::minicircuits::connected_pads(name),
    }
}

fn check(component: &Component, name: &str, style: u16) {
    let count = |expected| {
        assert_eq!(
            component
                .pins
                .iter()
                .filter(|pin| pin.style == style)
                .count(),
            expected,
            "{name}"
        );
    };
    let pin = |n: &str, label: &str, kind: &str| {
        let p = component
            .pins
            .iter()
            .find(|p| p.number == n && p.style == style)
            .unwrap_or_else(|| panic!("{name} pad {n}"));
        assert_eq!(p.name, label, "{name} pad {n}");
        assert_eq!(p.electrical, kind, "{name} pad {n}");
        if kind == "no_connect" {
            assert!(p.hidden);
        }
    };
    match name {
        "AD8302xRU" => {
            count(14);
            assert_eq!(
                component.field("Footprint"),
                "Package_SO:TSSOP-14_4.4x5mm_P0.65mm"
            );
            pin("1", "COMM", "power_in");
            pin("7", "COMM", "passive");
            pin("14", "MFLT", "passive");
        }
        "ADL5904" => {
            for n in ["2", "6", "8"] {
                pin(n, "DNC", "no_connect");
            }
            pin("3", "VCAL", "output");
        }
        "CC1000" => {
            pin("3", "RF_IN", "input");
            pin("4", "RF_OUT", "output");
            pin("12", "CHP_OUT/LOCK", "output");
        }
        "CC1200" => {
            count(33);
            pin("16", "NC", "no_connect");
            pin("17", "PA", "output");
            pin("26", "DCPL_PFD_CHP", "power_out");
        }
        "CC2500" => {
            pin("2", "SO(GDO1)", "tri_state");
            pin("5", "DCOUPL", "power_out");
            pin("18", "DGUARD", "power_in");
        }
        "HMC394LP4" => {
            pin("14", "IN", "input");
            pin("16", "OUT", "output");
        }
        "HMC431" => {
            count(25);
            for n in (1..=14).chain([17, 18, 19, 21, 23, 24]) {
                pin(&n.to_string(), "NC", "no_connect");
            }
        }
        "LTC5507ES6" => pin("5", "PCAP", "passive"),
        "AD8313xRM" => assert!(component.field("Description").contains("70 dB")),
        "ADL5541" | "ADL5542" => {
            count(5);
            pin("2", "GND", "power_in");
            pin("8", "RFOUT", "output");
        }
        "CC1190" => {
            count(17);
            pin("4", "TR_SW", "passive");
            pin("17", "GND", "passive");
        }
        "HMC1099PM5E" | "HMC8500PM5E" => {
            pin("2", "NIC", "passive");
            pin("4", "RFIN/VGG", "input");
            pin("20", "RFOUT/VDD", "output");
            pin("33", "GND", "passive");
        }
        "MAX2679" | "MAX2679B" => pin("A2", "RFOUT/SHDNB", "bidirectional"),
        "TRF37A73" => {
            pin("5", "PWDN", "input");
            for n in ["3", "4", "6", "8"] {
                pin(n, "NC", "passive");
            }
        }
        _ => check_front_end(component, name, style, pin),
    }
}

fn check_switch(name: &str, pin: impl Fn(&str, &str, &str)) {
    match name {
        "ADG901BCPZ" | "ADG901BRMZ" | "ADG902BRMZ" => {
            pin("4", "RF1", "passive");
            pin("8", "RF2", "passive");
        }
        "ADG918BCPZ" | "ADG919BCPZ" | "ADG918BRM" | "ADG919BRMZ" => {
            pin("4", "RFC", "passive");
            pin("5", "RF2", "passive");
            pin("8", "RF1", "passive");
        }
        "HMC7992" => {
            pin("7", "B", "input");
            pin("8", "A", "input");
            pin("15", "RFC", "passive");
        }
        "HMC849A" => {
            pin("4", "NC", "passive");
            pin("5", "EN", "input");
            pin("10", "GND", "power_in");
        }
        _ => (),
    }
}

fn check_front_end(component: &Component, name: &str, style: u16, pin: impl Fn(&str, &str, &str)) {
    let passive = |n: &str, label: &str| pin(n, label, "passive");
    match name {
        "0900PC15J0013" => {
            passive("3", "TRX");
            passive("7", "ANT");
        }
        "DC4759J5020AHF-1" => {
            passive("6", "IN");
            passive("5", "CPL");
            passive("2", "ISO");
            passive("1", "DIR");
        }
        "DC4759J5020AHF-2" => {
            passive("1", "IN");
            passive("2", "CPL");
            passive("5", "ISO");
            passive("6", "DIR");
        }
        "PD4859J5050S2HF" => {
            passive("2", "IN");
            passive("4", "OUT1");
            passive("6", "OUT2");
        }
        "MAADSS0008" => pin("5", "V2", "input"),
        "MAAVSS0004" => {
            pin("1", "VC", "input");
            passive("14", "RF1");
        }
        "SE5004L" => {
            pin("1", "NU", "no_connect");
            pin("2", "GND", "power_in");
            pin("10", "DET", "output");
        }
        "CMX901" => {
            pin("16", "RFOUT", "output");
            passive("20", "RFOUT");
            pin("24", "VGS3", "input");
        }
        "MMZ09332BT1" => {
            pin("8", "VCC2/RFOUT", "output");
            for n in ["7", "9"] {
                passive(n, "VCC2/RFOUT");
            }
        }
        "QPL9547" => {
            pin("6", "SHDN", "input");
            pin("9", "GND", "power_in");
            for n in ["3", "4", "5", "8"] {
                passive(n, "NC");
            }
        }
        "SGL0622Z" => {
            pin("1", "RFOUT/VD", "output");
            for n in ["3", "5", "6", "7", "8"] {
                pin(n, "NC", "no_connect");
            }
        }
        "SKY65404" => pin("1", "V_ENABLE", "input"),
        "SKY13380-350LF" => {
            pin("16", "NC", "no_connect");
            passive("17", "GND");
            passive("11", "ANT");
        }
        "SKY13575-639LF" => {
            passive("15", "GND");
            passive("2", "RFC");
        }
        n if n.starts_with("PAT1220-C-") => {
            passive("1", "RF1");
            passive("2", "RF2");
            passive("3", "GND");
        }
        n if n.starts_with("BGA28") => {
            pin("1", "VCC", "power_in");
            pin("2", "GND2", "power_in");
            pin("3", "RF_OUT", "output");
            pin("4", "GND1", "power_in");
            passive("5", "GND2");
            pin("6", "RF_IN", "input");
            if matches!(n, "BGA2870" | "BGA2874") {
                assert!(component.field("Description").contains("DC to 750 MHz"));
            }
        }
        "MC12080" | "MC12093D" => check_prescaler(component, name, style, pin),
        _ => check_radio(component, name, style, pin),
    }
    check_route(component, name, style);
}

fn check_radio(component: &Component, name: &str, style: u16, pin: impl Fn(&str, &str, &str)) {
    match name {
        "MICRF112YMM" => {
            pin("5", "XTAL_MOD", "open_collector");
            pin("7", "EN", "input");
            pin("9", "PAOUT", "output");
        }
        "MICRF220AYQS" => {
            pin("2", "GNDRF", "power_in");
            pin("4", "GNDRF", "passive");
            pin("8", "SHDN", "input");
            pin("12", "CTH", "passive");
            pin("13", "CAGC", "passive");
            pin("15", "NC", "no_connect");
        }
        "SPF5189Z" | "ADL5610" => check_gain_block(component, pin),
        n if ["GALI-", "GVA-", "PGA-", "PHA-"]
            .iter()
            .any(|prefix| n.starts_with(prefix)) =>
        {
            check_gain_block(component, pin);
            let description = component.field("Description");
            assert!(description.contains(if n.ends_with("-75") {
                "75 Ohm"
            } else {
                "50 Ohm"
            }));
            if n == "GALI-29" {
                assert!(description.contains("14.7 dB typical at 2 GHz"));
            }
        }
        _ => check_transceiver(component, name, style, pin),
    }
}

fn check_transceiver(
    component: &Component,
    name: &str,
    style: u16,
    pin: impl Fn(&str, &str, &str),
) {
    let inverted = |number: &str| {
        let pad = component
            .pins
            .iter()
            .find(|p| p.number == number && p.style == style)
            .unwrap_or_else(|| panic!("{name} pad {number}"));
        assert_eq!(pad.shape, "inverted", "{name} pad {number}");
    };
    let description = component.field("Description");
    match name {
        "AX5043" => {
            pin("1", "VDD_ANA", "power_out");
            pin("7", "VDD_ANA", "power_out");
            inverted("14");
            pin("16", "MISO", "tri_state");
        }
        "DW1000" => {
            pin("20", "VDDREG", "power_out");
            pin("44", "VDDDIG", "passive");
            inverted("24");
            inverted("27");
            pin("40", "SPIMISO", "tri_state");
        }
        "F113" | "F115" | "F117" => {
            pin("1", "PAOUT", "output");
            assert!(description.contains("2.0 to 3.6 V"));
        }
        "MRF89XA" => {
            pin("13", "RST/TEST8", "bidirectional");
            pin("16", "SDO", "tri_state");
            pin("32", "GND", "passive");
        }
        "NRF24L01" | "nRF24L01P" => {
            inverted("2");
            inverted("6");
            pin("5", "MISO", "tri_state");
            pin("11", "VDD_PA", "power_out");
            pin("19", "DVDD", "power_out");
            pin("21", "EP", "no_connect");
        }
        "NRF24L01_Breakout" => {
            inverted("4");
            inverted("8");
            pin("7", "MISO", "tri_state");
        }
        "Si4012-C1001xT" => {
            pin("6", "LED", "output");
            inverted("7");
            pin("9", "SCL", "open_collector");
            pin("10", "SDA", "open_collector");
        }
        "Si4460" | "Si4461" | "Si4463" | "Si4464" => {
            pin("4", "TX", "open_collector");
            pin("7", "TXRAMP", "output");
            inverted("11");
            inverted("15");
        }
        n if n.starts_with("SX12") => check_semtech(name, description, inverted, pin),
        _ => check_switch(name, pin),
    }
}

fn check_semtech(
    name: &str,
    description: &str,
    inverted: impl Fn(&str),
    pin: impl Fn(&str, &str, &str),
) {
    match name {
        "SX1231IMLTRT" => {
            pin("6", "RESET", "bidirectional");
            pin("19", "RXTX", "output");
        }
        "SX1261IMLTRT" | "SX1262IMLTRT" => {
            pin("1", "VDD_IN", "power_in");
            pin("7", "VREG", "power_out");
            inverted("15");
            assert!(description.contains(if name == "SX1261IMLTRT" {
                "VDD_IN to VREG"
            } else {
                "VDD_IN to VBAT"
            }));
        }
        "SX1272" | "SX1273" => {
            pin("6", "RESET", "bidirectional");
            inverted("20");
            pin("21", "RF_MOD", "no_connect");
        }
        "SX1276" | "SX1277" | "SX1278" | "SX1279" => {
            inverted("7");
            inverted("19");
            if name == "SX1278" {
                pin("21", "GND", "passive");
                pin("22", "GND", "passive");
            } else {
                pin("21", "RFI_HF", "input");
                pin("22", "RFO_HF", "output");
            }
            if name == "SX1277" {
                assert!(description.contains("137 to 1020 MHz, SF6 to SF9"));
            }
        }
        _ => panic!("missing Semtech checks for {name}"),
    }
}

// The SOT-89 tab and center lead share pad 2. Bias reaches pad 3 through
// the output network in the manufacturer's reference circuit.
fn check_gain_block(component: &Component, pin: impl Fn(&str, &str, &str)) {
    assert_eq!(component.field("Footprint"), "Package_TO_SOT_SMD:SOT-89-3");
    pin("1", "RF_IN", "input");
    pin("2", "GND", "power_in");
    pin("3", "RF_OUT/BIAS", "output");
}

// The bits follow controls from top to bottom. Sorting the annotations
// by height catches inherited symbols that select the opposite RF throw.
fn check_route(component: &Component, name: &str, style: u16) {
    use tiara_parts::drawing::Geometry;
    let expected: &[&str] = match name {
        "MASWSS0143" | "MASWSS0179" => {
            assert_eq!(component.field("Footprint"), "Package_TO_SOT_SMD:SOT-23-6");
            &["10", "01"]
        }
        "MASWSS0176" => {
            assert_eq!(component.field("Footprint"), "Package_TO_SOT_SMD:SOT-23-6");
            &["01", "10"]
        }
        "MASW-007221" | "MASWSS0192" | "MASWSS0178" | "AS179-92LF" => &["10", "01"],
        "MASWSS0115" | "MASWSS0136" | "MASWSS0151" | "MASWSS0166" | "SKY13351-378LF" => {
            &["01", "10"]
        }
        "BGS12WN6E6327" => &["1", "0"],
        "SKY13380-350LF" | "SKY13575-639LF" => &["00", "01", "10", "11"],
        _ => return,
    };
    let mut codes = component
        .artwork
        .graphics
        .iter()
        .filter(|g| g.style == style)
        .filter_map(|g| match &g.geometry {
            Geometry::Text { label } if expected.contains(&label.value.as_str()) => {
                Some((label.at[1], label.value.as_str()))
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    codes.sort_unstable_by_key(|item| std::cmp::Reverse(item.0));
    assert_eq!(
        codes.into_iter().map(|(_, code)| code).collect::<Vec<_>>(),
        expected,
        "{name} style {style}"
    );
}

// Each open switch doubles the minimum ratio, regardless of switch order.
// SB is a separate active-low control on the MC12093D.
fn check_prescaler(component: &Component, name: &str, style: u16, pin: impl Fn(&str, &str, &str)) {
    use tiara_parts::drawing::Geometry;
    pin("1", "IN+", "input");
    pin("8", "IN-", "input");
    pin("4", "OUT", "output");
    let (minimum, switches) = if name == "MC12080" {
        pin("3", "SW1", "input");
        pin("6", "SW2", "input");
        pin("7", "SW3", "input");
        (10, 3)
    } else {
        pin("6", "SW1", "input");
        pin("3", "SW2", "input");
        assert!(component.pins.iter().any(|p| p.style == style
            && p.number == "7"
            && p.shape == "inverted"
            && p.electrical == "input"));
        (2, 2)
    };
    if style == 2 {
        let find = |text: &str| {
            component
                .artwork
                .graphics
                .iter()
                .find_map(|g| match &g.geometry {
                    Geometry::Text { label } if g.style == style && label.value == text => {
                        Some(label.at)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("{name} missing {text}"))
        };
        let heading = find("OPEN");
        for open in 0..=switches {
            let code = find(&open.to_string());
            let value = find(&format!("÷{}", minimum << open));
            assert_eq!(heading[0], code[0]);
            assert!(code[0] < value[0] && code[1] == value[1], "{name} {open}");
        }
    }
}
