use tiara_parts::Component;

pub(super) fn supports(model: &str) -> bool {
    matches!(
        model,
        "165" | "169" | "325" | "329" | "645" | "649" | "3250" | "3290" | "6450" | "6490"
    )
}

pub(super) fn bonds(model: &str, package: &str) -> Option<&'static [&'static [&'static str]]> {
    Some(match package {
        "A" if model.ends_with('0') => &[&["10", "31", "80"], &["11", "32", "81"]],
        "A" => &[&["21", "52"], &["22", "53", "63"]],
        "M" => &[&["21", "52"], &["22", "53", "63", "65"]],
        "MC" => &[&["A28", "B10"], &["A12", "A34", "B25", "EP"]],
        _ => return None,
    })
}

pub(super) fn check(component: &Component, name: &str, model: &str, style: u16) {
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let pin = |number: &str| {
        pins.iter()
            .find(|p| p.number == number)
            .unwrap_or_else(|| panic!("{name} missing pad {number}"))
    };
    let hundred = model.ends_with('0');
    let display = model.contains('9');
    let (contacts, reset, first, clock, pg0, pg2) = if hundred {
        assert_eq!(pin("99").name, "AGND");
        assert_eq!(pin("99").electrical, "power_in");
        (100, "30", "1", "34", "51", "70")
    } else if name.ends_with("MC") {
        assert_eq!(pin("EP").name, "GND");
        (65, "A11", "B1", "A13", "B16", "A23")
    } else {
        let exposed = name.ends_with('M');
        if exposed {
            assert_eq!(pin("65").name, "GND");
        }
        (64 + usize::from(exposed), "20", "1", "24", "33", "43")
    };
    assert_eq!(pins.len(), contacts, "{name}");
    // All eight Port G tables specify an input-only PG5, including when reset is disabled.
    assert_eq!(pin(reset).name, "PG5/~{RESET}");
    assert_eq!(pin(reset).electrical, "input");
    assert_eq!(pin(clock).name, "XTAL1");
    assert_eq!(pin(first).name, if display { "LCDCAP" } else { "NC" });
    assert_eq!(
        component.field("Description").contains("LCD driver"),
        display
    );
    assert_eq!(
        component
            .field("ki_keywords")
            .split_whitespace()
            .any(|k| k == "LCD"),
        display
    );
    assert!(component.field("Description").contains("JTAG"));
    assert!(pins.iter().all(|p| p.shape == "line"));
    let reserved = pins.iter().filter(|p| p.electrical == "no_connect").count();
    assert_eq!(
        reserved,
        usize::from(!display) + if hundred { 19 } else { 0 }
    );
    assert!(
        pins.iter()
            .filter(|p| p.electrical == "no_connect")
            .all(|p| p.hidden && p.functions.is_empty())
    );
    let outputs: Vec<_> = pins
        .iter()
        .flat_map(|p| &p.functions)
        .filter(|f| f.name.starts_with("SEG") || f.name.starts_with("COM"))
        .collect();
    let segments = if hundred { 40 } else { 25 };
    if display {
        assert_eq!(outputs.len(), segments + 4);
        for (prefix, count) in [("SEG", segments), ("COM", 4)] {
            for i in 0..count {
                let signal = format!("{prefix}{i}");
                assert!(
                    outputs
                        .iter()
                        .any(|f| f.name == signal && f.electrical == "output"),
                    "{name} {signal}"
                );
            }
        }
        // 8284F figures 1-1 and 1-2 put SEG4 on PG2 in both packages.
        let line = if hundred { "SEG18" } else { "SEG14" };
        assert!(pin(pg0).functions.iter().any(|f| f.name == line));
        assert!(pin(pg2).functions.iter().any(|f| f.name == "SEG4"));
    } else {
        assert!(outputs.is_empty());
    }
    let count = 54 + if hundred { 15 } else { 0 } + outputs.len();
    assert_eq!(
        pins.iter()
            .map(|p| p.functions.len().saturating_sub(1))
            .sum::<usize>(),
        count,
        "{name}"
    );
}

#[test]
fn lcd_and_non_lcd_variants_keep_their_own_routes_on_reload() -> Result<(), String> {
    super::super::check_functions(
        super::LIB,
        &[
            (
                "ATmega165P-16A",
                &[
                    ("20", "~{RESET}", "input"),
                    ("23", "TOSC2", "output"),
                    ("24", "TOSC1", "input"),
                    ("6", "USCK", "bidirectional"),
                ],
            ),
            (
                "ATmega169PA-MC",
                &[
                    ("A11", "~{RESET}", "input"),
                    ("A23", "SEG4", "output"),
                    ("B16", "SEG14", "output"),
                    ("B24", "COM0", "output"),
                ],
            ),
            (
                "ATmega329P-20M",
                &[
                    ("18", "SEG24", "output"),
                    ("43", "SEG4", "output"),
                    ("51", "COM0", "output"),
                ],
            ),
            (
                "ATmega3290PA-A",
                &[
                    ("41", "PCINT30", "input"),
                    ("51", "SEG18", "output"),
                    ("84", "SEG39", "output"),
                    ("78", "COM0", "output"),
                ],
            ),
            (
                "ATmega6450-16A",
                &[
                    ("30", "~{RESET}", "input"),
                    ("34", "TOSC1", "input"),
                    ("41", "PCINT30", "input"),
                    ("84", "PCINT20", "input"),
                ],
            ),
        ],
    )
}
