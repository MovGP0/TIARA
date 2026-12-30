use tiara_parts::Component;

const LIB: &str = "MCU_Microchip_ATmega";

pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    let (model, suffix) = name.strip_prefix("ATmega")?.split_once('-')?;
    let package = suffix.trim_start_matches(|c: char| c.is_ascii_digit());
    match (model.trim_end_matches(char::is_alphabetic), package) {
        ("8", "A") => return Some(&[&["3", "5"], &["4", "6"]]),
        ("8", "M") => return Some(&[&["3", "5", "33"], &["4", "6"]]),
        ("16" | "32", "A") => return Some(&[&["6", "18", "28", "39"], &["5", "17", "38"]]),
        ("16" | "32", "M") => return Some(&[&["6", "18", "28", "39", "45"], &["5", "17", "38"]]),
        ("16" | "32", "P") => return Some(&[&["11", "31"]]),
        ("64" | "128", "A") => return Some(&[&["22", "53", "63"], &["21", "52"]]),
        ("64" | "128", "M") => return Some(&[&["22", "53", "63", "65"], &["21", "52"]]),
        ("48" | "88" | "168" | "328", _) => {}
        _ => return None,
    }
    Some(match (package, model.ends_with("PB")) {
        ("A", false) => &[&["3", "5", "21"], &["4", "6"]],
        ("M", false) => &[&["3", "5", "21", "33"], &["4", "6"]],
        ("A", true) => &[&["5", "21"]],
        ("M", true) => &[&["5", "21", "33"]],
        ("P", false) => &[&["8", "22"]],
        ("MM", false) => &[&["4", "18", "29"]],
        ("CC", false) => &[&["C1", "C2", "C6"], &["D1", "D2"]],
        _ => return None,
    })
}

#[test]
fn atmega_parts_keep_package_specific_power_and_port_wiring() -> Result<(), String> {
    super::check_libraries([(LIB, 125)], check)
}

fn check(component: &Component, name: &str, style: u16) {
    let family = name
        .trim_start_matches("ATmega")
        .split_once('-')
        .map(|(model, _)| model.trim_end_matches(char::is_alphabetic));
    if let Some(model @ ("8" | "16" | "32" | "64" | "128")) = family {
        check_classic(component, name, model, style);
        return;
    }
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let pin = |pad: &str| {
        pins.iter()
            .find(|p| p.number == pad)
            .unwrap_or_else(|| panic!("{name} missing pad {pad}"))
    };
    let nrnd = name.starts_with("ATmega328-") || name.starts_with("ATmega328P-");
    for key in ["Description", "ki_keywords"] {
        assert_eq!(component.field(key).contains("NRND"), nrnd, "{name} {key}");
    }
    let (count, reset, osc, avcc, reference) = if name.ends_with("-CC") {
        // DS40002061A table 1-1 lists C2 as ground even though ATDF omits it.
        assert_eq!(pin("C2").name, "GND");
        (32, "A3", "E1", "E5", "D5")
    } else if name.ends_with("MM") {
        (29, "25", "5", "16", "17")
    } else if name.ends_with('P') {
        (28, "1", "9", "20", "21")
    } else {
        (
            if name.ends_with('M') { 33 } else { 32 },
            "29",
            "7",
            "18",
            "20",
        )
    };
    assert_eq!(pins.len(), count, "{name}");
    assert_eq!(pin(avcc).name, "AVCC");
    assert_eq!(pin(reference).name, "AREF");
    assert_eq!(pin(reset).name, "~{RESET}/PC6");
    assert_eq!(pin(osc).name, "XTAL1/PB6");
    assert!(pins.iter().all(|p| p.shape == "line"));
    let functions: usize = pins
        .iter()
        .map(|p| p.functions.len().saturating_sub(1))
        .sum();
    let pb = name.contains("PB-");
    let extra = name.starts_with("ATmega328PB-");
    let expected = if extra {
        121
    } else if pb {
        60
    } else {
        57
    };
    assert_eq!(functions, expected, "{name}");
    if pb {
        for (pad, port) in [("3", "PE0"), ("6", "PE1"), ("19", "PE2"), ("22", "PE3")] {
            assert_eq!(pin(pad).name, port, "{name}");
        }
        // DS40001906C table 17-12 corrects the device pack's PE2/PE3 assignment.
        for (pad, function) in [
            ("19", "PCINT26"),
            ("22", "PCINT27"),
            ("3", "SDA1"),
            ("32", "OC4B"),
        ] {
            assert_eq!(
                pin(pad).functions.iter().any(|f| f.name == function),
                extra,
                "{name} {function}"
            );
        }
    }
}

fn check_classic(component: &Component, name: &str, model: &str, style: u16) {
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let pin = |number: &str| {
        pins.iter()
            .find(|p| p.number == number)
            .unwrap_or_else(|| panic!("{name} missing pad {number}"))
    };
    let dip = name.ends_with('P');
    let exposed = name.ends_with('M');
    let (contacts, functions) = match model {
        "8" => {
            // DS40001974B figure 1-1 keeps this ground separate from the stack.
            let ground = pin(if dip { "22" } else { "21" });
            assert_eq!(ground.name, "GND");
            assert_eq!(ground.electrical, "power_in");
            assert_eq!(pin(if dip { "1" } else { "29" }).name, "PC6/~{RESET}");
            (if dip { 28 } else { 32 }, 30)
        }
        "16" | "32" => {
            // DS40002072A figure 1-1 corrects the reversed oscillators in the ATmega32A device file.
            assert_eq!(pin(if dip { "12" } else { "7" }).name, "XTAL2");
            assert_eq!(pin(if dip { "13" } else { "8" }).name, "XTAL1");
            (if dip { 40 } else { 44 }, 35)
        }
        "64" | "128" => {
            assert_eq!(pin("1").name, "~{PEN}");
            assert_eq!(pin("20").name, "~{RESET}");
            (64, 70)
        }
        _ => panic!("unexpected AVR {name}"),
    };
    assert_eq!(pins.len(), contacts + usize::from(exposed), "{name}");
    if exposed {
        assert_eq!(pin(&pins.len().to_string()).name, "GND");
    }
    assert!(pins.iter().all(|p| p.shape == "line"));
    assert_eq!(
        component.field("Description").contains("JTAG"),
        model != "8"
    );
    assert_eq!(
        pins.iter()
            .map(|p| p.functions.len().saturating_sub(1))
            .sum::<usize>(),
        functions,
        "{name}"
    );
}

#[test]
fn atmega_alternate_functions_survive_style_changes_and_reload() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "ATmega8A-M",
                &[
                    ("7", "XTAL1", "input"),
                    ("8", "TOSC2", "output"),
                    ("29", "~{RESET}", "input"),
                    ("15", "OC2", "output"),
                ],
            ),
            (
                "ATmega32A-P",
                &[
                    ("16", "INT0", "input"),
                    ("17", "INT1", "input"),
                    ("3", "INT2", "input"),
                    ("26", "TDO", "output"),
                    ("28", "TOSC1", "input"),
                ],
            ),
            (
                "ATmega64-16A",
                &[
                    ("33", "~{WR}", "output"),
                    ("34", "~{RD}", "output"),
                    ("19", "TOSC1", "input"),
                    ("2", "PDI", "input"),
                    ("17", "OC1C", "output"),
                ],
            ),
            (
                "ATmega128A-M",
                &[
                    ("7", "OC3C", "output"),
                    ("55", "TDO", "output"),
                    ("35", "A8", "output"),
                    ("51", "AD0", "bidirectional"),
                ],
            ),
            (
                "ATmega328P-P",
                &[
                    ("1", "~{RESET}", "input"),
                    ("9", "XTAL1", "input"),
                    ("10", "XTAL2", "output"),
                    ("17", "MOSI", "bidirectional"),
                ],
            ),
            (
                "ATmega168PA-CC",
                &[
                    ("A3", "~{RESET}", "input"),
                    ("A4", "SDA", "bidirectional"),
                    ("E6", "SCK", "bidirectional"),
                ],
            ),
            (
                "ATmega48V-10MM",
                &[
                    ("5", "TOSC1", "input"),
                    ("24", "ADC5", "input"),
                    ("27", "TXD", "output"),
                ],
            ),
            (
                "ATmega88PB-M",
                &[
                    ("3", "ACO", "output"),
                    ("19", "ADC6", "input"),
                    ("22", "ADC7", "input"),
                ],
            ),
            (
                "ATmega328PB-M",
                &[
                    ("19", "PCINT26", "input"),
                    ("22", "PCINT27", "input"),
                    ("32", "OC4B", "output"),
                    ("17", "XCK1", "bidirectional"),
                ],
            ),
            (
                "ATmega328PB-A",
                &[
                    ("3", "SDA1", "bidirectional"),
                    ("6", "T4", "input"),
                    ("23", "Y0", "bidirectional"),
                    ("30", "X0", "output"),
                ],
            ),
        ],
    )
}
