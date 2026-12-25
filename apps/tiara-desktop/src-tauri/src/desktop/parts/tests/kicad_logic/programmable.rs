use super::Drawing;

fn signal(body: &Drawing, name: &str, number: &str, label: &str, role: &str) {
    let pin = body
        .terminal(number)
        .unwrap_or_else(|| panic!("{name} pad {number}"));
    assert_eq!(pin.name, label, "{name} pad {number}");
    assert_eq!(pin.electrical, role, "{name} pad {number}");
}

fn shape(body: &Drawing, name: &str, number: &str, expected: &str) {
    let pin = body
        .terminal(number)
        .unwrap_or_else(|| panic!("{name} pad {number}"));
    assert_eq!(pin.shape, expected, "{name} pad {number}");
}

pub(super) fn check(body: &Drawing, lib: &str, name: &str) {
    let check = |n, label, role| signal(body, name, n, label, role);
    match (lib, name) {
        ("Logic_Programmable", _) => arrays(body, name),
        ("Timer_PLL", _) => pll(body, name),
        ("Logic_LevelTranslator", "NLSV2T244D" | "NLSV2T244DM" | "NLSV2T244MU") => {
            shape(body, name, "4", "inverted");
            check("6", "B2", "tri_state");
            check("7", "B1", "tri_state");
        }
        ("Logic_LevelTranslator", "NCN4555MN") => {
            shape(body, name, "1", "inverted");
            check("7", "SIM_VCC", "power_out");
            check("8", "SIM_I/O", "bidirectional");
            check("15", "I/O", "bidirectional");
            check("17", "GND", "passive");
        }
        ("Logic_LevelTranslator", "LSF0108BQ" | "LSF0108PW" | "FXMA108") => {
            assert_eq!(
                body.pins
                    .iter()
                    .filter(|p| p.electrical == "bidirectional")
                    .count(),
                16
            );
            if name == "FXMA108" {
                shape(body, name, "11", "inverted");
                check("19", "B0", "bidirectional");
            } else {
                check("20", "EN", "input");
                shape(body, name, "20", "line");
                check("18", "B1", "bidirectional");
                if name == "LSF0108BQ" {
                    check("21", "EP", "passive");
                }
            }
        }
        _ => {}
    }
}

fn arrays(body: &Drawing, name: &str) {
    let check = |n, label, role| signal(body, name, n, label, role);
    match name {
        "N82S100" => {
            check("1", "FE", "passive");
            check("10", "F7", "tri_state");
            check("18", "F0", "tri_state");
            shape(body, name, "19", "inverted");
        }
        "PAL16RP8A_Programming" => {
            // Product lines 32 through 63 have CLOCK on 1, OD on 11.
            check("1", "CLK", "input");
            check("11", "OD", "input");
            check("12", "O3", "tri_state");
            check("18", "A0", "input");
            check("19", "L/R", "input");
        }
        "PAL16R8" | "PAL16RP8A" | "PAL20R8xx-P" | "PAL20RS10xNS" => {
            let oe = if name.starts_with("PAL16") {
                "11"
            } else {
                "13"
            };
            shape(body, name, "1", "clock");
            shape(body, name, oe, "inverted");
            let fixed = name == "PAL16R8" || name == "PAL20R8xx-P";
            let outputs = body
                .pins
                .iter()
                .filter(|pin| pin.electrical == "tri_state")
                .collect::<Vec<_>>();
            assert_eq!(outputs.len(), if name == "PAL20RS10xNS" { 10 } else { 8 });
            for pin in outputs {
                assert_eq!(pin.shape, if fixed { "inverted" } else { "line" });
            }
        }
        "PAL20L8" | "PAL16L8" | "PAL20L10xxNS" => {
            let (start, end) = match name {
                "PAL20L8" => (15, 22),
                "PAL16L8" => (12, 19),
                _ => (14, 23),
            };
            for n in start..=end {
                let dedicated = n == start || n == end;
                let id = n - start + 1;
                let label = if dedicated {
                    format!("O{id}")
                } else {
                    format!("I/~{{O{id}}}")
                };
                signal(
                    body,
                    name,
                    &n.to_string(),
                    &label,
                    if dedicated {
                        "tri_state"
                    } else {
                        "bidirectional"
                    },
                );
            }
        }
        "PAL22V10-xxP" | "PALCE22V10x-xxP" => {
            check("1", "I0/CLK", "input");
            check("14", "IO0", "bidirectional");
            check("23", "IO9", "bidirectional");
        }
        "PEEL22CV10AP" | "PEEL22CV10AS" => {
            check("13", "I13", "input");
            check("23", "IO23", "bidirectional");
        }
        "ATF16V8Bxx-xxPU" | "GAL16V8" | "PALCE16V8" => {
            check("1", "I0/CLK", "input");
            check("11", "I9/~{OE}", "input");
            assert_eq!(
                body.pins
                    .iter()
                    .filter(|pin| pin.electrical == "bidirectional")
                    .count(),
                8
            );
        }
        _ => {}
    }
}

fn pll(body: &Drawing, name: &str) {
    let check = |n, label, role| signal(body, name, n, label, role);
    match name {
        "ADF4002BCPZ" | "ADF4002BRUZ" | "ADF4158" => {
            let (clk, resistor, cp) = match name {
                "ADF4002BCPZ" => ("12", "19", "20"),
                "ADF4002BRUZ" => ("11", "1", "2"),
                _ => ("14", "23", "24"),
            };
            shape(body, name, clk, "clock");
            check(resistor, "RSET", "passive");
            check(cp, "CP", "output");
        }
        "ADF4350" | "ADF4351" => {
            check("7", "CPOUT", "output");
            check("19", "TEMP", "output");
            check("25", "LD", "output");
            shape(body, name, "26", "inverted");
            check("33", "GND", "power_in");
        }
        "ICS525-01R" | "ICS525R-02" => {
            shape(body, name, "19", "inverted");
            check("21", "CLK", "tri_state");
            check("22", "REF", "tri_state");
        }
        "CDCVF2505" => assert_eq!(
            body.pins
                .iter()
                .filter(|p| p.electrical == "tri_state")
                .count(),
            5
        ),
        "CS2000-CP" => check("10", "SDA/CDIN", "bidirectional"),
        _ if name.starts_with("Si534") => {
            let large = name.starts_with("Si5345");
            let (shield, oe, serial, gnd) = if large {
                ("7", "11", "18", "65")
            } else {
                ("4", "12", "13", "45")
            };
            check(shield, "X1", "passive");
            check(serial, "SDA/SDIO", "bidirectional");
            check(gnd, "GND", "power_in");
            shape(body, name, oe, "inverted");
            if name.starts_with("Si5342") {
                check("29", "VDDS", "passive");
                check("34", "VDDS", "passive");
                check("30", "LOS0", "output");
                shape(body, name, "30", "inverted");
            } else if !large {
                check("29", "VDDO2", "power_in");
                check("34", "VDDO3", "power_in");
                check("30", "OUT2b", "output");
            }
        }
        _ => {}
    }
}
