use tiara_parts::Component;

#[test]
fn kicad_rf_ic_ports_and_bias_connections_survive_style_changes() -> Result<(), String> {
    super::check_libraries([("RF", 21), ("RF_Amplifier", 9), ("RF_Switch", 16)], check)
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
        _ => check_switch(name, pin),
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
