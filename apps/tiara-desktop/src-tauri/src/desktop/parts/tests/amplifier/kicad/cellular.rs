use tiara_parts::Component;

// Ground and supply groups from the package tables. SARA-U2 pad 33 is
// reserved but must be grounded. Its LENA-R8 counterpart is USB_BOOT.
pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    Some(match name {
        "BC66" => &[&["1", "27", "34", "36", "37", "40", "41"]],
        "BC95" => &[
            &[
                "2", "43", "47", "48", "51", "52", "54", "59", "60", "61", "62", "63", "64", "65",
                "66", "71", "72", "73", "74", "81", "82", "83", "92", "93", "94",
            ],
            &["45", "46"],
        ],
        n if n.starts_with("BG95-") => &[
            &[
                "3", "31", "48", "50", "54", "55", "58", "59", "61", "62", "67", "68", "69", "70",
                "71", "72", "73", "74", "79", "80", "81", "82", "89", "90", "91", "100", "101",
                "102",
            ],
            &["32", "33"],
            &["52", "53"],
        ],
        "M95" => &[&["33", "34"], &["35", "36", "37", "38", "40"]],
        "LENA-R8001" => &[
            &[
                "1", "3", "5", "14", "20", "22", "30", "32", "43", "50", "54", "55", "57", "58",
                "60", "61", "63", "64", "65", "66", "67", "68", "69", "70", "71", "72", "73", "74",
                "75", "76", "77", "78", "79", "80", "81", "82", "83", "84", "85", "86", "87", "88",
                "89", "90", "91", "92", "93", "94", "95", "96",
            ],
            &["51", "52", "53"],
        ],
        n if n.starts_with("SARA-U") => &[
            &[
                "1", "3", "5", "14", "20", "21", "22", "30", "32", "33", "43", "50", "54", "55",
                "57", "58", "59", "60", "61", "63", "64", "65", "66", "67", "68", "69", "70", "71",
                "72", "73", "74", "75", "76", "77", "78", "79", "80", "81", "82", "83", "84", "85",
                "86", "87", "88", "89", "90", "91", "92", "93", "94", "95", "96",
            ],
            &["51", "52", "53"],
        ],
        "UL865" => &[&["32", "33", "35", "36", "46"]],
        "SE150A4" => &[
            &["1", "2"],
            &["145", "146"],
            &[
                "3", "7", "12", "15", "27", "51", "62", "69", "76", "78", "85", "86", "88", "89",
                "120", "122", "130", "132", "135", "140", "143", "144", "147", "148", "149", "150",
                "160", "161", "162", "163", "164", "165", "166", "167", "168", "169", "170", "171",
                "172", "173", "174", "175", "176", "177", "178", "180", "181", "182", "184", "185",
                "186", "188", "189", "192", "193", "198", "200", "201", "208", "209",
            ],
        ],
        _ => return None,
    })
}

pub(super) fn check(component: &Component, name: &str, style: u16) {
    let pad = |number: &str| {
        component
            .pins
            .iter()
            .find(|p| p.number == number && p.style == style)
            .unwrap_or_else(|| panic!("{name} pad {number}"))
    };
    let pin = |n: &str, label: &str, role: &str| {
        let p = pad(n);
        assert!(!p.hidden, "{name} pad {n}");
        assert_eq!(p.name, label, "{name} pad {n}");
        assert_eq!(p.electrical, role, "{name} pad {n}");
        if label.starts_with("~{") {
            assert_eq!(p.shape, "inverted");
        }
    };
    let description = component.field("Description");
    let count = match name {
        "BC66" => {
            pin("7", "~{PWRKEY}", "input");
            pin("10", "SIM_GND", "power_in");
            for n in ["3", "4", "5", "6"] {
                pin(n, "RESERVED", "no_connect");
            }
            pin("47", "~{USB_MODE}", "input");
            pin("49", "VUSB_3V3", "power_in");
            pin("50", "USB_DP", "bidirectional");
            pin("51", "USB_DM", "bidirectional");
            58
        }
        "BC95" => {
            assert!(description.contains("NB-IoT") && !description.contains("GSM"));
            pin("15", "~{RESET}", "input");
            check_bc95_reserved(component, style);
            94
        }
        n if n.starts_with("BG95-") => {
            pin("8", "USB_VBUS", "input");
            pin("15", "~{PWRKEY}", "input");
            pin("17", "~{RESET}", "input");
            assert_eq!(description.contains("NB2"), name != "BG95-M1");
            assert_eq!(
                description.contains("EGPRS"),
                matches!(name, "BG95-M3" | "BG95-M5" | "BG95-M8")
            );
            if name == "BG95-MF" {
                pin("56", "ANT_WIFI", "input");
                assert!(description.contains("Wi-Fi scan"));
            } else {
                assert!(pad("56").hidden);
                assert_eq!(pad("56").electrical, "no_connect");
            }
            102
        }
        "LENA-R8001" => {
            assert!(description.contains("LTE Cat 1bis"));
            pin("33", "USB_BOOT", "input");
            pin("59", "ANT_DET", "input");
            100
        }
        "M95" => {
            pin("16", "SIM2_DATA", "bidirectional");
            pin("31", "SIM_GND", "power_in");
            pin("32", "VRTC", "passive");
            pin("41", "PCM_OUT", "output");
            pin("42", "PCM_IN", "input");
            42
        }
        n if n.starts_with("SARA-U") => {
            assert_eq!(description.contains("GSM"), name != "SARA-U280");
            pin("2", "V_BCKP", "passive");
            pin("15", "~{PWR_ON}", "input");
            pin("36", "I2S_CLK", "bidirectional");
            pin("62", "ANT_DET", "input");
            96
        }
        "SE150A4" => {
            pin("40", "SD_CMD", "bidirectional");
            pin("114", "~{PWRKEY}", "input");
            pin("183", "ADC2", "input");
            pin("195", "LDO16_2V8", "power_out");
            pin("197", "CHG_RED_LED", "open_collector");
            210
        }
        "UL865" => {
            pin("15", "DAC_OUT", "output");
            pin("30", "VRTC", "passive");
            pin("47", "~{RESET}", "input");
            48
        }
        _ => return,
    };
    assert_eq!(
        component.pins.iter().filter(|p| p.style == style).count(),
        count,
        "{name}"
    );
    for n in 1..=count {
        pad(&n.to_string());
    }
}

// Quectel BC95 hardware design v1.3, table 4.
fn check_bc95_reserved(component: &Component, style: u16) {
    for pin in component.pins.iter().filter(|pin| pin.style == style) {
        let n = pin.number.parse::<u16>().unwrap_or_default();
        let reserved = matches!(n,1|3..=14|16|17|22..=25|27|28|31..=33|35..=37|44|49|50|55..=58|67..=70|75..=80|84..=91);
        assert_eq!(pin.electrical == "no_connect", reserved, "BC95 pad {n}");
        assert!(!reserved || pin.hidden);
    }
}
