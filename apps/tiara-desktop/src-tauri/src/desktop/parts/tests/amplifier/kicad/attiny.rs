use tiara_parts::Component;

mod parallel;
mod programming;
mod updi;

const LIB: &str = "MCU_Microchip_ATtiny";

fn package(name: &str) -> (&str, &str) {
    let (model, grade) = name
        .strip_prefix("ATtiny")
        .and_then(|n| n.split_once('-'))
        .unwrap_or_else(|| panic!("Invalid ATtiny model {name}"));
    (
        model.trim_end_matches(char::is_alphabetic),
        grade.trim_start_matches(|c: char| c.is_ascii_digit()),
    )
}

pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    if !name.starts_with("ATtiny") {
        return None;
    }
    match package(name) {
        ("13", "MM") => Some(&[&["5", "11"]]),
        ("13" | "25" | "43" | "45" | "85" | "1634", "M")
        | ("24" | "44" | "84" | "441" | "841" | "2313" | "4313", "M" | "MM")
        | ("20" | "40", "MM") => Some(&[&["8", "21"]]),
        ("261" | "461" | "861", "M") => Some(&[&["5", "33"]]),
        ("20" | "24" | "44" | "84", "CC") => Some(&[&["D2", "D3"]]),
        (
            "406" | "806" | "1606" | "416" | "816" | "1616" | "426" | "826" | "1626" | "3226",
            "M",
        ) => Some(&[&["3", "21"]]),
        (
            "807" | "1607" | "417" | "817" | "1617" | "3217" | "427" | "827" | "1627" | "3227",
            "M",
        ) => Some(&[&["3", "25"]]),
        ("26", "P" | "S") => Some(&[&["6", "16"]]),
        ("26" | "48" | "88" | "828", "M") => Some(&[&["5", "21", "33"]]),
        ("28", "A") => Some(&[&["4", "18"], &["5", "21"]]),
        ("28", "M") => Some(&[&["4", "18"], &["5", "21", "33"]]),
        ("28", "P") => Some(&[&["7", "20"], &["8", "22"]]),
        ("48" | "88" | "828", "A") => Some(&[&["5", "21"]]),
        ("48" | "88", "MM") => Some(&[&["4", "18", "29"]]),
        ("48" | "88", "P") => Some(&[&["8", "22"]]),
        ("48" | "88", "CC") => Some(&[&["C1", "C6"]]),
        ("87" | "167", "M") => Some(&[&["21", "33"]]),
        _ => None,
    }
}

#[test]
fn attiny_package_and_port_wiring_match_both_styles() -> Result<(), String> {
    super::check_libraries([(LIB, 222)], check)
}

fn check(component: &Component, name: &str, style: u16) {
    let (model, case) = package(name);
    if matches!(
        model,
        "26" | "28" | "43" | "48" | "88" | "87" | "167" | "441" | "841" | "828" | "1634"
    ) {
        parallel::check(component, name, style, model, case);
        return;
    }
    if component
        .pins
        .iter()
        .any(|p| p.functions.iter().any(|f| f.name == "UPDI"))
    {
        updi::check(component, name, style, model, case);
        return;
    }
    if !matches!(model, "13" | "25" | "45" | "85" | "24" | "44" | "84") {
        programming::check(component, name, style, model, case);
        return;
    }
    check_classic(component, name, style, model, case);
}

fn check_classic(component: &Component, name: &str, style: u16, model: &str, case: &str) {
    let dual_port = matches!(model, "24" | "44" | "84");
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let pin = |pad: &str| {
        pins.iter()
            .find(|p| p.number == pad)
            .unwrap_or_else(|| panic!("{name} missing pad {pad}"))
    };
    let ports = match (dual_port, case) {
        (true, "CC") => "PA5 PA6 PB2 PA4 PA7 PB1 PB3 PA3 PA2 PA1 PB0 PA0 GND GND VCC",
        (true, "MM" | "M") => {
            "PA4 PA3 PA2 PA1 PA0 NC NC GND VCC NC PB0 PB1 PB3 PB2 PA7 PA6 NC NC NC PA5 GND"
        }
        (true, "P" | "SS") => "VCC PB0 PB1 PB3 PB2 PA7 PA6 PA5 PA4 PA3 PA2 PA1 PA0 GND",
        (false, "M") => "PB5 PB3 NC NC PB4 NC NC GND NC NC PB0 PB1 NC PB2 VCC NC NC NC NC NC GND",
        (false, "MM") => "PB5 PB3 NC PB4 GND PB0 PB1 NC PB2 VCC GND",
        (false, "P" | "S" | "SS" | "X") => "PB5 PB3 PB4 GND PB0 PB1 PB2 VCC",
        _ => panic!("{name} unexpected case"),
    };
    assert_eq!(pins.len(), ports.split_whitespace().count(), "{name}");
    for (i, port) in ports.split_whitespace().enumerate() {
        // DS40002269A, table 1-1. Position A1 is unpopulated.
        let pad = if case == "CC" {
            [
                "A2", "A3", "A4", "B1", "B2", "B3", "B4", "C1", "C2", "C3", "C4", "D1", "D2", "D3",
                "D4",
            ][i]
                .to_owned()
        } else {
            (i + 1).to_string()
        };
        let p = pin(&pad);
        assert_eq!(p.name.rsplit('/').next(), Some(port), "{name} {pad}");
        let role = match port {
            "NC" => "no_connect",
            "GND" if matches!(pad.as_str(), "11" | "21" | "D3") => "passive",
            "GND" | "VCC" => "power_in",
            _ => "bidirectional",
        };
        assert_eq!(p.electrical, role, "{name} {pad}");
        assert_eq!(p.shape, "line");
        assert_eq!(p.hidden, matches!(role, "no_connect" | "passive"));
    }
    let alternate = |port: &str, signal: &str, role: &str| {
        assert!(
            pins.iter().any(|p| p.name.rsplit('/').next() == Some(port)
                && p.functions
                    .iter()
                    .any(|f| f.name == signal && f.electrical == role)),
            "{name} {port} {signal}"
        );
    };
    let reset = if dual_port { "PB3" } else { "PB5" };
    alternate(reset, "~{RESET}", "input");
    alternate(reset, "dW", "bidirectional");
    let count = if dual_port {
        alternate("PA7", "OC0B", "output");
        alternate("PA7", "ICP1", "input");
        alternate("PA6", "SDA", "bidirectional");
        alternate("PA4", "SCK", "input");
        alternate("PB2", "CKOUT", "output");
        56
    } else {
        // DS40002307A figure 1-1 puts all four ADC channels on port B.
        for (port, signal) in [
            ("PB5", "ADC0"),
            ("PB2", "ADC1"),
            ("PB4", "ADC2"),
            ("PB3", "ADC3"),
        ] {
            alternate(port, signal, "input");
        }
        if model == "13" {
            alternate("PB1", "INT0", "input");
            30
        } else {
            alternate("PB2", "INT0", "input");
            for (p, s) in [
                ("PB0", "~{OC1A}"),
                ("PB1", "OC1A"),
                ("PB3", "~{OC1B}"),
                ("PB4", "OC1B"),
            ] {
                alternate(p, s, "output");
            }
            46
        }
    };
    assert_eq!(
        pins.iter()
            .map(|p| p.functions.len().saturating_sub(1))
            .sum::<usize>(),
        count,
        "{name}"
    );
    assert_eq!(
        component.field("Description").contains("ATtiny15"),
        model == "25"
    );
}

#[test]
fn attiny_programming_and_timer_assignments_survive_reload() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "ATtiny13A-MM",
                &[
                    ("1", "ADC0", "input"),
                    ("2", "ADC3", "input"),
                    ("4", "ADC2", "input"),
                    ("9", "ADC1", "input"),
                ],
            ),
            (
                "ATtiny13V-10M",
                &[
                    ("11", "SDI", "input"),
                    ("12", "SII", "input"),
                    ("14", "SDO", "output"),
                    ("2", "SCI", "input"),
                ],
            ),
            (
                "ATtiny45-20X",
                &[
                    ("5", "~{OC1A}", "output"),
                    ("6", "OC1A", "output"),
                    ("2", "~{OC1B}", "output"),
                    ("3", "OC1B", "output"),
                ],
            ),
            (
                "ATtiny85V-10P",
                &[
                    ("1", "dW", "bidirectional"),
                    ("5", "SDA", "bidirectional"),
                    ("7", "SCL", "bidirectional"),
                ],
            ),
            (
                "ATtiny84A-CC",
                &[
                    ("A2", "MISO", "output"),
                    ("A3", "MOSI", "input"),
                    ("B1", "SCK", "input"),
                    ("B2", "ICP1", "input"),
                    ("B4", "~{RESET}", "input"),
                ],
            ),
            (
                "ATtiny24V-10SS",
                &[
                    ("13", "Prog_enable[0]", "input"),
                    ("11", "Prog_enable[2]", "input"),
                    ("9", "SDO", "output"),
                ],
            ),
        ],
    )
}
