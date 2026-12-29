mod arithmetic;
mod buffers;
mod clock_distribution;
mod counters;
mod decoder_pinouts;
mod decoders;
mod flip_flops;
mod gate_metadata;
mod gate_pinouts;
mod gates;
mod interfaces;
mod legacy_memory;
mod line_drivers;
mod memory;
mod multiplexers;
mod optical_hid;
mod parallel_memory;
mod programmable;
mod ram;
mod registers;
mod selectors;
mod serial_memory;
mod shift;
mod storage;
mod switch_registers;
mod switches;
mod timekeeping;
mod timers_translators;
mod timing;
mod transceivers;

use super::{Asset, Fixture, files, placement};
use std::path::Path;
use tiara_circuit::{library_symbol, schematic_document::Point};
use tiara_parts::drawing::{Drawing, Geometry};

const REVIEWED_LIBRARIES: &[(&str, usize)] = &[
    ("74xx", 274),
    ("74xx_IEEE", 179),
    ("74xGxx", 174),
    ("4xxx", 52),
    ("Buffer", 2),
    ("Timer", 69),
    ("Logic_LevelTranslator", 61),
    ("Logic_Programmable", 16),
    ("Timer_PLL", 21),
    ("Memory_EPROM", 13),
    ("Memory_NVRAM", 32),
    ("Memory_ROM", 2),
    ("Memory_UniqueID", 2),
    ("Memory_EEPROM", 100),
    ("Memory_Flash", 64),
    ("Memory_RAM", 102),
    ("Interface_CurrentLoop", 3),
    ("Interface_Optical", 43),
    ("Interface_HID", 5),
    ("Interface_LineDriver", 16),
    ("Interface_HDMI", 2),
    ("Interface_Telecom", 3),
    ("Timer_RTC", 49),
    ("4xxx_IEEE", 99),
];

#[test]
fn kicad_logic_styles_keep_their_terminals_after_reload() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("kicad-logic.tsm");
    for &(lib, minimum) in REVIEWED_LIBRARIES {
        let mut reviewed = 0;
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../../libraries/kicad/{lib}.kicad_sym"));
        for item in files::load(&path, None)? {
            let Asset::Symbol(component) = &item.asset else {
                continue;
            };
            let names = &component.body_styles;
            if !names.iter().any(|name| name == "IEC 60617") {
                continue;
            }
            reviewed += 1;
            let last = u16::try_from(names.len()).map_err(|e| e.to_string())?;
            if !lib.ends_with("_IEEE") && matches!(item.name.as_str(), "7400" | "4001") {
                assert_eq!(names, &["Standard", "De Morgan", "IEC 60617"]);
            }
            if item.name == "TLC555xPS" {
                assert_eq!(
                    component.field("Footprint"),
                    "Package_SO:SOIC-8_5.3x6.2mm_P1.27mm"
                );
            }
            if item.name == "MC3486N" {
                assert_eq!(component.field("Footprint"), "Package_DIP:DIP-16_W7.62mm");
            }
            check_unused_pads(component, lib, &item.name, last);
            let units = component
                .pins
                .iter()
                .map(|p| p.unit)
                .max()
                .ok_or("missing gate pins")?;
            for unit in 1..=units {
                let mut original = None;
                for style in 1..=last {
                    if item.name.contains("1G")
                        && matches!(gate_suffix(&item.name), "06" | "07" | "14" | "17")
                    {
                        assert!(
                            component.pins.iter().any(|pin| {
                                (pin.style == 0 || pin.style == style)
                                    && pin.number == "1"
                                    && pin.hidden
                                    && pin.electrical == "no_connect"
                            }),
                            "{} pad 1",
                            item.name
                        );
                    }
                    let entry = placement(&item, unit, style)?;
                    let mut editor = crate::Editor::default();
                    let state = editor.place_model(&entry, Point::new(40, 40))?;
                    editor.save(&saved)?;
                    let restored = crate::Editor::default().open(&saved)?;
                    assert_eq!(
                        state.parts, restored.parts,
                        "{} unit {unit} style {style}",
                        item.name
                    );
                    let part = &restored.parts[0];
                    let body = library_symbol::embedded(part).ok_or("missing drawing")?;
                    assert_eq!(body.style, style);
                    assert_eq!(body.style_name, names[usize::from(style - 1)]);
                    verify_logic(body, lib, &item.name, unit);
                    let endpoints: std::collections::BTreeMap<_, _> = part
                        .pin_places()
                        .into_iter()
                        .map(|(number, at)| (number.to_owned(), at))
                        .collect();
                    assert_eq!(
                        &endpoints,
                        original.get_or_insert_with(|| endpoints.clone()),
                        "{} unit {unit}",
                        item.name
                    );
                    if body.style_name == "IEC 60617" {
                        verify_iec(body, &item.name);
                        if lib.starts_with("Memory_") {
                            memory::check_capacity(
                                body,
                                &item.name,
                                component.field("Description"),
                            );
                        }
                    } else if body.style_name == "De Morgan" && item.name == "7400" && unit <= 4 {
                        assert_eq!(
                            body.pins.iter().filter(|p| p.shape == "inverted").count(),
                            2
                        );
                    }
                }
            }
        }
        assert!(reviewed >= minimum, "{lib}");
    }
    Ok(())
}

fn verify_logic(body: &Drawing, lib: &str, name: &str, unit: u16) {
    gates::check(body, lib, name, unit);
    optical_hid::check(body, lib, name);
    interfaces::check(body, lib, name, unit);
    clock_distribution::check(body, lib, name);
    programmable::check(body, lib, name);
    memory::check(body, lib, name);
    legacy_memory::check(body, lib, name);
    serial_memory::check(body, lib, name);
    parallel_memory::check(body, lib, name);
    if lib == "Memory_RAM" {
        ram::check(body, name, unit);
    }
    timekeeping::check(body, lib, name);
    timers_translators::check(body, lib, name, unit);
    switch_registers::check(body, lib, name, unit);
    verify_channel(body, lib, name, unit);
    selectors::check(body, name, unit);
    switches::check(body, name, unit);
    if lib != "4xxx_IEEE" {
        flip_flops::check(body, name, unit);
    }
    storage::check(body, lib, name, unit);
    decoders::check(body, name, unit);
    timing::check(body, lib, name, unit);
    counters::check(body, name, unit);
    if lib == "4xxx_IEEE" {
        counters::check_cmos(body, name);
    }
    if matches!(lib, "4xxx_IEEE" | "74xx" | "74xx_IEEE") {
        counters::check_presettable(body, name);
        arithmetic::check(body, name);
        multiplexers::check(body, name, unit);
        buffers::check(body, name, unit);
        transceivers::check(body, name);
        line_drivers::check(body, lib, name, unit);
        registers::check(body, name, unit);
        decoder_pinouts::check(body, lib, name, unit);
        gate_pinouts::check(body, name, unit);
    }
    shift::check(body, name, unit);
}

fn verify_iec(body: &Drawing, name: &str) {
    let graphics = &body.artwork.graphics;
    let Some((start, end)) = graphics.iter().find_map(|g| match g.geometry {
        Geometry::Rectangle { start, end } => Some((start, end)),
        _ => None,
    }) else {
        panic!("missing {name} rectangle")
    };
    verify_iec_mark(body, name);
    let top = start[1].max(end[1]);
    let bottom = start[1].min(end[1]);
    for pin in &body.pins {
        let [x, y] = pin.position_nm;
        let length = pin.length_nm;
        let connected = match pin.angle {
            0 => x + length == start[0] && (bottom..top).contains(&y),
            180 => x - length == end[0] && (bottom..top).contains(&y),
            90 => y + length == bottom && (start[0]..end[0]).contains(&x),
            270 => y - length == top && (start[0]..end[0]).contains(&x),
            _ => false,
        };
        assert!(connected, "{name} pin {}", pin.number);
    }
}

fn verify_iec_mark(body: &Drawing, name: &str) {
    let graphics = &body.artwork.graphics;
    let mark = graphics.iter().find_map(|g| match &g.geometry {
        Geometry::Text { label } => Some(label.value.as_str()),
        _ => None,
    });
    if let Some(expected) =
        optical_hid::function_mark(name).or_else(|| interfaces::function_mark(name))
    {
        assert_eq!(mark, Some(expected), "{name}");
    } else if matches!(name, "74LVC2G53" | "74AUC2G53") && body.has_stacks() {
        assert_eq!(body.pins.len(), 3);
        assert!(
            body.terminal("3")
                .is_some_and(|p| p.name == "GND" && p.electrical == "power_in" && !p.hidden)
        );
        assert!(
            body.terminal("4")
                .is_some_and(|p| p.name == "GND" && p.electrical == "passive" && p.hidden)
        );
        assert!(
            body.terminal("8")
                .is_some_and(|p| p.name == "VCC" && p.electrical == "power_in")
        );
        assert!(mark.is_none());
    } else if body.pins.iter().all(|p| p.electrical == "power_in") {
        if matches!(name, "4009" | "4010") {
            let rails: std::collections::BTreeMap<_, _> = body
                .pins
                .iter()
                .map(|p| (p.number.as_str(), p.name.as_str()))
                .collect();
            assert_eq!(
                rails,
                std::collections::BTreeMap::from([("1", "VCC"), ("8", "VSS"), ("16", "VDD")])
            );
        } else {
            assert_eq!(body.pins.len(), 2);
        }
        assert!(mark.is_none());
    } else {
        check_mark(name, mark);
        if matches!(name, "7400" | "4001" | "4077") {
            assert_eq!(
                mark,
                Some(match name {
                    "4001" => "≥1",
                    "4077" => "=1",
                    _ => "&",
                })
            );
            assert!(
                body.pins
                    .iter()
                    .any(|p| p.electrical == "output" && p.shape == "inverted")
            );
        }
    }
}

fn check_mark(name: &str, mark: Option<&str>) {
    if matches!(name, "4019" | "74LS377" | "74LS378" | "74LS379") {
        assert_eq!(mark, Some("G1"));
    } else if matches!(name, "74LS170" | "74LS670") {
        assert_eq!(mark, Some("RAM 4x4"));
    } else if matches!(name, "4016" | "4066") {
        assert_eq!(mark, Some("X1"));
    } else if name.contains("4541") {
        assert_eq!(mark, Some("CTR16"));
    } else if name == "4007UB" {
        assert!(matches!(mark, Some("G1" | "G2" | "G3")));
    } else if name == "4018" {
        assert_eq!(mark, Some("SRG5"));
    } else {
        assert!(
            matches!(
                mark,
                Some(
                    "1" | "&"
                        | "≥1"
                        | "=1"
                        | "2k+1"
                        | "2k"
                        | "\u{03a3}"
                        | "COMP"
                        | "VCO"
                        | "OSC"
                        | "DIV"
                        | "CTR16"
                        | "t"
                        | "PLL"
                        | "PLD"
                        | "RTC"
                        | "CTR"
                        | "U"
                        | "I"
                        | "ROM"
                        | "EEPROM"
                        | "PROM"
                        | "FLASH"
                        | "RAM"
                        | "PAL"
                        | "PROG"
                        | "PLA"
                        | "TIMER"
                        | "WDT"
                        | "T/T"
                        | "SRG5"
                        | "MDX"
                        | "BCD/DEC"
                        | "X1"
                        | "X0/1"
                        | "MUX"
                        | "1D"
                        | "1J"
                        | "1K"
                        | "S"
                        | "R"
                        | "C1"
                        | "BIN/OCT"
                        | "BIN/7-SEG"
                        | "BCD/7-SEG"
                        | "CTR DIV10"
                        | "ALU"
                        | "CLA"
                        | "LV/HV"
                        | "CTR DIV10/16"
                        | "SRG4"
                        | "SRG8"
                        | "C1/→"
                        | "EN"
                        | "CTR4"
                        | "CTR7"
                        | "CTR8"
                        | "2×CTR16"
                        | "REG"
                        | "CTR12"
                        | "CTR14"
                        | "DIV2"
                        | "CTR DIV8"
                        | "CTR DIV1024"
                        | "CX"
                        | "RX/CX"
                        | "G"
                        | "PRI/BIN"
                        | "PRI/BCD"
                        | "XS3/DEC"
                        | "XS3 GRAY/DEC"
                        | "KEY/BIN"
                        | "≥3"
                        | "X/Y"
                        | "DX"
                        | "G3"
                        | "EN2"
                        | "EN1"
                )
            ),
            "{name} mark {mark:?}"
        );
    }
}

fn verify_channel(body: &Drawing, lib: &str, name: &str, unit: u16) {
    // Each group lists inputs first, then the output. Preserve KiCad's gate order,
    // including the second unit of the triple gates (physical channel 3).
    let gates: &[&[&str]] = match name {
        "4016" | "4066" => {
            verify_switch(body, lib, unit);
            return;
        }
        "74LS01" => &[
            &["2", "3", "1"],
            &["5", "6", "4"],
            &["8", "9", "10"],
            &["11", "12", "13"],
        ],
        "74LS03" | "74LS09" | "74LS132" => &[
            &["1", "2", "3"],
            &["4", "5", "6"],
            &["9", "10", "8"],
            &["12", "13", "11"],
        ],
        "HEF4093B" => &[
            &["1", "2", "3"],
            &["5", "6", "4"],
            &["8", "9", "10"],
            &["12", "13", "11"],
        ],
        "74LS12" => &[
            &["1", "2", "13", "12"],
            &["3", "4", "5", "6"],
            &["9", "10", "11", "8"],
        ],
        "40106" | "74HC14" | "74LV14" | "74LS14" | "74LS05" | "74LS06" | "74LS06N" | "74LCX07"
        | "74LS07" | "SN74LS07" | "SN74LS07N" => &[
            &["1", "2"],
            &["3", "4"],
            &["5", "6"],
            &["9", "8"],
            &["11", "10"],
            &["13", "12"],
        ],
        _ if name.contains("1G") && matches!(gate_suffix(name), "06" | "07" | "14" | "17") => {
            &[&["2", "4"]]
        }
        _ if name.contains("2G") && matches!(gate_suffix(name), "06" | "07") => {
            &[&["1", "6"], &["3", "4"]]
        }
        _ if name.contains("3G") && matches!(gate_suffix(name), "06" | "07" | "14" | "17") => {
            &[&["1", "7"], &["6", "2"], &["3", "5"]]
        }
        _ => return,
    };
    let (ground, supply) = match gates.len() {
        1 => ("3", "5"),
        2 => ("2", "5"),
        3 if name != "74LS12" => ("4", "8"),
        _ => ("7", "14"),
    };
    if gates.len() == 1 || usize::from(unit) > gates.len() {
        verify_rails(body, name, ground, supply);
        if gates.len() != 1 {
            return;
        }
    }
    verify_gate(body, name, unit, gates[usize::from(unit) - 1]);
}

fn verify_gate(body: &Drawing, name: &str, unit: u16, pads: &[&str]) {
    let (output, inputs) = pads
        .split_last()
        .unwrap_or_else(|| panic!("{name} has no output"));
    let de_morgan = body.style_name == "De Morgan";
    for pad in inputs {
        let p = body
            .terminal(pad)
            .unwrap_or_else(|| panic!("{name} input {pad}"));
        assert_eq!(p.electrical, "input");
        assert_eq!(p.shape == "inverted", de_morgan);
    }
    let p = body
        .terminal(output)
        .unwrap_or_else(|| panic!("{name} output {output}"));
    let open = matches!(
        name,
        "74LS01"
            | "74LS03"
            | "74LS05"
            | "74LS06"
            | "74LS06N"
            | "74LCX07"
            | "74LS07"
            | "SN74LS07"
            | "SN74LS07N"
            | "74LS09"
            | "74LS12"
    ) || matches!(gate_suffix(name), "06" | "07");
    assert_eq!(
        p.electrical,
        if open { "open_collector" } else { "output" },
        "{name} unit {unit}"
    );
    let positive = matches!(
        name,
        "74LS09" | "74LCX07" | "74LS07" | "SN74LS07" | "SN74LS07N"
    ) || matches!(gate_suffix(name), "07" | "17");
    assert_eq!(
        p.shape == "inverted",
        positive == de_morgan,
        "{name} unit {unit}"
    );
    if body.style_name == "IEC 60617" {
        verify_qualifier(body, open, if inputs.len() == 1 { "1" } else { "&" });
    }
}

fn gate_suffix(name: &str) -> &str {
    name.split_once('G')
        .and_then(|(_, part)| part.split(|c: char| !c.is_ascii_digit()).next())
        .unwrap_or_default()
}

fn verify_rails(body: &Drawing, name: &str, ground: &str, supply: &str) {
    let (low, high) = if matches!(name, "4016" | "4066" | "HEF4093B" | "40106") {
        ("VSS", "VDD")
    } else {
        ("GND", "VCC")
    };
    for (number, expected) in [(ground, low), (supply, high)] {
        let p = body
            .terminal(number)
            .unwrap_or_else(|| panic!("{name} supply {number}"));
        assert_eq!(p.name, expected, "{name}");
        assert_eq!(p.electrical, "power_in");
    }
}

fn verify_switch(body: &Drawing, lib: &str, unit: u16) {
    let groups = [
        ["1", "2", "13"],
        ["4", "3", "5"],
        ["8", "9", "6"],
        ["11", "10", "12"],
    ];
    if unit == 5 {
        verify_rails(body, "4016", "7", "14");
        return;
    }
    let [a, b, en] = groups[usize::from(unit) - 1];
    // The IEEE library draws both common rails on every switch.
    if lib == "4xxx_IEEE" {
        assert_eq!(body.pins.len(), 5);
        verify_rails(body, "4016", "7", "14");
    } else {
        assert_eq!(body.pins.len(), 3);
    }
    for (number, role) in [(a, "passive"), (b, "passive"), (en, "input")] {
        assert!(
            body.terminal(number)
                .is_some_and(|p| p.electrical == role && p.shape == "line")
        );
    }
    if body.style_name == "IEC 60617" {
        let labels: Vec<_> = body
            .artwork
            .graphics
            .iter()
            .filter_map(|g| match &g.geometry {
                Geometry::Text { label } => Some(label.value.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(labels, ["X1", "1", "1"]);
    }
}

fn verify_qualifier(body: &Drawing, open: bool, mark: &str) {
    let mut strokes = Vec::new();
    for g in &body.artwork.graphics {
        match &g.geometry {
            Geometry::Text { label } => assert_eq!(label.value, mark),
            Geometry::Polyline { points } => strokes.push(points),
            _ => {}
        }
    }
    assert_eq!(strokes.len(), 2);
    if open {
        // Closed diamond and the underline that denotes a sinking output.
        assert_eq!(strokes[0].len(), 5);
        assert_eq!(strokes[0][0], strokes[0][4]);
        assert_eq!(strokes[1].len(), 2);
        for point in strokes[1] {
            assert_eq!(point[1], strokes[0][2][1]);
        }
    } else {
        // Schmitt hysteresis, with the low input on the left.
        assert_eq!(strokes[0].len(), 4);
        assert_eq!(strokes[1].len(), 3);
        assert!(strokes[0][0][1] < strokes[0][3][1]);
        assert_eq!(strokes[1][2], strokes[0][2]);
    }
}

fn check_unused_pads(component: &tiara_parts::Component, lib: &str, name: &str, last: u16) {
    let (pads, unit, styles): (&[&str], _, _) = match name {
        "74LS13" | "74LS20" | "74LS22" | "74LS40" => (&["3", "11"], 3, 0..=0),
        "4009" | "4010" if lib == "4xxx_IEEE" => (&["13"], 0, 1..=last),
        "4049" | "4050" if lib == "4xxx_IEEE" => (&["13", "16"], 0, 1..=last),
        "4002" | "4012" | "4072" | "4082" if lib == "4xxx_IEEE" => (&["6", "8"], 0, 1..=last),
        "4068" | "4078" if lib == "4xxx_IEEE" => (&["6", "8"], 1, 1..=last),
        "7420" | "7421" | "7422" | "7413" | "74LS18" | "7440" | "74S140" if lib == "74xx_IEEE" => {
            (&["3", "11"], 0, 1..=last)
        }
        "7430" if lib == "74xx_IEEE" => (&["9", "10", "13"], 0, 1..=last),
        "74278" if lib == "74xx_IEEE" => (&["11"], 1, 1..=last),
        _ if lib == "74xx" && name.contains("16210") => (&["1"], 1, 1..=last),
        "SN74LV1T34DCK" | "SN74LV1T34DBV" => (&["1"], 1, 1..=last),
        "CD40109BPW" => (&["12"], 1, 1..=last),
        "PI6C5946002ZH" => (&["5", "6", "15", "16"], 1, 1..=last),
        "ICM7209" => (&["7"], 1, 1..=last),
        "NCN4555MN" => (&["4", "6", "12", "16"], 1, 1..=last),
        "FXMA108" => (&["21"], 1, 1..=last),
        "DS2401P" | "DS2431P" | "DS28E07P" => (&["3", "4", "5", "6"], 1, 1..=last),
        "DS2431Q" | "DS28E07Q" => (&["1", "4", "5", "6"], 1, 1..=last),
        "MX25L3233FM" => (&["3", "4", "5", "6", "11", "12", "13", "14"], 1, 1..=last),
        _ if name.starts_with("AT24CS04-") && !name.ends_with("-STUM") => (&["1"], 1, 1..=last),
        _ if name.starts_with("AT24CS08-") && !name.ends_with("-STUM") => {
            (&["1", "2"], 1, 1..=last)
        }
        _ if name.starts_with("AT24CS16-") && !name.ends_with("-STUM") => {
            (&["1", "2", "3"], 1, 1..=last)
        }
        "DS2401Z" | "DS2431" | "DS28E07" => (&["3"], 1, 1..=last),
        "M41T62Q" => (&["6", "7", "8", "12", "13", "15", "16"], 1, 1..=last),
        "PCF85063ATL" => (&["8", "11"], 1, 1..=last),
        "PCF8523TK" => (&["9"], 1, 1..=last),
        "PCF85263ATL" => (&["11"], 1, 1..=last),
        "PCA2131" => (&["17"], 1, 1..=last),
        "27C010" => (&["30"], 1, 1..=last),
        "FM16W08-SG" | "FM1608B-SG" => (&["1", "26"], 1, 1..=last),
        "FM24CL16B" => (&["1", "2", "3"], 1, 1..=last),
        "XCF08P" => (
            &[
                "A4", "C3", "C4", "D3", "D4", "E3", "E4", "F2", "F3", "F4", "G2",
            ],
            1,
            1..=last,
        ),
        _ if name.starts_with("Si5345") => (&["5", "20", "21", "55", "56"], 1, 1..=last),
        _ if name.starts_with("Si5342") || name.starts_with("Si5344") => (&["22"], 1, 1..=last),
        "AD9515" => (&["27", "28"], 1, 1..=last),
        "82C54_PLCC" => (&["1", "11", "15", "25"], 1, 1..=last),
        "TLC555xPW" => (&["2", "4", "6", "9", "11", "13"], 1, 1..=last),
        _ if lib == "Timer" && name.contains("4541") => (&["4", "11"], 1, 1..=last),
        "74147" if lib == "74xx_IEEE" => (&["15"], 1, 1..=last),
        "7451" if lib == "74xx_IEEE" => (&["11", "12"], 0, 1..=last),
        "7454" if lib == "74xx_IEEE" => (&["6", "11", "12"], 0, 1..=last),
        "74LS55" if lib == "74xx_IEEE" => (&["5", "6", "9"], 0, 1..=last),
        "4095" | "4096" if lib == "4xxx_IEEE" => (&["1"], 1, 1..=last),
        "7454" if lib == "74xx" => (&["6", "11", "12"], 2, 0..=0),
        "74LS54N" => (&["8"], 2, 0..=0),
        "74LS55" => (&["5", "6", "9"], 2, 0..=0),
        "7490" if lib == "74xx_IEEE" => (&["4", "13"], 0, 1..=last),
        "7492" if lib == "74xx_IEEE" => (&["2", "3", "4", "13"], 0, 1..=last),
        "7493" if lib == "74xx_IEEE" => (&["4", "6", "7", "13"], 0, 1..=last),
        "74293" if lib == "74xx_IEEE" => (&["1", "2", "3", "6"], 0, 1..=last),
        "74LS290" if lib == "74xx_IEEE" => (&["2", "6"], 0, 1..=last),
        "74LS90" => (&["4", "13"], 1, 1..=last),
        "7491" | "74LS91" => (&["1", "2", "3", "4", "6", "7", "8"], 1, 1..=last),
        "74LS92" => (&["2", "3", "4", "13"], 1, 1..=last),
        "74LS93" => (&["4", "6", "7", "13"], 1, 1..=last),
        "74LS290" => (&["2", "6"], 1, 1..=last),
        "74LS293" => (&["1", "2", "3", "6"], 1, 1..=last),
        "4022" if lib == "4xxx_IEEE" => (&["6", "9"], 0, 1..=last),
        "4024" if lib == "4xxx_IEEE" => (&["8", "10", "13"], 0, 1..=last),
        "74HC4024" => (&["8", "10", "13"], 1, 1..=last),
        "74LS122" => (&["10", "12"], 1, 1..=last),
        "74LS242" | "74LS243" => (&["2", "12"], 1, 1..=last),
        "4043" => (&["13"], 1, 1..=last),
        "4044" => (&["2"], 1, 1..=last),
        "74LS77" => (&["7", "10"], 1, 1..=last),
        "74LS280" => (&["3"], 1, 1..=last),
        "74LS686" | "74LS687" => (&["7", "19"], 1, 1..=last),
        "74LS147" => (&["15"], 1, 1..=last),
        _ if lib == "Interface_HID" => (&["13"], 1, 1..=last),
        "TPD12S520DBT" => (&["38"], 1, 1..=last),
        _ if lib.starts_with("Memory_") => {
            legacy_memory::check_package(component, name, last);
            ram::unused_pads(name, last)
        }
        _ => return,
    };
    for style in styles {
        for pad in pads {
            assert!(
                component.pins.iter().any(|p| p.number == *pad
                    && p.unit == unit
                    && p.style == style
                    && p.hidden
                    && p.electrical == "no_connect"),
                "{name} pad {pad}, style {style}"
            );
        }
    }
}
