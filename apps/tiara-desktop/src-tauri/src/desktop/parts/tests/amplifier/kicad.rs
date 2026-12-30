use super::super::super::configured_placement;
mod adi_mcu;
mod altera;
mod analog;
mod at89;
mod at90;
mod avr_dx;
mod cellular;
mod coldfire;
mod connectors;
mod cpld;
mod current_amplifiers;
mod current_sensors;
mod cypress;
mod discrete_transistors;
mod display_control;
mod drivers;
mod energy;
mod esp;
mod espressif_mcu;
mod ethernet;
mod graphic_displays;
mod hc11;
mod hc12;
mod intel;
mod jumper;
mod lora;
mod lpc11;
mod lpc122x;
mod lpc8xx;
mod lpc_large;
mod magnetic;
mod minicircuits;
mod modules;
mod motion;
mod motor;
mod motorola;
mod nordic;
mod nxp_mcu;
mod optical;
mod parallax_puya;
mod pic10;
mod pic12;
mod pic24;
mod pic32;
mod potentiometers;
mod power_modules;
mod powerpc;
mod pressure;
mod proximity;
mod radio;
mod rf_ic;
mod rp;
mod sama;
mod samd;
mod same;
mod saml;
mod samv;
mod sensors;
mod sifive;
mod silabs;
mod stc;
mod stm32c0;
mod stm32f0;
mod stm32f1;
mod stm32f2;
mod stm32f3;
mod stm32f4;
mod stm32f7;
mod stm32g0;
mod stm32g4;
mod stm32h7;
mod stm32hu;
mod stm32l0;
mod stm32l1;
mod stm32l5;
mod stm32mp1;
mod stm32u0;
mod stm32wb;
mod stm32wl;
mod stm8;
mod switched_capacitors;
mod temperature;
mod thyristors;
mod ti_mcu;
mod touch;
mod transceivers;
mod transistors;
mod video;
mod wch;
mod wireless;
mod wireless_mcu;
mod xilinx;

use super::{Asset, Fixture, Path, Point, check_amplifier_wires, files, library_symbol, placement};

type Case = (
    &'static str,
    &'static [(&'static str, &'static str, &'static str)],
);

#[test]
fn kicad_rf_modules_preserve_header_and_ground_wiring() -> Result<(), String> {
    check_libraries([("RF_Module", 85)], |component, name, style| {
        esp::check(component, name, style);
        lora::check(component, name, style);
        transceivers::check(component, name, style);
    })
}

#[test]
fn kicad_amplifiers_keep_wiring_and_package_pins_in_both_styles() -> Result<(), String> {
    check_libraries(
        [
            ("Amplifier_Buffer", 12),
            ("Amplifier_Difference", 18),
            ("Amplifier_Instrumentation", 42),
        ],
        check_package,
    )
}

#[test]
fn kicad_isolators_current_references_and_video_keep_wiring_in_both_styles() -> Result<(), String> {
    check_libraries(
        [
            ("Isolator_Analog", 18),
            ("Reference_Current", 12),
            ("Amplifier_Video", 3),
        ],
        check_package,
    )
}

fn check_libraries<const N: usize>(
    libraries: [(&str, usize); N],
    check: fn(&tiara_parts::Component, &str, u16),
) -> Result<(), String> {
    let fixture = Fixture::new()?;
    for (lib, minimum) in libraries {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../../libraries/kicad/{lib}.kicad_sym"));
        let mut reviewed = 0;
        for item in files::load(&path, None)? {
            let Asset::Symbol(component) = &item.asset else {
                continue;
            };
            if !component
                .body_styles
                .iter()
                .any(|label| label == "IEC 60617")
            {
                continue;
            }
            let name = item.name.as_str();
            assert_eq!(component.body_styles, ["Standard", "IEC 60617"], "{name}");
            let units = match name {
                _ if lib == "Transistor_FET" && discrete_transistors::is_dual_fet(name) => 2,
                _ if lib == "Transistor_BJT" && discrete_transistors::is_dual(name) => 2,
                "HD44780UxxxFS" => 12,
                "ATSAMA5D21" => 10,
                "FU540-C000" | "SAMA7D65-4HB" => 6,
                "SE150A4" | "MPC8641D" => 7,
                "MCP4431-xxxx-ST" | "MCP4441-xxxx-ST" | "MCP4451-xxxx-ST" | "MCP4461-xxxx-ST" => 5,
                "AD8213" | "LAN7500-ABJZ" | "LAN9512" | "LAN9512i" | "LAN9513" | "LAN9513i"
                | "LAN9514" | "LAN9514i" => 2,
                _ if name.starts_with("EPM1270") || name.starts_with("EPM2210") => 2,
                "INA2180AxxDSG" | "INA2180AxxDGK" => 3,
                _ if name.starts_with("INA4180") => 5,
                "320S14-U" | "ADA4940-2" | "AD813" | "HV5622PG" => 4,
                "AD8231" | "REF200AU" => 3,
                "ADA4938-1" | "ADA4940-1xCP" | "THS4551xRGT" | "PCA8886" => 2,
                _ => 1,
            };
            assert_eq!(
                component.pins.iter().map(|p| p.unit).max(),
                Some(units),
                "{name}"
            );
            for style in [1, 2] {
                check(component, name, style);
            }
            for unit in 1..=units {
                let mut endpoints = None;
                for style in [1, 2] {
                    let entry = placement(&item, unit, style)?;
                    check_placement_pads(lib, name, unit, &entry.pins);
                    let mut editor = crate::Editor::default();
                    let state = editor.place_model(&entry, Point::new(100, 100))?;
                    let part = &state.parts[0];
                    let body = library_symbol::embedded(part).ok_or("lost library drawing")?;
                    assert_eq!(body.style, style, "{name}");
                    let places: std::collections::BTreeMap<_, _> = part
                        .pin_places()
                        .into_iter()
                        .map(|(n, at)| (n.to_owned(), at))
                        .collect();
                    assert_eq!(
                        &places,
                        endpoints.get_or_insert_with(|| places.clone()),
                        "{name} unit {unit}"
                    );
                    check_amplifier_wires(
                        &fixture,
                        &mut editor,
                        part,
                        connected_pads(name, unit),
                        // Count wired contacts that the fitted variant must leave open.
                        reserved_pads(name, unit),
                    )?;
                }
            }
            reviewed += 1;
        }
        assert!(reviewed >= minimum, "{lib}");
    }
    Ok(())
}

fn check_placement_pads(lib: &str, name: &str, unit: u16, pads: &[String]) {
    if lib == "Interface_Ethernet" && name.starts_with("LAN951") {
        ethernet::check_hub_placement(name, unit, pads);
    }
    if name == "I386EX_PQFP" {
        assert_eq!(pads.len(), 131);
        assert!(!pads.iter().any(|pad| pad == "103"));
    }
    if name == "8087" {
        assert_eq!(pads.len(), 36);
        assert!(
            pads.iter()
                .all(|n| !matches!(n.as_str(), "17" | "18" | "29" | "30"))
        );
    }
    if lib == "CPLD_Altera" {
        altera::check_placement(name, pads);
    }
    if lib == "CPLD_Xilinx" {
        xilinx::check_placement(name, pads);
    }
    if matches!(name, "DP83848C" | "DP83848I") {
        for n in 8..=12 {
            assert_eq!(pads.contains(&n.to_string()), name == "DP83848I");
        }
    }
    if name == "MMC2114CFCPU" {
        assert!(!pads.iter().any(|pad| pad == "59"));
    }
    if name == "NHS3100" {
        assert!(!pads.iter().any(|pad| pad == "10"));
    }
    if name == "TMS320LF2406" {
        assert!(!pads.iter().any(|pad| matches!(pad.as_str(), "42" | "44")));
    }
    if name == "CH32V30xVxTx" {
        assert!(!pads.iter().any(|pad| pad == "73"));
    }
    if name.starts_with("STM8L151") {
        assert!(!pads.iter().any(|pad| pad == "13"), "{name}");
    }
    if name == "REF200AU" {
        assert!(pads.iter().any(|pad| pad == "6"), "unit {unit} lost SUB");
    }
}

// The pad groups come from the individual package drawings. The LM6321N
// plastic DIP and LM6321H metal can have different supply and signal pads.
fn connected_pads(name: &str, unit: u16) -> &'static [&'static [&'static str]] {
    if matches!(
        name,
        "CY7C68013A-56LTX" | "CY7C68013A-56PVX" | "CY7C68014A-56LTX" | "CY7C68014A-56PVX"
    ) {
        return cypress::fx2lp_stacks(name);
    }
    match name {
        "W5100" | "W5500" | "W5100S-L" | "W5100S-Q" | "W6100-L" | "W6100-Q" => {
            return ethernet::wiznet::connected_pads(name);
        }
        _ if discrete_transistors::has_dual_drains(name) => {
            return if unit == 1 {
                &[&["7", "8"]]
            } else {
                &[&["5", "6"]]
            };
        }
        _ if discrete_transistors::is_powerpak(name) => return &[&["2", "3", "4"]],
        _ if discrete_transistors::is_avalanche(name) => return &[&["1", "2", "3"]],
        "320S14-U" => return &[&["4", "11"]],
        "EA_DOGL128X-6" | "EA_DOGM128X-6" => return &[&["26", "33"]],
        "OLED-128O064D" => return &[&["1", "30"]],
        _ if intel::is_embedded(name) => return &[&["26", "60"]],
        "8088" | "8088_Min_Mode" | "8088_Max_Mode" => return &[&["1", "20"]],
        "RTL8211EG-VB-CG" => return &[&["2", "4", "63", "65"]],
        "VSC8541XMV-0x" => return &[&["17", "34"], &["22", "28", "39", "44"]],
        "WGI210AT" => return &[&["10", "27", "41", "64"]],
        "LAN7500-ABJZ" if unit == 1 => {
            return &[
                &["7", "19", "24", "37"],
                &["8", "11", "20", "23", "30", "36"],
                &["45", "48", "53", "56"],
            ];
        }
        "LAN9303" | "LAN9303i" => {
            return &[
                &["9", "15", "23", "30", "32"],
                &["10", "31"],
                &["44", "47"],
                &["52", "55"],
            ];
        }
        _ if name.starts_with("LAN951") && unit == 1 => {
            return &[
                &["5", "10", "49", "51", "54", "57", "64"],
                &["19", "27", "33", "39", "46"],
                &["15", "38"],
            ];
        }
        "ENC28J60x-ML" => return &[&["26", "29"]],
        "ENC424J600-ML" | "ENC424J600-PT" => return &[&["19", "22"], &["33", "42"]],
        "KSZ8081MLX" => return &[&["1", "2", "3", "13", "17", "24", "30", "37"]],
        "KSZ9563RNX" | "KSZ9893RNX" => return &[&["59", "65"]],
        "KSZ8081RNA" | "KSZ8081RND" => return &[&["22", "25"]],
        "DP83825I" => return &[&["9", "21", "25"]],
        "DP83848C" | "DP83848I" => return &[&["15", "19"], &["35", "47"], &["32", "48"]],
        "NHS3100" => return &[&["8", "17", "18", "21", "22", "23", "24", "25"]],
        "MSP432E401Y" => return &[&["17", "48", "55", "58", "80", "114"]],
        "MSPM0C110xSDSG" => return &[&["3", "9"]],
        "MSPM0C110xSRUK" => return &[&["5", "21"]],
        "R7FS12878xA01CFL" => return &[&["6", "31"]],
        _ => {}
    }
    if name.starts_with("CH32") || name == "CH592F" {
        return wch::supplies(name);
    }
    if matches!(name, "FE310-G000" | "FE310-G002") {
        return &[&["6", "30", "46"], &["11", "32", "47"]];
    }
    if name == "FU540-C000" && unit == 6 {
        return sifive::SUPPLIES;
    }
    if let Some(pads) = silabs::package_bonds(name) {
        return pads;
    }
    if name.starts_with("STM8L152") {
        return &[&["10", "30", "56"]];
    }
    if name.starts_with("STM32H7") {
        return stm32h7::ground_bonds(name);
    }
    if name.starts_with("STM32MP1") {
        return stm32mp1::ground_bonds(name);
    }
    if name.starts_with("STM32WL") && name.ends_with("Ix") {
        return &[&["B7", "D9", "E3", "G5"], &["G6", "G7", "G8", "H6"]];
    }
    if name.starts_with("STM32F2") {
        return stm32f2::ground_bonds(name);
    }
    if name.starts_with("STM32L5") {
        return stm32l5::ground_bonds(name);
    }
    if name.starts_with("STM32U0") {
        return stm32u0::ground_bonds(name);
    }
    if name.starts_with("STM32C0") {
        return stm32c0::ground_bonds(name);
    }
    package_bonds(name, unit)
}

fn package_bonds(name: &str, unit: u16) -> &'static [&'static [&'static str]] {
    match (name, unit) {
        ("LPC433xxET100", 1) => lpc_large::LPC433X_POWER_STACKS,
        ("DA14691" | "DA14695", 1) => &[
            &["A6", "A7", "A9", "A10", "B7", "D9", "D10"],
            &["F4", "G3", "G4"],
            &["F5", "G5"],
            &["J3", "K9", "K10"],
        ],
        ("ATSAMA5D21" | "SAMA7D65-4HB", _) => sama::bonds(name, unit),
        ("AT89x51xxA", 1) => &[&["16", "17"]],
        ("BM78SPPS5MC2" | "BM78SPPS5NC2", 1) => &[&["1", "2", "3", "31", "32", "33"]],
        ("Microchip_BM83", 1) => &[&["16", "50", "56", "57"]],
        ("L70-R" | "SIM28ML", 1) => &[&["1", "10", "12"]],
        ("L80-R", 1) => &[&["3", "12"]],
        ("RXM-GPS-RM" | "RXM-GPS-FM", 1) => &[&["18", "20", "21", "22"]],
        ("SIM7020E" | "SIM7020C" | "SIM800C", 1) => &[
            &["8", "13", "19", "21", "27", "30", "31", "33", "36", "37"],
            &["34", "35"],
        ],
        ("SIM900", 1) => &[
            &[
                "17", "18", "29", "39", "45", "46", "53", "54", "58", "59", "61", "62", "63", "64",
                "65",
            ],
            &["55", "56", "57"],
        ],
        ("MCS3142", 1) => &[&["1", "8"], &["7", "11", "20"]],
        ("Si4730-D60-GU" | "Si4731-D60-GU" | "Si4734-D60-GU" | "Si4735-D60-GU", 1) => {
            &[&["10", "13"], &["11", "14"]]
        }
        ("USR-C322", 1) => &[&["1", "11", "12", "17", "28", "29", "44"]],
        ("AT86RF233-Z", 1) => &[
            &["3", "6", "27", "30", "31", "32"],
            &["7", "12", "16", "18", "21"],
            &["13", "14"],
        ],
        ("TWE-L-DP-W" | "MW-R-DP-W", 1) => &[&["1", "14"]],
        ("TWE-L-WX" | "MW-R-WX", 1) => &[&["20", "28", "30", "31", "32"]],
        ("AD831AP", 1) => &[&["4", "13"]],
        ("ADE-6" | "ADEX-10", 1) => &[&["1", "4", "5"]],
        ("ADL5801", 1) => &[
            &["1", "2", "5", "6", "8", "12", "14", "17", "19", "23", "25"],
            &["7", "24"],
        ],
        ("ADL5802", 1) => &[
            &["1", "2", "5", "8", "11", "14", "17", "18", "21", "25"],
            &["6", "13", "24"],
        ],
        ("HMC213A" | "HMC213B", 1) => &[&["1", "3", "6", "8"]],
        ("PN5321A3HN_C1xx", 1) => &[&["11", "41"]],
        ("PN5120A0HN1", 1) => &[&["10", "14"]],
        ("DRV2510-Q1", 1) => &[&["1", "9", "16", "17"]],
        ("MAX1968xUI" | "MAX1969xUI", 1) => &[
            &["2", "29"],
            &["5", "7", "22", "24"],
            &["6", "8", "10"],
            &["9", "11"],
            &["18", "20"],
            &["19", "21", "23"],
        ],
        ("MAX4820xUP" | "MAX4821xUP", 1) => &[&["9", "12", "18", "21"]],
        ("SCD40-D-R2" | "SCD41-D-R2", 1) => &[&["6", "20", "21"], &["7", "19"]],
        ("AFBR-1624Z" | "AFBR-2624Z" | "BUF802", 1) => &[&["5", "8"]],
        ("MQ-6", 1) => &[&["1", "3"], &["4", "6"]],
        ("3SP-H2S-50_110-304", 1) => &[&["1", "10"]],
        ("IM73A135V01" | "ENS210" | "SHTC1" | "SHTC3", 1) => &[&["4", "5"]],
        ("MP45DT02", 1) => &[&["1", "3"]],
        ("SPM0687LR5H-1", 1) => &[&["2", "3", "4"]],
        ("TMF8820" | "TMF8821" | "TMF8828", 1) => &[&["1", "7", "12"], &["2", "8", "11"]],
        ("VL53L0CXV0DH1" | "VL53L1CXV0FY1", 1) => &[&["3", "4", "6", "12"]],
        (
            "SHT30-DIS" | "SHT31-DIS" | "SHT35-DIS" | "SHT30A-DIS" | "SHT31A-DIS" | "SHT35A-DIS",
            1,
        ) => &[&["8", "9"]],
        ("BSP76" | "NCV8402xST" | "BTS4140N", 1) => &[&["2", "4"]],
        ("LM334M", 1) => &[&["2", "3", "6", "7"]],
        ("LT3092xDD", 1) => &[&["1", "2", "9"], &["7", "8"]],
        ("LT3092xTS8", 1) => &[&["2", "3", "4"], &["7", "8"]],
        ("AMC1351DWV" | "BSP75N" | "MCP4251-xxxx-ML", 1) => &[&["3", "4"]],
        ("LM6321N", 1) => &[&["1", "4", "5", "8"]],
        ("LM6321M", 1) => &[&["1", "2", "3", "6", "7", "8", "9", "13", "14"]],
        ("AD8264", 1) => &[&["12", "39", "41"], &["16", "35"], &["17", "34"]],
        ("AD8475ACPZ", 1) => &[
            &["1", "16"],
            &["4", "5"],
            &["6", "7", "8"],
            &["13", "14", "15"],
        ],
        ("ADA4938-1" | "ADA4940-1xCP" | "THS4551xRGT", 2) => {
            &[&["5", "6", "7", "8"], &["13", "14", "15", "16"]]
        }
        ("ADA4940-2", 3) => &[&["3", "4"], &["21", "22"]],
        ("ADA4940-2", 4) => &[&["9", "10"], &["15", "16"]],
        ("INA327" | "INA821xDRG", 1) => &[&["5", "9"]],
        ("SE150A4", 2) => &[&["141", "142"]],
        ("LDC1312" | "LDC1612", 1) => &[&["8", "13"]],
        ("LDC1314" | "LDC1614", 1) => &[&["8", "17"]],
        (_, 1) => library_bonds(name),
        _ => &[],
    }
}

fn library_bonds(name: &str) -> &'static [&'static [&'static str]] {
    discrete_transistors::bonds(name)
        .or_else(|| esp::bonds(name))
        .or_else(|| espressif_mcu::bonds(name))
        .or_else(|| energy::bonds(name))
        .or_else(|| magnetic::bonds(name))
        .or_else(|| optical::bonds(name))
        .or_else(|| video::bonds(name))
        .or_else(|| thyristors::bonds(name))
        .or_else(|| switched_capacitors::bonds(name))
        .or_else(|| current_sensors::bonds(name))
        .or_else(|| current_amplifiers::bonds(name))
        .or_else(|| temperature::bonds(name))
        .or_else(|| motion::bonds(name))
        .or_else(|| cpld::bonds(name))
        .or_else(|| display_control::bonds(name))
        .or_else(|| xilinx::bonds(name))
        .or_else(|| motorola::bonds(name))
        .or_else(|| at90::bonds(name))
        .or_else(|| pic24::bonds(name))
        .or_else(|| pic32::bonds(name))
        .or_else(|| adi_mcu::bonds(name))
        .or_else(|| nordic::bonds(name))
        .or_else(|| stm32f0::bonds(name))
        .or_else(|| stm32f1::bonds(name))
        .or_else(|| stm32f3::bonds(name))
        .or_else(|| stm32l1::bonds(name))
        .or_else(|| stm32l0::bonds(name))
        .or_else(|| stm32f7::bonds(name))
        .or_else(|| stm32f4::bonds(name))
        .or_else(|| stm32g4::bonds(name))
        .or_else(|| stm32hu::bonds(name))
        .or_else(|| stm32wb::bonds(name))
        .or_else(|| rp::bonds(name))
        .or_else(|| samd::bonds(name))
        .or_else(|| same::bonds(name))
        .or_else(|| saml::bonds(name))
        .or_else(|| samv::bonds(name))
        .or_else(|| avr_dx::bonds(name))
        .or_else(|| power_modules::bonds(name))
        .or_else(|| pressure::bonds(name))
        .or_else(|| touch::bonds(name))
        .or_else(|| lora::bonds(name))
        .or_else(|| transceivers::bonds(name))
        .or_else(|| cellular::bonds(name))
        .or_else(|| modules::gnss_bonds(name))
        .unwrap_or_else(|| rf_ic::connected_pads(name))
}

fn check_package(component: &tiara_parts::Component, name: &str, style: u16) {
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let check = |number: &str, label: &str, role: &str| {
        let p = pins
            .iter()
            .find(|p| p.number == number)
            .unwrap_or_else(|| panic!("{name} pad {number}"));
        assert_eq!(p.name, label, "{name} pad {number}");
        assert_eq!(p.electrical, role, "{name} pad {number}");
    };
    for p in &pins {
        if p.electrical == "no_connect" {
            assert!(p.hidden && p.name == "NC", "{name} pad {}", p.number);
        }
    }
    match name {
        "LM6321N" => {
            check("2", "IN", "input");
            check("3", "NC", "no_connect");
            check("4", "V-", "power_in");
            check("6", "V+", "power_in");
            check("7", "OUT", "output");
        }
        "LM6321H" | "LH0002H" => {
            check("8", "IN", "input");
            check("4", "OUT", "output");
        }
        "BUF634AxDDA" | "BUF634AxDRB" => {
            check("9", "EP/V-", "power_in");
            assert!(component.field("Datasheet").ends_with("/buf634a.pdf"));
        }
        "BUF802" => {
            check("6", "AUX_BIAS", "power_in");
            check("17", "EP", "passive");
        }
        "AD8264" => {
            check("18", "OFS4", "input");
            check("1", "IPN1", "input");
            check("41", "COMM", "passive");
        }
        "AD8475ACPZ" => {
            check("9", "VOCM", "input");
            check("10", "+OUT", "output");
            check("11", "-OUT", "output");
        }
        "ADA4940-2" => {
            check("3", "VS1+", "power_in");
            check("15", "VS2-", "power_in");
            check("23", "-FB1", "output");
            check("8", "+FB2", "output");
        }
        "ADA4938-1" | "ADA4940-1xCP" | "THS4551xRGT" => {
            check("1", "-FB", "output");
            check("4", "+FB", "output");
            check("10", "+OUT", "output");
            check("11", "-OUT", "output");
        }
        "AD8230" => check("7", "RG", "input"),
        "AD8231" => {
            check("8", "OUTB", "output");
            check("10", "OUTA", "output");
            check("13", "~{CS}", "input");
        }
        "INA327" => {
            check("5", "V+", "passive");
            check("9", "V+", "power_in");
            check("6", "EN", "input");
        }
        "LTC1100xSW" => {
            check("3", "G=10", "passive");
            check("14", "G=10", "passive");
        }
        _ if name.starts_with("AD623") => {
            check("1", "-RG", "passive");
            check("8", "+RG", "passive");
            check("5", "REF", "input");
        }
        _ if name.starts_with("AD842")
            || name.starts_with("INA82")
            || name.starts_with("INA849") =>
        {
            check("2", "RG", "passive");
            check("3", "RG", "passive");
            check("6", "REF", "input");
            check("7", "OUT", "output");
        }
        _ => check_isolation_reference_video(component, name, check),
    }
}

fn check_isolation_reference_video(
    component: &tiara_parts::Component,
    name: &str,
    check: impl Fn(&str, &str, &str),
) {
    match name {
        "LM334M" => {
            check("1", "R", "passive");
            check("4", "V+", "passive");
            for n in ["5", "8"] {
                check(n, "NC", "no_connect");
            }
        }
        "LM334SM" => {
            check("1", "V-", "passive");
            check("2", "R", "passive");
            check("3", "V+", "passive");
            for n in ["4", "5", "6", "7", "8"] {
                check(n, "NC", "no_connect");
            }
        }
        "LT3092xDD" => check("9", "OUT", "passive"),
        "PSSI2021SAY" => check("2", "IOUT", "output"),
        "REF200AU" => {
            check("4", "OUT", "output");
            check("5", "IN", "input");
            check("6", "SUB", "passive");
        }
        "AD813" => {
            check("1", "~{DISABLE1}", "input");
            check("7", "OUT1", "tri_state");
            check("14", "OUT2", "tri_state");
            check("8", "OUT3", "tri_state");
        }
        "MAX453" => check("7", "-IN", "input"),
        "THS7374" => {
            check("6", "DISABLE", "input");
            check("9", "BYPASS", "input");
        }
        "ACPL-C870" | "ACPL-C87A" | "ACPL-C87B" => check("3", "SHDN", "input"),
        "ACPL-C790" | "ACPL-C79A" | "ACPL-C79B" => check("3", "VIN-", "input"),
        "ISO224xDWV" => {
            check("1", "VCAP", "passive");
            assert!(component.field("Description").contains("1/3 V/V"));
        }
        "AMC3330" => check("14", "~{DIAG}", "open_collector"),
        "LOC112" | "LOC112P" | "LOC112S" => {
            for (n, label) in [("3", "C1"), ("4", "E1"), ("5", "E2"), ("6", "C2")] {
                check(n, label, "passive");
            }
        }
        "IL300" => {
            for (n, label) in [("3", "K1"), ("4", "A1"), ("5", "A2"), ("6", "K2")] {
                check(n, label, "passive");
            }
        }
        _ => (),
    }
}

fn check_rf_functions(cases: &[Case]) -> Result<(), String> {
    check_functions("RF_Module", cases)
}

fn check_functions(library: &str, cases: &[Case]) -> Result<(), String> {
    let cases: Vec<_> = cases
        .iter()
        .map(|&(name, choices)| (name, 1, choices))
        .collect();
    check_unit_functions(library, &cases)
}

type UnitCase = (
    &'static str,
    u16,
    &'static [(&'static str, &'static str, &'static str)],
);

fn check_unit_functions(library: &str, cases: &[UnitCase]) -> Result<(), String> {
    let f = Fixture::new()?;
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../../libraries/kicad/{library}.kicad_sym"));
    let items = files::load(&path, None)?;
    for &(name, unit, choices) in cases {
        let item = items.iter().find(|v| v.name == name).ok_or(name)?;
        let Asset::Symbol(component) = &item.asset else {
            return Err(name.to_owned());
        };
        for style in [1, 2] {
            let mut selected = Vec::new();
            let mut replaced_nc = 0;
            for &(n, label, role) in choices {
                let p = component
                    .pins
                    .iter()
                    .find(|p| p.style == style && (p.unit == 0 || p.unit == unit) && p.number == n)
                    .ok_or(name)?;
                assert!(p.name_size_nm > 0);
                replaced_nc += usize::from(p.electrical == "no_connect");
                let idx = p
                    .functions
                    .iter()
                    .position(|f| f.name == label && f.electrical == role)
                    .ok_or(label)?;
                selected.push((n.to_owned(), u16::try_from(idx).map_err(|_| label)?));
            }
            let entry = configured_placement(item, unit, style, &selected)?;
            let mut editor = crate::Editor::default();
            let state = editor.place_model(&entry, Point::new(100, 100))?;
            let part = &state.parts[0];
            let drawing = library_symbol::embedded(part).ok_or(name)?;
            for &(n, label, role) in choices {
                let pin = drawing.terminal(n).ok_or(name)?;
                assert_eq!(pin.name, label);
                assert_eq!(pin.electrical, role);
            }
            let nc = choices
                .iter()
                .filter(|(_, _, role)| *role == "no_connect")
                .count();
            check_amplifier_wires(
                &f,
                &mut editor,
                part,
                connected_pads(name, unit),
                nc + reserved_pads(name, unit) - replaced_nc,
            )?;
        }
    }
    Ok(())
}

fn reserved_pads(name: &str, unit: u16) -> usize {
    match name {
        _ if (name.starts_with("LAN951") || name.starts_with("EA_eDIP320")) && unit == 1 => 2,
        _ if name.starts_with("EA_eDIPTFT") && unit == 1 => 1,
        "W5500" => 6,
        "MPC8641D" if unit == 2 => 8,
        "MPC8641D" if unit == 3 => 1,
        "TMS470R1B768" => 2,
        "BC66" => 4,
        "RAK4200" => 3,
        "ENC28J60x-ML" | "ENC28J60x-SO" | "ENC28J60x-SP" | "ENC28J60x-SS" | "KSZ8081RND"
        | "KSZ8081MLX" | "MCF5328-BGA256" | "T32CZ20B20GQ40" | "CMWX1ZZABZ-078"
        | "CMWX1ZZABZ-091" | "MM002" | "TD1208" | "ESP32-S2-WROVER" | "ESP32-S2-WROVER-I"
        | "ESP8266EX" | "WGI210AT" => 1,
        _ => 0,
    }
}
