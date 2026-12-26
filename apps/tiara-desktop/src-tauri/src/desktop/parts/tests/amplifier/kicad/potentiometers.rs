use tiara_parts::Component;

const LIB: &str = "Potentiometer_Digital";

#[test]
fn kicad_potentiometers_preserve_wipers_and_package_connections() -> Result<(), String> {
    super::check_libraries([(LIB, 65)], check)
}

#[test]
fn kicad_potentiometers_select_spi_or_i2c_on_both_mcp41u83_packages() -> Result<(), String> {
    super::check_functions(
        LIB,
        &[
            (
                "MCP41U83x-xxxx-7N",
                &[
                    ("1", "SDO", "tri_state"),
                    ("2", "SCK", "input"),
                    ("3", "SDI", "input"),
                    ("4", "~{CS}", "input"),
                ],
            ),
            (
                "MCP41U83x-xxxx-ST",
                &[
                    ("2", "SDO", "tri_state"),
                    ("3", "SCK", "input"),
                    ("4", "SDI", "input"),
                    ("5", "~{CS}", "input"),
                ],
            ),
            (
                "MCP41U83x-xxxx-7N",
                &[
                    ("1", "A1", "input"),
                    ("2", "SCL", "input"),
                    ("3", "SDA", "bidirectional"),
                    ("4", "A0", "input"),
                ],
            ),
            (
                "MCP41U83x-xxxx-ST",
                &[
                    ("2", "A1", "input"),
                    ("3", "SCL", "input"),
                    ("4", "SDA", "bidirectional"),
                    ("5", "A0", "input"),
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
        assert_eq!(p.hidden, role == "no_connect", "{name} pad {n}");
    };
    for n in 1..=pins.len() {
        assert_eq!(
            pins.iter().filter(|p| p.number == n.to_string()).count(),
            1,
            "{name} pad {n}"
        );
    }
    let wipers = pins
        .iter()
        .filter(|p| p.name.contains('W') && !p.name.contains("WP") && !p.name.contains("WLAT"))
        .collect::<Vec<_>>();
    let channels =
        if name.starts_with("MCP44") || name.starts_with("AD525") || name.starts_with("X925") {
            4
        } else if name.starts_with("MCP42")
            || name.starts_with("DS1267")
            || matches!(name, "DS1882E" | "AD5282")
        {
            2
        } else {
            1
        };
    assert_eq!(wipers.len(), channels, "{name}");
    assert!(
        wipers
            .iter()
            .all(|w| !w.hidden && w.electrical == "passive"),
        "{name}"
    );
    match name {
        "MCP4441-xxxx-ST" | "MCP4461-xxxx-ST" => {
            verify("14", "~{WP}", "input");
            assert_eq!(pin("14").unit, 5);
            assert!(component.field("Datasheet").ends_with("/22265a.pdf"));
        }
        "MCP4431-xxxx-ST" | "MCP4451-xxxx-ST" => verify("14", "NC", "no_connect"),
        "AD5272BCP" | "AD5274BCP" => {
            verify("11", "EP", "passive");
            assert_ne!(pin("4").position_nm, pin("11").position_nm);
        }
        "DS1267_SOIC" => {
            verify("2", "NC", "no_connect");
            verify("15", "NC", "no_connect");
            verify("14", "SOUT", "passive");
            assert_eq!(
                component.field("Footprint"),
                "Package_SO:SOIC-16W_7.5x10.3mm_P1.27mm"
            );
        }
        "DS1267_TSSOP" => {
            for n in ["2", "8", "9", "12", "18", "19"] {
                verify(n, "NC", "no_connect");
            }
            verify("13", "COUT", "output");
            verify("17", "SOUT", "passive");
        }
        "MCP4251-xxxx-ML" => {
            verify("11", "NC", "passive");
            verify("12", "NC", "passive");
            assert_eq!(pin("3").position_nm, pin("4").position_nm);
        }
        "MCP4251-xxxx-SL" | "MCP4251-xxxx-ST" | "MCP4251-xxxx-P" => verify("11", "NC", "passive"),
        "MCP41U83x-xxxx-7N" => {
            verify("17", "EP", "passive");
            assert!(component.field("Footprint").is_empty());
        }
        "X9118" => {
            verify("2", "NC", "no_connect");
            verify("10", "NC", "no_connect");
        }
        "X9258" => verify("1", "NC", "no_connect"),
        "X9250" => verify("23", "SCK", "input"),
        "AD5293" => {
            verify("13", "SDO", "open_collector");
            verify("14", "RDY", "open_collector");
        }
        _ => {}
    }
}
