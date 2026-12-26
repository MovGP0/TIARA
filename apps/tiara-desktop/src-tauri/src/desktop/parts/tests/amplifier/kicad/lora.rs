use tiara_parts::Component;

pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    Some(match name {
        "Ai-Thinker-Ra-01" => &[&["2", "9", "16"]],
        "Ai-Thinker-Ra-02" => &[&["1", "2", "9", "16"]],
        "CMWX1ZZABZ-078" | "CMWX1ZZABZ-091" => &[&[
            "3", "7", "25", "27", "44", "49", "50", "51", "52", "53", "54", "55", "56", "57",
        ]],
        "HT-CT62" => &[&["2", "13", "21"]],
        "RAK4200" => &[&["11", "13", "14", "19"]],
        n if n.starts_with("RAK3172-") => &[&["11", "17", "18", "23", "28"]],
        n if n.starts_with("RAK811-") => &[&["1", "12", "21", "28", "29", "30", "31", "32", "34"]],
        // HopeRF labels pad 16 NC but instructs the designer to ground it.
        "RFM69W" | "RFM69HW" => &[&["9", "11", "16"]],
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
    let desc = component.field("Description");
    match name {
        "Ai-Thinker-Ra-01" | "Ai-Thinker-Ra-02" => {
            assert_eq!(
                pad("1").name,
                if name.ends_with('1') { "ANT" } else { "GND" }
            );
            assert_eq!(pad("4").shape, "inverted");
            assert_eq!(pad("13").electrical, "tri_state");
        }
        "CMWX1ZZABZ-078" | "CMWX1ZZABZ-091" => {
            assert_eq!(pad("9").name, "DBG_SX1276_DIO3");
            assert_eq!(pad("30").name, "DBG_CRF2");
            assert_eq!(pad("31").electrical, "no_connect");
            assert_eq!(desc.contains("STM32L082"), name.ends_with("078"));
        }
        "HT-CT62" => {
            assert_eq!(pad("3").name, "GPIO7/LoRa_MOSI");
            assert_eq!(pad("4").name, "GPIO6/LoRa_MISO");
            assert_eq!(pad("22").electrical, "passive");
        }
        "MM002" => assert_eq!(pad("5").electrical, "no_connect"),
        "RAK4200" => {
            for n in ["15", "16", "17"] {
                assert_eq!(pad(n).electrical, "no_connect");
                assert!(!pad(n).hidden);
            }
        }
        n if n.starts_with("RAK3172-") => {
            assert_eq!(pad("1").electrical, "input");
            assert_eq!(pad("2").electrical, "output");
            assert_eq!(pad("22").shape, "inverted");
        }
        n if n.starts_with("RAK811-") => {
            let lf = n.starts_with("RAK811-LF");
            assert_eq!(
                pad("18").name,
                if lf { "PB6/I2C1_SCL" } else { "PB8/I2C1_SCL" }
            );
            assert_eq!(pad("15").name, if lf { "PA3/ADC" } else { "PB3" });
            assert_eq!(pad("27").electrical, "input");
        }
        "RFM69HW" | "RFM69W" => {
            assert_eq!(pad("1").shape, "line");
            assert_eq!(pad("10").electrical, "passive");
            assert_eq!(pad("13").electrical, "tri_state");
            assert_eq!(pad("15").shape, "inverted");
            assert_eq!(pad("16").name, "GND");
        }
        "RFM69HCW" => {
            assert_eq!(pad("6").shape, "line");
            assert_eq!(pad("6").name, "RESET");
            assert!(!desc.contains("LoRa"));
        }
        n if n.starts_with("RFM9") => {
            assert_eq!(pad("2").electrical, "tri_state");
            assert_eq!(pad("5").shape, "inverted");
            assert_eq!(pad("6").shape, "inverted");
            assert_eq!(desc.contains("SF6-SF9"), n.starts_with("RFM97"));
            assert!(desc.contains(&n[7..10]));
            assert_eq!(component.field("Footprint"), "RF_Module:HOPERF_RFM9XW_SMD");
        }
        "iM880A" | "iM880B" => {
            assert_eq!(pad("12").name.contains("ADC_IN20"), name.ends_with('B'));
            assert_eq!(pad("26").name, "P16/BOOT0");
        }
        _ => (),
    }
}

#[test]
fn kicad_radio_options_keep_adc_pads_and_exclude_connector_rf_wiring() -> Result<(), String> {
    super::check_rf_functions(&[
        (
            "HT-CT62",
            &[("10", "ADC1_CH0", "input"), ("8", "ADC1_CH2", "input")],
        ),
        ("RAK3172-xx-8-SM-xI", &[("12", "NC/IPEX", "no_connect")]),
        ("RAK4200", &[("12", "NC/IPEX", "no_connect")]),
        ("RAK811-HF-EU868", &[("33", "NC/IPEX", "no_connect")]),
        ("RAK811-LF-CN470", &[("33", "NC/IPEX", "no_connect")]),
    ])
}
