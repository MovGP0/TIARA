use super::{Drawing, Geometry};

pub(super) fn check(body: &Drawing, name: &str, unit: u16) {
    let iec = body.style_name == "IEC 60617";
    let pin = |n: &str| {
        body.terminal(n)
            .unwrap_or_else(|| panic!("{name} unit {unit} pin {n}"))
    };
    let label = |v: &str| {
        body.artwork
            .graphics
            .iter()
            .any(|g| matches!(&g.geometry, Geometry::Text { label } if label.value == v))
    };
    match name {
        "4006" => {
            assert_eq!(pin("3").shape, "inverted_clock");
            for (n, signal) in [
                ("2", "D1+4'"),
                ("10", "D3+4"),
                ("11", "D2+4"),
                ("13", "D1+4"),
            ] {
                assert_eq!(pin(n).name, signal);
                assert_eq!(pin(n).electrical, "output");
            }
            assert!(!iec || label("SRG4") && label("SRG5"));
        }
        "4014" | "4021" => {
            assert_eq!(pin("10").shape, "clock");
            assert_eq!(pin("9").name, "PL");
            assert!(!iec || label(if name == "4014" { "M2" } else { "C2" }));
        }
        "4015" => {
            let (clock, clear) = if unit == 1 { ("9", "6") } else { ("1", "14") };
            assert_eq!(pin(clock).shape, "clock");
            assert_eq!(pin(clear).name, "MR");
            assert!(!iec || label("SRG4"));
        }
        "40194" | "74LS194" => {
            assert_eq!(pin("11").shape, "clock");
            assert_eq!(pin("2").name, "SR");
            assert_eq!(pin("7").name, "SL");
            assert!(!iec || pin("1").shape == "inverted" && label("M 0/3"));
        }
        "40373" | "40374" => {
            assert_eq!(pin("11").shape == "clock", name == "40374");
            assert!(!iec || pin("1").shape == "inverted" && label("EN"));
            for n in ["2", "5", "6", "9", "12", "15", "16", "19"] {
                assert_eq!(pin(n).electrical, "tri_state");
            }
        }
        "74HC164" | "74HCT164" | "74LS91" => {
            assert_eq!(pin(if name == "74LS91" { "9" } else { "8" }).shape, "clock");
            assert!(!iec || label("&") && label("SRG8"));
        }
        "74LS165" | "74HC165" | "74LS166" => {
            let (clock, inhibit, load) = if name == "74LS166" {
                ("7", "6", "15")
            } else {
                ("2", "15", "1")
            };
            assert_eq!(pin(clock).shape, "clock");
            assert_eq!(pin(inhibit).shape, "line");
            assert!(!iec || pin(load).shape == "inverted" && label("INH"));
        }
        "74LS195" => {
            assert_eq!(pin("10").shape, "clock");
            assert!(!iec || pin("3").shape == "inverted" && label("1K"));
        }
        "74LS95" | "74LS295" => {
            assert_eq!(pin("9").shape, "inverted_clock");
            if name == "74LS95" {
                assert_eq!(pin("8").shape, "inverted_clock");
            } else {
                assert_eq!(pin("8").shape, "line");
                for n in ["10", "11", "12", "13"] {
                    assert_eq!(pin(n).electrical, "tri_state");
                }
            }
        }
        "74LS299" => {
            for n in ["4", "5", "6", "7", "13", "14", "15", "16"] {
                assert_eq!(pin(n).electrical, "bidirectional");
            }
            for n in ["8", "17"] {
                assert_eq!(pin(n).electrical, "output");
            }
        }
        "HEF4094B" | "74HC594" | "74HC595" | "74HCT595" | "74AHC595" | "74AHCT595" | "74LS595"
        | "74LS596" => check_storage(body, name, iec),
        _ => {}
    }
}

fn check_storage(body: &Drawing, name: &str, iec: bool) {
    let pin = |n: &str| body.terminal(n).unwrap_or_else(|| panic!("{name} pin {n}"));
    let driver = match name {
        "74HC594" => "output",
        "74LS596" => "open_collector",
        _ => "tri_state",
    };
    let outputs = if name == "HEF4094B" {
        assert_eq!(pin("3").shape, "clock");
        assert_eq!(pin("15").shape, "line");
        assert_eq!(pin("10").electrical, "output");
        ["4", "5", "6", "7", "14", "13", "12", "11"]
    } else {
        for n in ["11", "12"] {
            assert_eq!(pin(n).shape, "clock");
        }
        for n in ["10", "13"] {
            assert!(!iec || pin(n).shape == "inverted");
        }
        ["15", "1", "2", "3", "4", "5", "6", "7"]
    };
    for n in outputs {
        assert_eq!(pin(n).electrical, driver);
    }
    assert_eq!(pin("9").electrical, "output");
}
