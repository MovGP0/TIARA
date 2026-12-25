use super::Drawing;

fn signal(body: &Drawing, name: &str, number: &str, label: &str, role: &str) {
    let pin = body
        .terminal(number)
        .unwrap_or_else(|| panic!("{name} pad {number}"));
    assert_eq!(pin.name, label, "{name} pad {number}");
    assert_eq!(pin.electrical, role, "{name} pad {number}");
}

pub(super) fn check(body: &Drawing, lib: &str, name: &str) {
    let pin = |number, label, role| signal(body, name, number, label, role);
    match lib {
        "Memory_UniqueID" => {
            if name == "DS2401Z" {
                // KiCad numbers the three leads 1,2,3 and the tab 4.
                // The manufacturer's top view labels the same leads 2,4,3 and the tab 1.
                pin("1", "DQ", "bidirectional");
                pin("2", "GND", "power_in");
                pin("4", "GND", "passive");
                assert!(body.has_stacks());
            } else {
                pin("1", "GND", "power_in");
                pin("2", "DQ", "bidirectional");
            }
        }
        "Interface_CurrentLoop" if name == "XTR111AxDGQ" => {
            pin("2", "IS", "output");
            pin("7", "SET", "input");
            pin("8", "~{EF}", "open_collector");
            pin("9", "OD", "input");
            pin("11", "GND", "passive");
            assert!(body.terminal("8").is_some_and(|p| p.shape == "inverted"));
            assert!(body.terminal("9").is_some_and(|p| p.shape == "line"));
        }
        "Interface_CurrentLoop" => {
            pin("1", "VREF", "power_out");
            pin("4", "IO", "output");
            pin("5", "E", "input");
            pin("7", "V+", "power_in");
            pin("8", "VREG", "power_out");
        }
        "Timer_RTC" => clock(body, name),
        _ => {}
    }
}

fn clock(body: &Drawing, name: &str) {
    let pin = |number, label, role| signal(body, name, number, label, role);
    match name {
        "M41T62Q" => {
            pin("3", "VSS", "passive");
            pin("5", "VSS", "power_in");
            pin("11", "~{IRQ}/OUT", "open_collector");
            pin("17", "EP/VSS", "power_in");
            assert!(body.has_stacks());
        }
        "PCA2131" => {
            pin("14", "BBS", "power_out");
            assert!(body.terminal("17").is_none());
        }
        "PCF8523TK" => {
            pin("4", "VSS", "power_in");
            assert!(body.terminal("9").is_none() && !body.has_stacks());
        }
        "PCF8523TS" => pin("13", "~{INT1}/CLKOUT", "open_collector"),
        "PCF8563T" | "PCF8563TS" => {
            pin("3", "~{INT}", "open_collector");
            pin("7", "CLKOUT", "open_collector");
        }
        "PCF85063ATL" => {
            pin("4", "~{INT}", "open_collector");
            pin("9", "CLKOUT", "output");
        }
        "PCF85263AT" | "PCF85263ATT" | "PCF85363ATT" => pin("7", "~{INTA}/CLK", "open_collector"),
        "PCF85263ATL" | "PCF85263ATT1" | "PCF85363ATT1" => {
            pin("4", "TS/CLK/~{INTB}", "bidirectional");
            pin("8", "CLK", "output");
            pin("9", "~{INTA}/CLK", "open_collector");
        }
        "DS3231M" | "DS3231MZ" | "DS3232M" => {
            pin(
                "1",
                "32kHz",
                if name == "DS3232M" {
                    "output"
                } else {
                    "open_collector"
                },
            );
            pin("4", "~{RST}", "bidirectional");
            if name == "DS3231M" {
                for n in 5..=12 {
                    signal(body, name, &n.to_string(), "GND", "passive");
                }
                pin("13", "GND", "power_in");
            }
        }
        "DS1602" => {
            pin("1", "RST", "input");
            assert!(body.terminal("1").is_some_and(|p| p.shape == "line"));
        }
        "BQ32000" | "BQ32002" => pin("2", "OSCO", "output"),
        "RX8901CE" => {
            pin("2", "VOUT", "power_out");
            pin("4", "FOUT/EVIN3", "bidirectional");
            pin("6", "EVIN1", "input");
            pin("10", "EVIN2/FOE", "input");
        }
        "MCP7940N-xMNY" => pin("9", "EP", "passive"),
        _ if name.starts_with("MCP795") => pin("7", "SO", "tri_state"),
        _ if name.starts_with("DS1302") => pin("3", "X2", "output"),
        _ if name.starts_with("DS1307") => pin("2", "X2", "output"),
        _ if name.starts_with("AB") => {
            pin("14", "AF", "output");
            pin(
                "17",
                "VSS",
                if name.ends_with("15") {
                    "power_in"
                } else {
                    "passive"
                },
            );
        }
        "RV-1805-C3" => pin("8", "PSW", "open_collector"),
        "RV-3028-C7" => pin("8", "EVI", "input"),
        "RV-8523-C3" => pin("6", "~{INT2}", "open_collector"),
        _ => {}
    }
}
