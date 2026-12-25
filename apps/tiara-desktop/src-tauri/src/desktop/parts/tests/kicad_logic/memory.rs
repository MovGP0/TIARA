use super::Drawing;

pub(super) fn check(body: &Drawing, lib: &str, name: &str) {
    if !lib.starts_with("Memory_") {
        return;
    }
    let pin = |number: &str| {
        body.terminal(number)
            .unwrap_or_else(|| panic!("{name} pad {number}"))
    };
    let signal = |number, label: &str, role: &str| {
        let p = pin(number);
        assert_eq!(p.name, label, "{name} pad {number}");
        assert_eq!(p.electrical, role, "{name} pad {number}");
    };
    let active_low = |number, label: &str| {
        let p = pin(number);
        assert_eq!(p.name, format!("~{{{label}}}"), "{name} pad {number}");
        assert_eq!(p.shape, "inverted", "{name} pad {number}");
    };
    match lib {
        "Memory_EPROM" => {
            assert_eq!(
                body.pins
                    .iter()
                    .filter(|p| p.electrical == "tri_state")
                    .count(),
                8
            );
            match name {
                "27C512PLCC" => signal("25", "~{OE}/VPP", "input"),
                "27C512" | "27512" => signal("22", "~{OE}/VPP", "input"),
                "27C080" => {
                    signal("1", "A19", "input");
                    signal("24", "~{OE}/VPP", "input");
                }
                _ => signal("1", "VPP", "power_in"),
            }
        }
        "Memory_ROM" => {
            let bga = name == "XCF08P";
            let (clk, ce, oe, ceo) = if bga {
                ("B3", "B4", "A3", "D2")
            } else {
                ("3", "10", "8", "13")
            };
            assert_eq!(pin(clk).shape, "clock");
            active_low(ce, "CE");
            signal(oe, "OE/~{RESET}", "bidirectional");
            active_low(ceo, "CEO");
            if bga {
                active_low("H4", "EN_EXT_SEL");
                signal("C2", "CLKOUT", "tri_state");
                signal("H2", "VCCJ", "power_in");
            } else {
                signal("7", "D4/~{CF}", "tri_state");
                signal("20", "VCCINT/NC", "passive");
            }
        }
        "Memory_NVRAM" if name.starts_with("47") || name.starts_with("FM24") => {
            signal("5", "SDA", "bidirectional");
            signal("6", "SCL", "input");
            if name.starts_with("47") {
                signal("1", "VCAP", "passive");
                signal("7", "HS", "input");
            } else {
                signal("7", "WP", "input");
            }
        }
        "Memory_NVRAM" if name.starts_with("MB") || name.starts_with("MR") => {
            active_low("1", "CS");
            signal("2", "SO", "tri_state");
            active_low("3", "WP");
            active_low("7", "HOLD");
            if name.starts_with("MR") {
                signal("9", "EP", "passive");
            }
        }
        "Memory_NVRAM" => {
            check_data_bus(body, name);
            if name.starts_with("FM") {
                active_low("20", "CE");
                active_low("22", "OE");
                active_low("27", "WE");
            } else {
                let (cap, hsb) = match name {
                    "CY14B256LA-SP" => ("1", "46"),
                    "CY14E256LA-ZS" | "CY14B256LA-ZS" => ("30", "44"),
                    "CY14U256LA-BA" | "CY14V256LA-BA" => ("E3", "G2"),
                    _ => ("1", "31"),
                };
                signal(cap, "VCAP", "passive");
                active_low(hsb, "HSB");
                assert_eq!(pin(hsb).electrical, "bidirectional");
            }
        }
        _ => {}
    }
}

fn check_data_bus(body: &Drawing, name: &str) {
    for i in 0..8 {
        let label = format!("DQ{i}");
        assert!(
            body.pins
                .iter()
                .any(|p| p.name == label && p.electrical == "bidirectional"),
            "{name} {label}"
        );
    }
}
