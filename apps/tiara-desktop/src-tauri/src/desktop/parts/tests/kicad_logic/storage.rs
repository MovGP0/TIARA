use super::{Drawing, Geometry};

// The IEEE library shares power pins between units and sometimes uses a
// different pin order from the corresponding 4xxx or 74xx drawing.
pub(super) fn check(body: &Drawing, lib: &str, name: &str, unit: u16) {
    let iec = body.style_name == "IEC 60617";
    let pin = |n: &str| {
        body.terminal(n)
            .unwrap_or_else(|| panic!("{lib} {name} unit {unit} pin {n}"))
    };
    let label = |v: &str| {
        body.artwork
            .graphics
            .iter()
            .any(|g| matches!(&g.geometry, Geometry::Text { label } if label.value == v))
    };
    match (lib, name) {
        ("4xxx_IEEE", "4013") => {
            let (q, complement, clock) = if unit == 1 {
                ("1", "2", "3")
            } else {
                ("13", "12", "11")
            };
            assert_eq!(pin(clock).shape, "clock");
            for n in [q, complement] {
                assert_eq!(pin(n).electrical, "output");
            }
            for n in ["7", "14"] {
                assert_eq!(pin(n).electrical, "power_in");
            }
            assert!(!iec || pin(complement).shape == "inverted" && label("S") && label("R"));
        }
        ("4xxx_IEEE", "4021") => {
            for n in ["9", "10", "11"] {
                assert_eq!(pin(n).electrical, "input");
            }
            assert_eq!(pin("10").shape, "clock");
            assert!(!iec || label("C2"));
        }
        ("4xxx_IEEE", "40174" | "40175") => {
            assert_eq!(pin("9").shape, "clock");
            assert!(!iec || pin("1").shape == "inverted");
            if name == "40175" {
                for n in ["3", "6", "11", "14"] {
                    assert_eq!(pin(n).electrical, "output");
                    assert!(!iec || pin(n).shape == "inverted");
                }
            }
        }
        ("74xx_IEEE", "74164" | "7491") => {
            assert_eq!(pin(if name == "7491" { "9" } else { "8" }).shape, "clock");
            assert!(!iec || label("&") && label("1D") && label("SRG8"));
        }
        ("74xx_IEEE", "74165" | "74166") => {
            let (load, out, mode) = if name == "74165" {
                ("1", "9", "C2")
            } else {
                ("15", "13", "M2")
            };
            assert_eq!(pin(out).electrical, "output");
            assert!(!iec || pin(load).shape == "inverted" && label(mode));
        }
        ("74xx_IEEE", "7495") => {
            for n in ["8", "9"] {
                assert_eq!(pin(n).shape, "inverted_clock");
            }
        }
        ("74xx_IEEE", "74LS194" | "74LS195") => {
            assert_eq!(pin("7").electrical, "input");
            assert_eq!(pin("16").name, "VCC");
            if name == "74LS195" {
                assert_eq!(pin("11").electrical, "output");
                for (i, n) in ["4", "5", "6", "7"].iter().enumerate() {
                    assert_eq!(pin(n).name, format!("P{i}"));
                }
            } else {
                assert_eq!(pin("7").name, "SL");
                assert_eq!(pin("9").name, "S0");
            }
        }
        ("74xx_IEEE", "74LS299" | "74LS323") => {
            for n in ["4", "5", "6", "7", "13", "14", "15", "16"] {
                assert_eq!(pin(n).electrical, "bidirectional");
            }
            if iec {
                assert_eq!(pin("9").shape, "inverted");
                let synchronous = name == "74LS323";
                assert_eq!(label("4R"), synchronous);
                assert_eq!(label("R"), !synchronous);
            }
        }
        ("74xx", _) => check_register(body, name, iec),
        _ => {}
    }
}

fn check_register(body: &Drawing, name: &str, iec: bool) {
    let pin = |n: &str| body.terminal(n).unwrap_or_else(|| panic!("{name} pin {n}"));
    match name {
        "74LS173" | "74HC173" | "74HCT173" => {
            for n in ["1", "2", "9", "10"] {
                assert_eq!(pin(n).shape, "inverted");
            }
            assert_eq!(pin("15").shape, "line");
            assert_eq!(pin("7").shape, "clock");
            for n in ["3", "4", "5", "6"] {
                assert_eq!(pin(n).electrical, "tri_state");
            }
        }
        "74LS174" | "74LS175" => {
            assert!(!iec || pin("1").shape == "inverted");
            assert_eq!(pin("9").shape, "clock");
            if name == "74LS175" && iec {
                for n in ["3", "6", "11", "14"] {
                    assert_eq!(pin(n).shape, "inverted");
                }
            }
        }
        _ if ["74LS", "74HC", "74HCT", "74AHC", "74AHCT"]
            .iter()
            .any(|family| {
                name.strip_prefix(family)
                    .is_some_and(|s| matches!(s, "273" | "373" | "374" | "573" | "574"))
            }) =>
        {
            let latch = name.ends_with("373") || name.ends_with("573");
            assert_eq!(pin("11").shape, if latch { "line" } else { "clock" });
            assert!(!iec || pin("1").shape == "inverted");
            let outputs = if name.ends_with("573") || name.ends_with("574") {
                ["19", "18", "17", "16", "15", "14", "13", "12"]
            } else {
                ["2", "5", "6", "9", "12", "15", "16", "19"]
            };
            for (i, n) in outputs.iter().enumerate() {
                let out = pin(n);
                assert_eq!(
                    out.electrical,
                    if name.ends_with("273") {
                        "output"
                    } else {
                        "tri_state"
                    }
                );
                assert!(out.name.ends_with(&i.to_string()));
            }
        }
        _ => {}
    }
}
