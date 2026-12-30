use tiara_parts::Component;

mod bus_and_adc;
mod lcd;
mod m1_and_mega0;
mod usb;
mod xmega;
mod xmega_a;
mod xmega_be;

const LIB: &str = "MCU_Microchip_ATmega";

pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    if let Some(part) = name.strip_prefix("ATxmega") {
        return xmega_be::bonds(part).or_else(|| xmega::bonds(part));
    }
    let (model, suffix) = name.strip_prefix("ATmega")?.split_once('-')?;
    let package = suffix.trim_start_matches(|c: char| c.is_ascii_digit());
    let family = model.trim_end_matches(char::is_alphabetic);
    if m1_and_mega0::supports(family) {
        return m1_and_mega0::bonds(family, package);
    }
    if usb::supports(family) {
        return usb::bonds(family, package);
    }
    if bus_and_adc::supports(family) {
        return bus_and_adc::bonds(family, package);
    }
    if lcd::supports(family) {
        return lcd::bonds(family, package);
    }
    match (family, package) {
        ("640" | "1280" | "2560", "A") => {
            return Some(&[&["11", "32", "62", "81", "99"], &["10", "31", "61", "80"]]);
        }
        ("640" | "1280" | "2560", "C") => {
            return Some(&[
                &["A1", "A9", "F10", "G1", "K4"],
                &["A10", "F1", "G10", "K3"],
            ]);
        }
        ("324", "A") if model == "324PB" => return Some(&[&["6", "28"]]),
        ("324", "M") if model == "324PB" => return Some(&[&["6", "28", "45"]]),
        ("164" | "324", "C") => {
            return Some(&[
                &["A1", "A4", "A7", "D1", "D4", "D7", "G1", "G4", "G7"],
                &["A5", "C1", "G3"],
            ]);
        }
        ("164" | "324", "MC") => {
            return Some(&[&["A10", "B3", "B13", "B18", "EP"], &["A3", "A21", "B8"]]);
        }
        ("8", "A") => return Some(&[&["3", "5"], &["4", "6"]]),
        ("8", "M") => return Some(&[&["3", "5", "33"], &["4", "6"]]),
        ("16" | "32" | "164" | "324" | "644" | "1284", "A") => {
            return Some(&[&["6", "18", "28", "39"], &["5", "17", "38"]]);
        }
        ("16" | "32" | "164" | "324" | "644" | "1284", "M") => {
            return Some(&[&["6", "18", "28", "39", "45"], &["5", "17", "38"]]);
        }
        ("16" | "32" | "164" | "324" | "644" | "1284", "P") => return Some(&[&["11", "31"]]),
        ("64" | "128" | "1281" | "2561", "A") => {
            return Some(&[&["22", "53", "63"], &["21", "52"]]);
        }
        ("64" | "128" | "1281" | "2561", "M") => {
            return Some(&[&["22", "53", "63", "65"], &["21", "52"]]);
        }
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
    super::check_libraries([(LIB, 440)], check)
}

fn check(component: &Component, name: &str, style: u16) {
    if name.starts_with("ATxmega") {
        if name
            .trim_start_matches("ATxmega")
            .trim_start_matches(|c: char| c.is_ascii_digit())
            .starts_with('A')
        {
            xmega_a::check(component, name, style);
        } else if xmega_be::supports(name) {
            xmega_be::check(component, name, style);
        } else {
            xmega::check(component, name, style);
        }
        return;
    }
    let family = name
        .trim_start_matches("ATmega")
        .split_once('-')
        .map(|(model, _)| model.trim_end_matches(char::is_alphabetic));
    if let Some(model) = family.filter(|model| m1_and_mega0::supports(model)) {
        m1_and_mega0::check(component, name, model, style);
        return;
    }
    if let Some(model) = family.filter(|model| usb::supports(model)) {
        usb::check(component, name, model, style);
        return;
    }
    if let Some(model) = family.filter(|model| bus_and_adc::supports(model)) {
        bus_and_adc::check(component, name, model, style);
        return;
    }
    if let Some(model) = family.filter(|model| lcd::supports(model)) {
        lcd::check(component, name, model, style);
        return;
    }
    if matches!(family, Some("164" | "324" | "644" | "1284")) {
        check_four_ports(component, name, style);
        return;
    }
    if let Some(model @ ("640" | "1280" | "1281" | "2560" | "2561")) = family {
        check_large(component, name, model, style);
        return;
    }
    if let Some(model @ ("8" | "16" | "32" | "64" | "128")) = family {
        check_classic(component, name, model, style);
        return;
    }
    check_48_through_328(component, name, style);
}

fn check_48_through_328(component: &Component, name: &str, style: u16) {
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

fn check_large(component: &Component, name: &str, model: &str, style: u16) {
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let pin = |number: &str| {
        pins.iter()
            .find(|p| p.number == number)
            .unwrap_or_else(|| panic!("{name} missing pad {number}"))
    };
    let hundred = matches!(model, "640" | "1280" | "2560");
    let bga = name.ends_with('C');
    let exposed = name.ends_with('M');
    assert_eq!(
        pins.len(),
        if hundred {
            100
        } else {
            64 + usize::from(exposed)
        }
    );
    assert!(pins.iter().all(|p| p.shape == "line"));
    assert_eq!(
        pins.iter()
            .map(|p| p.functions.len().saturating_sub(1))
            .sum::<usize>(),
        if hundred { 121 } else { 81 },
        "{name}"
    );
    if exposed {
        assert_eq!(pin("65").name, "GND");
    }
    if bga {
        // DS40002211A table 1-1 skips row I. The ATmega2560 pack also swaps or mistypes individual balls.
        assert!(component.field("Description").contains("CBGA-100"));
        for row in "ABCDEFGHJK".chars() {
            for column in 1..=10 {
                pin(&format!("{row}{column}"));
            }
        }
        for (ball, port) in [
            ("A4", "PF2"),
            ("A5", "PF5"),
            ("F5", "PL4"),
            ("H10", "PC2"),
            ("J1", "PH7"),
            ("J5", "XTAL2"),
            ("J10", "PG1"),
            ("K5", "XTAL1"),
            ("K10", "PG0"),
        ] {
            assert_eq!(pin(ball).name, port, "{name} ball {ball}");
        }
    }
    // DS40002211A table 30-15 selects different programming ports for the two package sizes.
    for (signal, port) in [
        ("PDI", if hundred { "PB2" } else { "PE0" }),
        ("PDO", if hundred { "PB3" } else { "PE1" }),
    ] {
        let routes: Vec<_> = pins
            .iter()
            .filter(|p| p.functions.iter().any(|f| f.name == signal))
            .map(|p| p.name.as_str())
            .collect();
        assert_eq!(routes, [port], "{name} {signal}");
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

#[test]
fn atmega_large_programming_and_extended_ports_survive_reload() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "ATmega2560-16C",
                &[
                    ("G3", "PDI", "input"),
                    ("H1", "PDO", "output"),
                    ("J1", "T4", "input"),
                    ("F5", "OC5B", "output"),
                    ("K10", "~{WR}", "output"),
                ],
            ),
            (
                "ATmega640V-8A",
                &[
                    ("21", "PDI", "input"),
                    ("22", "PDO", "output"),
                    ("78", "AD0", "bidirectional"),
                    ("82", "PCINT23", "input"),
                    ("9", "CLKO", "output"),
                ],
            ),
            (
                "ATmega1281V-8A",
                &[
                    ("2", "PDI", "input"),
                    ("3", "PDO", "output"),
                    ("33", "~{WR}", "output"),
                ],
            ),
            (
                "ATmega2561-16M",
                &[
                    ("12", "MOSI", "bidirectional"),
                    ("13", "MISO", "bidirectional"),
                    ("37", "A10", "output"),
                ],
            ),
        ],
    )
}

fn check_four_ports(component: &Component, name: &str, style: u16) {
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let pin = |number: &str| {
        pins.iter()
            .find(|p| p.number == number)
            .unwrap_or_else(|| panic!("{name} missing pad {number}"))
    };
    let (contacts, reset, reference, rx, tx, capture) = if name.ends_with("-MC") {
        assert_eq!(pin("EP").name, "GND");
        (45, "B2", "A16", "A6", "A7", "A1")
    } else if name.ends_with("-C") {
        (49, "C2", "C7", "F1", "F2", "B2")
    } else if name.ends_with('P') {
        (40, "9", "32", "16", "17", "6")
    } else {
        let qfn = name.ends_with('M');
        if qfn {
            assert_eq!(pin("45").name, "GND");
        }
        (44 + usize::from(qfn), "4", "29", "11", "12", "1")
    };
    assert_eq!(pins.len(), contacts, "{name}");
    assert_eq!(pin(reset).name, "~{RESET}");
    let pb = name.starts_with("ATmega324PB-");
    let single_uart = name.starts_with("ATmega644-") || name.starts_with("ATmega644V-");
    let timer3 = name.starts_with("ATmega1284") || pb;
    assert_eq!(pin(reference).name, if pb { "PE4/AREF" } else { "AREF" });
    for (pad, signal, expected) in [
        (rx, "RXD1", !single_uart),
        (tx, "TXD1", !single_uart),
        (capture, "ICP3", timer3),
    ] {
        assert_eq!(
            pin(pad).functions.iter().any(|f| f.name == signal),
            expected,
            "{name} {signal}"
        );
    }
    let expected = if pb {
        149
    } else if timer3 {
        77
    } else if single_uart {
        70
    } else {
        73
    };
    assert_eq!(
        pins.iter()
            .map(|p| p.functions.len().saturating_sub(1))
            .sum::<usize>(),
        expected,
        "{name}"
    );
    assert!(pins.iter().all(|p| p.shape == "line"));
    if pb {
        // DS40001908A section 15.1.2.10 defines seven PCMSK4 bits. Table 6-1 only labels the first two.
        for (port, number) in ["7", "8", "17", "18", "29", "38", "39"].iter().enumerate() {
            let signal = format!("PCINT{}", 32 + port);
            assert!(
                pin(number)
                    .functions
                    .iter()
                    .any(|f| f.name == signal && f.electrical == "input"),
                "{name} {signal}"
            );
        }
    }
}

#[test]
fn atmega164_through_1284_select_package_and_die_specific_functions() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "ATmega164A-C",
                &[
                    ("B2", "MOSI", "bidirectional"),
                    ("D3", "RXD0", "input"),
                    ("F3", "OC2B", "output"),
                ],
            ),
            (
                "ATmega324PA-MC",
                &[
                    ("A2", "SCK", "bidirectional"),
                    ("B6", "XCK1", "bidirectional"),
                    ("B10", "TCK", "input"),
                ],
            ),
            (
                "ATmega644V-10P",
                &[
                    ("16", "INT0", "input"),
                    ("17", "INT1", "input"),
                    ("20", "ICP1", "input"),
                ],
            ),
            (
                "ATmega644P-20M",
                &[("11", "RXD1", "input"), ("12", "TXD1", "output")],
            ),
            (
                "ATmega1284P-A",
                &[
                    ("1", "ICP3", "input"),
                    ("2", "OC3A", "output"),
                    ("3", "OC3B", "output"),
                    ("9", "T3", "input"),
                ],
            ),
            (
                "ATmega324PB-M",
                &[
                    ("3", "OC4B", "output"),
                    ("17", "X8", "output"),
                    ("18", "Y17", "bidirectional"),
                    ("29", "AREF", "passive"),
                    ("39", "PCINT38", "input"),
                ],
            ),
        ],
    )
}
