use tiara_parts::Component;

const LIB: &str = "MCU_Microchip_AVR_Dx";

// KiCad stacks repeated power contacts at a single connection. DB parts
// keep the analog return and PORTC supply on their own terminals.
pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    let model = name
        .strip_prefix("AVR")?
        .trim_start_matches(|c: char| c.is_ascii_digit());
    Some(match model {
        "DA28x-xSO" | "DA28x-xSS" | "DA28x-xSP" => &[&["15", "21"]],
        "DA32x-xPT" => &[&["19", "29"]],
        "DA32x-xRXB" => &[&["19", "29", "33"]],
        "DB32x-xRXB" => &[&["29", "33"]],
        "DA48x-xPT" => &[&["14", "42"], &["15", "29", "43"]],
        "DA48x-x6LX" => &[&["14", "42"], &["15", "29", "43", "49"]],
        "DB48x-xPT" => &[&["15", "43"]],
        "DB48x-x6LX" => &[&["15", "43", "49"]],
        "DA64x-xPT" => &[&["6", "20", "56"], &["7", "21", "35", "57"]],
        "DA64x-xMR" => &[&["6", "20", "56"], &["7", "21", "35", "57", "65"]],
        "DB64x-xPT" => &[&["6", "56"], &["7", "21", "57"]],
        "DB64x-xMR" => &[&["6", "56"], &["7", "21", "57", "65"]],
        _ => return None,
    })
}

#[test]
fn kicad_avr_dx_keep_reset_programming_and_supply_wiring() -> Result<(), String> {
    super::check_libraries([(LIB, 50)], check)
}

#[test]
fn kicad_avr_dx_select_package_specific_peripherals() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "AVR128DA28x-xSP",
                &[
                    ("22", "PTC_X0/Y0", "bidirectional"),
                    ("24", "TWI0_SDA", "bidirectional"),
                    ("18", "~{RESET}", "input"),
                ],
            ),
            (
                "AVR32DA28x-xSO",
                &[
                    ("22", "USART0_TXD", "output"),
                    ("23", "USART0_RXD", "input"),
                    ("2", "SPI1_MOSI", "bidirectional"),
                ],
            ),
            (
                "AVR64DB28x-xSS",
                &[
                    ("7", "OP0INP", "input"),
                    ("8", "OP0OUT", "output"),
                    ("9", "OP0INN", "input"),
                ],
            ),
            (
                "AVR64DA64x-xPT",
                &[("50", "PF6", "input"), ("55", "TCB4_WO", "output")],
            ),
            (
                "AVR128DB64x-xMR",
                &[
                    ("24", "TCB4_WO", "output"),
                    ("48", "AIN20", "input"),
                    ("62", "XTALHF1", "input"),
                ],
            ),
        ],
    )
}

fn check(component: &Component, name: &str, style: u16) {
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let pin = |n: &str| {
        pins.iter()
            .find(|p| p.number == n)
            .unwrap_or_else(|| panic!("{name} pad {n}"))
    };
    let verify = |n: &str, label: &str, role: &str| {
        let p = pin(n);
        assert_eq!(p.name, label, "{name} pad {n}");
        assert_eq!(p.electrical, role, "{name} pad {n}");
        assert!(!p.hidden, "{name} pad {n}");
    };
    let (leads, reset, updi, secondary) = if name.contains("28x-") {
        (28, "18", "19", "6")
    } else if name.contains("32x-") {
        (32, "26", "27", "10")
    } else if name.contains("48x-") {
        (48, "40", "41", "14")
    } else {
        (64, "50", "51", "20")
    };
    let ep = name.ends_with("-xRXB") || name.ends_with("-x6LX") || name.ends_with("-xMR");
    assert_eq!(pins.len(), leads + usize::from(ep), "{name}");
    verify(reset, "~{RESET}/PF6", "input");
    verify(updi, "UPDI", "bidirectional");
    if name.contains("DB") {
        verify(secondary, "VDDIO2", "power_in");
    } else {
        assert!(!pins.iter().any(|p| p.name == "VDDIO2"));
    }
    // Table 2 in the DA and DB family datasheets gives these counts
    // by package, independently of Flash capacity.
    let db = name.contains("DB");
    let (adc, touch, opamps) = match leads {
        28 => (if db { 9 } else { 10 }, 18, 2),
        32 => (if db { 13 } else { 14 }, 22, 2),
        48 => (18, 32, 3),
        _ => (22, 46, 3),
    };
    let functions = pins.iter().flat_map(|p| &p.functions);
    assert_eq!(
        functions
            .clone()
            .filter(|f| f.name.starts_with("AIN"))
            .count(),
        adc,
        "{name}"
    );
    assert_eq!(
        functions
            .clone()
            .filter(|f| f.name.starts_with("PTC_X"))
            .count(),
        if db { 0 } else { touch },
        "{name}"
    );
    assert_eq!(
        functions
            .filter(|f| f.name.starts_with("OP") && f.name.ends_with("OUT"))
            .count(),
        if db { opamps } else { 0 },
        "{name}"
    );
    // DS40002228B lists four TCB instances for 48 pins. Only 64-pin
    // variants can route the fifth timer to PC6.
    let has_timer = pins
        .iter()
        .flat_map(|p| &p.functions)
        .any(|f| f.name == "TCB4_WO");
    assert_eq!(has_timer, leads == 64, "{name}");
}
