use tiara_parts::Component;

pub(super) fn supports(model: &str) -> bool {
    matches!(model, "162" | "8515" | "8535")
}

pub(super) fn bonds(model: &str, package: &str) -> Option<&'static [&'static [&'static str]]> {
    Some(match (model, package) {
        ("162", "A") => &[&["6", "17", "38"], &["16", "28", "39"]],
        ("162", "M") => &[&["6", "17", "38"], &["16", "28", "39", "45"]],
        ("8515", "M") => &[&["16", "45"]],
        // The extra ground by AREF on the 8535 has a connection of its own.
        ("8535", "A") => &[&["5", "17", "38"], &["6", "18", "39"]],
        ("8535", "M") => &[&["5", "17", "38"], &["6", "18", "39", "45"]],
        ("8535", "J") => &[&["11", "23", "44"], &["1", "12", "24"]],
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
    let dip = name.ends_with('P');
    let plcc = name.ends_with('J');
    let exposed = name.ends_with('M');
    let (reset, pb0, ground) = if dip {
        ("9", "1", "31")
    } else if plcc {
        ("10", "2", "34")
    } else {
        ("4", "40", "28")
    };
    assert_eq!(
        pins.len(),
        if dip { 40 } else { 44 + usize::from(exposed) },
        "{name}"
    );
    assert_eq!(pin(reset).name, "~{RESET}");
    assert_eq!(pin(reset).electrical, "input");
    assert_eq!(pin(pb0).name, "PB0");
    assert_eq!(
        pin(pb0)
            .functions
            .iter()
            .any(|f| f.name == "clkI/O" && f.electrical == "output"),
        model == "162"
    );
    if exposed {
        assert_eq!(pin("45").name, "GND");
    }
    if model == "8535" {
        assert_eq!(pin(ground).name, "GND");
        assert_eq!(pin(ground).electrical, "power_in");
        assert!(!pin(ground).hidden);
    }
    let nc = if model == "8515" && !dip {
        if plcc {
            &["1", "12", "23", "34"][..]
        } else {
            &["6", "17", "28", "39"][..]
        }
    } else {
        &[]
    };
    for p in &pins {
        assert_eq!(p.shape, "line");
        assert_eq!(
            p.electrical == "no_connect",
            nc.contains(&p.number.as_str()),
            "{name} {}",
            p.number
        );
        if p.electrical == "no_connect" {
            assert!(p.hidden && p.functions.is_empty());
        }
    }
    let count = match model {
        "162" => 67,
        "8515" => 37,
        "8535" => 31,
        _ => unreachable!(),
    };
    assert_eq!(
        pins.iter()
            .map(|p| p.functions.len().saturating_sub(1))
            .sum::<usize>(),
        count,
        "{name}"
    );
}

#[test]
fn bus_and_adc_routes_survive_reload() -> Result<(), String> {
    super::super::check_functions(
        super::LIB,
        &[
            (
                "ATmega162V-8M",
                &[
                    ("40", "clkI/O", "output"),
                    ("10", "OC3A", "output"),
                    ("37", "AD0", "bidirectional"),
                    ("24", "TDO", "output"),
                ],
            ),
            (
                "ATmega8515-16J",
                &[
                    ("13", "TXD", "output"),
                    ("35", "ICP", "input"),
                    ("18", "~{WR}", "output"),
                ],
            ),
            (
                "ATmega8535L-8A",
                &[
                    ("37", "ADC0", "input"),
                    ("19", "SCL", "bidirectional"),
                    ("26", "TOSC2", "output"),
                ],
            ),
            (
                "ATmega8535-16P",
                &[
                    ("21", "OC2", "output"),
                    ("29", "TOSC2", "output"),
                    ("40", "ADC0", "input"),
                ],
            ),
        ],
    )
}
