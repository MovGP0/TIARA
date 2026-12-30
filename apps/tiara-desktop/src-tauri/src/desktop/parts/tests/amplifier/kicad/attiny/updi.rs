use tiara_parts::Component;

fn pad_order(model: &str, case: &str) -> &'static str {
    match (model.as_bytes().last(), case) {
        (Some(b'2'), "SS") => "VDD PA6 PA7 PA1 PA2 PA0 PA3 GND",
        (Some(b'4'), "SS" | "X") => "VDD PA4 PA5 PA6 PA7 PB3 PB2 PB1 PB0 PA0 PA1 PA2 PA3 GND",
        (Some(b'6'), "S" | "X") => {
            "VDD PA4 PA5 PA6 PA7 PB5 PB4 PB3 PB2 PB1 PB0 PC0 PC1 PC2 PC3 PA0 PA1 PA2 PA3 GND"
        }
        (Some(b'6'), "M") => {
            "PA2 PA3 GND VDD PA4 PA5 PA6 PA7 PB5 PB4 PB3 PB2 PB1 PB0 PC0 PC1 PC2 PC3 PA0 PA1 GND"
        }
        (Some(b'7'), "M") => {
            "PA2 PA3 GND VDD PA4 PA5 PA6 PA7 PB7 PB6 PB5 PB4 PB3 PB2 PB1 PB0 PC0 PC1 PC2 PC3 PC4 PC5 PA0 PA1 GND"
        }
        _ => panic!("Unknown UPDI package {model}-{case}"),
    }
}

pub(super) fn check(component: &Component, name: &str, style: u16, model: &str, case: &str) {
    let order = pad_order(model, case);
    let pins: Vec<_> = component
        .pins
        .iter()
        .filter(|pin| pin.style == style)
        .collect();
    assert_eq!(pins.len(), order.split_whitespace().count(), "{name}");
    for (index, port) in order.split_whitespace().enumerate() {
        let pad = (index + 1).to_string();
        let pin = pins
            .iter()
            .find(|p| p.number == pad)
            .unwrap_or_else(|| panic!("{name} missing pad {pad}"));
        let ep = case == "M" && index + 1 == pins.len();
        let role = match port {
            "GND" if ep => "passive",
            "GND" | "VDD" => "power_in",
            _ => "bidirectional",
        };
        assert_eq!(pin.name.rsplit('/').next(), Some(port), "{name} {pad}");
        assert_eq!(pin.hidden, ep);
        assert_eq!(pin.shape, "line");
        assert_eq!(pin.electrical, role, "{name} {pad}");
    }
    let has = |port: &str, signal: &str, role: &str| {
        pins.iter().any(|p| {
            p.name.rsplit('/').next() == Some(port)
                && p.functions
                    .iter()
                    .any(|f| f.name == signal && f.electrical == role)
        })
    };
    let series = &model[model.len() - 2..];
    let two = series.starts_with('2');
    let dual_adc = matches!(model, "1614" | "1616" | "1617" | "3216" | "3217");
    let touch = dual_adc || matches!(model, "814" | "816" | "817");
    assert!(has("PA0", "UPDI", "bidirectional"));
    assert!(has("PA0", "~{RESET}", "input"));
    assert_eq!(has("PA0", "ADC0_AIN0", "input"), !two);
    assert_eq!(
        has("PB4", "~{RESET}", "input"),
        matches!(series, "26" | "27")
    );
    assert_eq!(
        has("PB3", "TOSC1", "input"),
        !series.starts_with('0') && !series.ends_with('2')
    );
    assert_eq!(has("PA1", "MSPIM1_MOSI", "output"), two);
    assert_eq!(
        has("PA6", "SPI0_MOSI", "bidirectional"),
        matches!(
            model,
            "202" | "402" | "212" | "412" | "204" | "404" | "214" | "414"
        )
    );
    assert_eq!(has("PA4", "ADC1_AIN0", "input"), dual_adc);
    // Errata DS80000933D and DS80000934B exclude external reference on the smaller 1-series parts.
    assert_eq!(has("PA5", "VREFA", "input"), two || dual_adc);
    // PTC table 32-1 distinguishes X drive from bidirectional Y sensing.
    assert_eq!(has("PA4", "PTC_X0", "output"), touch);
    assert_eq!(has("PA4", "PTC_Y0", "bidirectional"), touch);
    assert!(!has("PB2", "PTC_SHIELD", "output"));
}

#[test]
fn updi_touch_and_serial_routes_survive_reload() -> Result<(), String> {
    super::super::check_functions(
        super::LIB,
        &[
            (
                "ATtiny202-SS",
                &[
                    ("4", "SPI0_MOSI", "bidirectional"),
                    ("5", "SPI0_MISO", "bidirectional"),
                    ("6", "UPDI", "bidirectional"),
                ],
            ),
            (
                "ATtiny1614-SS",
                &[
                    ("2", "ADC1_AIN0", "input"),
                    ("3", "VREFA", "input"),
                    ("6", "TOSC1", "input"),
                ],
            ),
            (
                "ATtiny426-M",
                &[("10", "~{RESET}", "input"), ("17", "MSPIM1_MOSI", "output")],
            ),
            (
                "ATtiny3217-M",
                &[
                    ("5", "PTC_Y0", "bidirectional"),
                    ("12", "PTC_X13", "output"),
                    ("23", "UPDI", "bidirectional"),
                ],
            ),
        ],
    )
}
