use super::Drawing;

// Check the package numbers independently of the order in which KiCad draws the pins.
pub(super) fn check(body: &Drawing, lib: &str, name: &str, unit: u16) {
    let pin = |n: &str| {
        body.terminal(n)
            .unwrap_or_else(|| panic!("{lib}:{name} unit {unit} pad {n}"))
    };
    let edge = |n: &str, shape: &str| assert_eq!(pin(n).shape, shape, "{name} pad {n}");
    let role = |n: &str, kind: &str| assert_eq!(pin(n).electrical, kind, "{name} pad {n}");
    match (lib, name) {
        ("4xxx_IEEE", "4027") => {
            let (clock, q, nq) = if unit == 2 {
                ("13", "15", "14")
            } else {
                ("3", "1", "2")
            };
            edge(clock, "clock");
            edge(q, "line");
            edge(nq, "inverted");
        }
        ("4xxx_IEEE", "4046") => {
            role("4", "output");
            role("9", "input");
            role("13", "tri_state");
            role("15", "passive");
        }
        ("4xxx_IEEE", "4528" | "4538") => {
            assert_eq!(pin("8").name, "VSS");
            role("8", "power_in");
            role("16", "power_in");
        }
        ("4xxx_IEEE", "4529") => {
            for n in ["1", "15"] {
                role(n, "input");
                edge(n, "line");
            }
            for n in ["2", "3", "4", "5", "9", "10", "11", "12", "13", "14"] {
                role(n, "passive");
            }
        }
        ("74xx_IEEE", "74125" | "74425") => {
            let (enable, output) =
                [("1", "3"), ("4", "6"), ("10", "8"), ("13", "11")][usize::from(unit) - 1];
            edge(enable, "inverted");
            role(output, "tri_state");
        }
        ("74xx_IEEE", "74278") => {
            for (n, signal) in [("4", "P0"), ("5", "P1"), ("6", "Y4")] {
                assert_eq!(pin(n).name, signal);
                edge(n, "line");
                role(n, if n == "4" { "input" } else { "output" });
            }
            assert_ne!(pin("5").position_nm, pin("6").position_nm);
        }
        ("74xx_IEEE", "7496") => {
            edge("1", "clock");
            edge("16", "inverted");
            role("5", "power_in");
            role("12", "power_in");
        }
        ("74xx_IEEE", "74LS396") => {
            edge("7", "clock");
            edge("15", "inverted");
        }
        ("74xx_IEEE", "74LS594" | "74LS599" | "74LS597") => {
            for n in ["11", "12"] {
                edge(n, "clock");
            }
            for n in ["10", "13"] {
                edge(n, "inverted");
            }
            role("9", "output");
            let parallel = match name {
                "74LS597" => "input",
                "74LS599" => "open_collector",
                _ => "output",
            };
            for n in ["15", "1", "2", "3", "4", "5", "6", "7"] {
                role(n, parallel);
            }
        }
        ("74xx", _) => check_bus(body, name, unit),
        _ => {}
    }
}

fn check_bus(body: &Drawing, name: &str, unit: u16) {
    let pin = |n: &str| {
        body.terminal(n)
            .unwrap_or_else(|| panic!("{name} unit {unit} pad {n}"))
    };
    let count = |kind: &str| {
        body.pins
            .iter()
            .filter(|p| !p.hidden && p.electrical == kind)
            .count()
    };
    let low = |n: &str| assert_eq!(pin(n).shape, "inverted", "{name} pad {n}");
    match name {
        "74LS322" | "74LS323" => {
            assert_eq!(count("bidirectional"), 8);
            let (clock, enables) = if name == "74LS322" {
                ("11", &["1", "8", "9", "18"][..])
            } else {
                ("12", &["2", "3", "9"][..])
            };
            assert_eq!(pin(clock).shape, "clock");
            for n in enables {
                low(n);
            }
        }
        "74LS629" => {
            let (n, supply) = match unit {
                1 => ("15", "OSC_VCC"),
                2 => ("8", "OSC_GND"),
                _ => ("16", "VCC"),
            };
            assert_eq!(pin(n).name, supply);
            assert_eq!(pin(n).electrical, "power_in");
            if unit < 3 {
                low(if unit == 1 { "6" } else { "11" });
            }
        }
        "74VHC9164FT" => {
            assert_eq!(count("bidirectional"), 8);
            low("2");
            assert_eq!(pin("4").shape, "clock");
            assert_eq!(pin("15").name, "Q8C");
        }
        "74ALVC164245" | "SN74ALVC164245DGG" | "SN74ALVC164245DL" | "MC74LCX16245DT" => {
            assert_eq!(count("bidirectional"), 32);
            low("48");
            low("25");
            let (a, b) = match name {
                "74ALVC164245" => ("1A0", "1B0"),
                "MC74LCX16245DT" => ("A0", "B0"),
                _ => ("1A1", "1B1"),
            };
            assert_eq!(pin("47").name, a);
            assert_eq!(pin("2").name, b);
            if name != "MC74LCX16245DT" {
                for n in ["7", "18"] {
                    assert_eq!(pin(n).name, "VCCB");
                }
                for n in ["31", "42"] {
                    assert_eq!(pin(n).name, "VCCA");
                }
            }
        }
        "SN74AVC16827DGGR" => {
            assert_eq!(count("tri_state"), 20);
            for n in ["1", "28", "29", "56"] {
                low(n);
            }
        }
        "74CBTLV16212" => {
            assert_eq!(count("passive"), 48);
            for n in ["1", "55", "56"] {
                assert_eq!(pin(n).shape, "line");
            }
        }
        "SN74CB3Q3384ADBQ" | "SN74CB3Q3384APW" => {
            assert_eq!(count("passive"), 20);
            low("1");
            low("13");
        }
        _ if name.contains("16210") => {
            assert_eq!(count("passive"), 40);
            low("47");
            low("48");
        }
        _ => {}
    }
}
