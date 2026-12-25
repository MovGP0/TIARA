use super::{Drawing, Geometry};

pub(super) fn function_mark(name: &str) -> Option<&str> {
    match name {
        "SFP" | "SFP+" => Some(name),
        "IS471F" => Some("SYNC"),
        "IS485" | "IS486" | "QSE159" => Some("OPT"),
        _ if name.starts_with("JoyWarrior") || name.starts_with("SpinWarrior") => Some("USB HID"),
        _ if name == "IRM-H6xxT"
            || ["TSOP", "TSDP", "TSMP"]
                .iter()
                .any(|prefix| name.starts_with(prefix)) =>
        {
            Some("IR")
        }
        _ => None,
    }
}

pub(super) fn check(body: &Drawing, lib: &str, name: &str) {
    match lib {
        "Interface_HID" => hid(body, name),
        "Interface_Optical" if name.starts_with("SFP") => connector(body, name),
        "Interface_Optical" => receiver(body, name),
        _ => (),
    }
}

fn pin(body: &Drawing, n: &str, label: &str, kind: &str) {
    let p = body
        .terminal(n)
        .unwrap_or_else(|| panic!("missing pad {n}"));
    assert_eq!(p.name, label, "pad {n}");
    assert_eq!(p.electrical, kind, "pad {n}");
    if body.style_name == "IEC 60617" {
        assert_eq!(p.shape == "inverted", label.starts_with("~{"), "pad {n}");
    }
}

fn qualifier(body: &Drawing, expected: &str) {
    if body.style_name == "IEC 60617" {
        assert!(
            body.artwork.graphics.iter().any(|g| {
                matches!(&g.geometry, Geometry::Text { label } if label.value == expected)
            }),
            "missing {expected}"
        );
    }
}

fn receiver(body: &Drawing, name: &str) {
    let (ground, supply, output) = match name {
        "IRM-H6xxT" => {
            pin(body, "2", "GND", "passive");
            assert!(body.has_stacks());
            ("1", "4", "3")
        }
        "IS471F" => {
            pin(body, "4", "~{GLout}", "open_collector");
            ("3", "1", "2")
        }
        "IS485" | "IS486" | "QSE159" => ("1", "3", "2"),
        _ if name.starts_with("TSOP17") || name.starts_with("TSOP31") => ("1", "2", "3"),
        _ if name.starts_with("TSOP2") || name.starts_with("TSOP32") => ("3", "2", "1"),
        _ => ("2", "3", "1"),
    };
    let rail = if name.starts_with("TS") { "Vs" } else { "Vcc" };
    let label = if name == "IS486" { "OUT" } else { "~{OUT}" };
    let kind = if name == "QSE159" {
        "open_collector"
    } else {
        "output"
    };
    pin(body, ground, "GND", "power_in");
    pin(body, supply, rail, "power_in");
    pin(body, output, label, kind);
    qualifier(
        body,
        match name {
            "IS471F" => "SYNC",
            "QSE159" | "IS485" | "IS486" => "OPT",
            "TSMP58000" | "TSMP58138" => "CARRIER",
            _ => "DEMOD",
        },
    );
}

fn connector(body: &Drawing, name: &str) {
    qualifier(body, name);
    pin(body, "CAGE", "CAGE", "passive");
    pin(body, "2", "TX_FAULT", "open_collector");
    pin(body, "8", "RX_LOS", "open_collector");
    pin(body, "12", "RD-", "output");
    pin(body, "13", "RD+", "output");
    pin(body, "18", "TD+", "input");
    pin(body, "19", "TD-", "input");
    if name == "SFP+" {
        pin(body, "5", "SCL", "bidirectional");
        pin(body, "7", "RS0", "input");
        pin(body, "9", "RS1", "input");
    } else {
        pin(body, "5", "MOD_DEF1", "input");
        pin(body, "9", "VeeR", "passive");
        assert!(body.terminal("9").is_some_and(|p| p.hidden));
    }
}

fn hid(body: &Drawing, name: &str) {
    qualifier(body, "USB HID");
    pin(body, "15", "D-", "bidirectional");
    pin(body, "16", "D+", "bidirectional");
    if name.starts_with("Joy") {
        pin(body, "5", "~{CS}", "output");
        pin(body, "6", "Din", "input");
        pin(body, "19", "Dout", "output");
        pin(body, "20", "SCLK", "output");
        for i in 0..4 {
            pin(
                body,
                &(24 - i).to_string(),
                &format!("Y{i}/B{}", i + 4),
                "bidirectional",
            );
        }
    } else {
        pin(body, "17", "~{EN}", "open_collector");
        pin(body, "24", "A2", "input");
        pin(body, "23", "B2", "input");
        match name {
            "SpinWarrior24A3" => {
                qualifier(body, "ABS");
                pin(body, "8", "N2", "input");
                pin(body, "22", "N0", "input");
                pin(body, "21", "N1", "input");
                // A rising edge on an index input resets its encoder counter.
                for pad in ["22", "21", "8"] {
                    assert!(body.terminal(pad).is_some_and(|p| p.shape == "clock"));
                }
            }
            "SpinWarrior24R4" => pin(body, "8", "~{Sw6}", "input"),
            "SpinWarrior24R6" => {
                pin(body, "19", "A4", "input");
                pin(body, "7", "B4", "input");
                pin(body, "18", "A5", "input");
                pin(body, "8", "B5", "input");
            }
            _ => panic!("unknown encoder {name}"),
        }
    }
}
