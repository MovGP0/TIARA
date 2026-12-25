use super::{Drawing, Geometry, verify_rails};

pub(super) fn check(body: &Drawing, name: &str, unit: u16) {
    let iec = body.style_name == "IEC 60617";
    let demorgan = body.style_name == "De Morgan";
    let labels: Vec<_> = body
        .artwork
        .graphics
        .iter()
        .filter_map(|g| match &g.geometry {
            Geometry::Text { label } => Some(label.value.as_str()),
            _ => None,
        })
        .collect();
    match name {
        "4051" | "4052" | "4053" => verify_selector(body, name, &labels),
        "4504" => {
            verify_pin_names(
                body,
                &[
                    "VCC", "Aout", "Ain", "Bout", "Bin", "Cout", "Cin", "VSS", "Din", "Dout",
                    "Ein", "Eout", "Select", "Fin", "Fout", "VDD",
                ],
            );
            for pin in &body.pins {
                let role = match pin.number.as_str() {
                    "1" | "8" | "16" => "power_in",
                    "2" | "4" | "6" | "10" | "12" | "15" => "output",
                    _ => "input",
                };
                assert_eq!(pin.electrical, role);
            }
            if iec {
                assert_eq!(labels, ["1"; 6]);
            }
        }
        "Inverter_Schmitt_Dual" | "SN74LVC2G14DBV" | "TC7PZ14FU" => {
            verify_pin_names(body, &["1A", "GND", "2A", "2Y", "V_{CC}", "1Y"]);
            for number in ["4", "6"] {
                assert!(body.terminal(number).is_some_and(|p|p.electrical=="output" && (p.shape=="inverted")==iec));
            }
            if iec {
                assert_eq!(labels, ["1", "1"]);
            }
        }
        "74LVC1G386" => {
            verify_rails(body, name, "2", "5");
            check_gate(body, &["1", "3", "6", "4"], "output", false);
            if iec {
                assert_eq!(labels, ["2k+1"]);
            }
        }
        "74LV1T08GW" | "74LV1T08GV" => {
            verify_pin_names(body, &["B", "A", "GND", "Y", "VCC"]);
            check_gate(body, &["1", "2", "4"], "output", false);
            if iec {
                assert_eq!(labels, ["&"]);
            }
        }
        "74LS13" => {
            if unit == 3 {
                verify_rails(body, name, "7", "14");
                return;
            }
            let gates = [["1", "2", "4", "5", "6"], ["9", "10", "12", "13", "8"]];
            check_gate(body, &gates[usize::from(unit) - 1], "output", !demorgan);
            if iec {
                super::verify_qualifier(body, false, "&");
            }
        }
        "74LS136" | "74LS26" | "74LS38" | "74LVC1G38" | "74LVC2G38" => {
            verify_open(body, name, unit);
        }
        "74AHCV17APW" | "74HC7014" | "74LVC2G14" | "74LVC2G17" => verify_schmitt(body, name, unit),
        "74LS125" | "74LS126" | "74AHCT125" | "74LVC125" | "SN74LV4T125" | "NC7SZ125M5X"
        | "NC7SZ125P5X" => verify_enabled(body, name, unit, &labels),
        _ if !name.starts_with("74CB")
            && [
                "1G125", "1G126", "1G240", "2G125", "2G126", "2G240", "2G241",
            ]
            .iter()
            .any(|code| name.contains(code)) =>
        {
            verify_enabled(body, name, unit, &labels);
        }
        _ => {}
    }
}

fn verify_pin_names(body: &Drawing, names: &[&str]) {
    assert_eq!(body.pins.len(), names.len());
    for (index, expected) in names.iter().enumerate() {
        let pin = body
            .terminal(&(index + 1).to_string())
            .unwrap_or_else(|| panic!("missing {expected}"));
        assert_eq!(pin.name, *expected);
    }
}

fn verify_selector(body: &Drawing, name: &str, labels: &[&str]) {
    let (pins, selectors) = match name {
        "4051" => (
            [
                "X4", "X6", "X", "X7", "X5", "Inh", "VEE", "VSS", "C", "B", "A", "X3", "X0", "X1",
                "X2", "VDD",
            ],
            &["X0/7"][..],
        ),
        "4052" => (
            [
                "Y0", "Y2", "Y", "Y3", "Y1", "Inh", "VEE", "VSS", "B", "A", "X3", "X0", "X", "X1",
                "X2", "VDD",
            ],
            &["X0/3"][..],
        ),
        _ => (
            [
                "Y1", "Y0", "Z1", "Z", "Z0", "Inh", "VEE", "VSS", "C", "B", "A", "X0", "X1", "X",
                "Y", "VDD",
            ],
            &["X0/1", "X2/3", "X4/5"][..],
        ),
    };
    verify_pin_names(body, &pins);
    let iec = body.style_name == "IEC 60617";
    for pin in &body.pins {
        let role = match pin.name.as_str() {
            "VDD" | "VSS" | "VEE" => "power_in",
            "A" | "B" | "C" | "Inh" => "input",
            _ => "passive",
        };
        assert_eq!(pin.electrical, role);
        assert_eq!(pin.shape == "inverted", iec && pin.number == "6");
    }
    if iec {
        assert_eq!(
            labels.iter().filter(|&&s| s == "MDX").count(),
            match name {
                "4051" => 1,
                "4052" => 2,
                _ => 3,
            }
        );
        assert!(labels.contains(&"EN"));
        assert!(selectors.iter().all(|s| labels.contains(s)));
    }
}

fn check_gate(body: &Drawing, pads: &[&str], role: &str, inverted: bool) {
    let (output, inputs) = pads
        .split_last()
        .unwrap_or_else(|| panic!("missing pad list"));
    for input in inputs {
        assert!(
            body.terminal(input).is_some_and(|p| p.electrical == "input"
                && (p.shape == "inverted") == (body.style_name == "De Morgan")),
            "input {input}"
        );
    }
    assert!(
        body.terminal(output)
            .is_some_and(|p| p.electrical == role && (p.shape == "inverted") == inverted),
        "output {output}"
    );
}

fn verify_open(body: &Drawing, name: &str, unit: u16) {
    let pads = match name {
        "74LVC1G38" => {
            verify_rails(body, name, "3", "5");
            ["1", "2", "4"]
        }
        "74LVC2G38" => match unit {
            1 => ["1", "2", "7"],
            2 => ["5", "6", "3"],
            _ => return verify_rails(body, name, "4", "8"),
        },
        _ => match unit {
            1 => ["1", "2", "3"],
            2 => ["4", "5", "6"],
            3 => ["9", "10", "8"],
            4 => ["12", "13", "11"],
            _ => return verify_rails(body, name, "7", "14"),
        },
    };
    let xor = name == "74LS136";
    check_gate(
        body,
        &pads,
        "open_collector",
        !xor && body.style_name != "De Morgan",
    );
    if body.style_name == "IEC 60617" {
        super::verify_qualifier(body, true, if xor { "=1" } else { "&" });
    }
}

fn verify_schmitt(body: &Drawing, name: &str, unit: u16) {
    let pads = if name.contains("2G") {
        match unit {
            1 => ["1", "6"],
            2 => ["3", "4"],
            _ => return verify_rails(body, name, "2", "5"),
        }
    } else {
        match unit {
            1 => ["1", "2"],
            2 => ["3", "4"],
            3 => ["5", "6"],
            4 => ["9", "8"],
            5 => ["11", "10"],
            6 => ["13", "12"],
            _ => return verify_rails(body, name, "7", "14"),
        }
    };
    check_gate(body, &pads, "output", name == "74LVC2G14");
    if body.style_name == "IEC 60617" {
        super::verify_qualifier(body, false, "1");
    }
}

fn verify_enabled(body: &Drawing, name: &str, unit: u16, labels: &[&str]) {
    let tiny = name.starts_with("NC7SZ");
    let [oe, a, y] = if name.contains("2G") {
        match unit {
            1 => ["1", "2", "6"],
            2 => ["7", "5", "3"],
            _ => return verify_rails(body, name, "4", "8"),
        }
    } else if name.contains("1G") || tiny {
        verify_rails(body, name, "3", "5");
        ["1", "2", "4"]
    } else {
        match unit {
            1 => ["1", "2", "3"],
            2 => ["4", "5", "6"],
            3 => ["10", "9", "8"],
            4 => ["13", "12", "11"],
            _ => return verify_rails(body, name, "7", "14"),
        }
    };
    let enable = body
        .terminal(oe)
        .unwrap_or_else(|| panic!("{name} enable {oe}"));
    assert_eq!(enable.electrical, "input");
    let active_high = name.ends_with("126") || name.ends_with("241") && unit == 2;
    if tiny {
        assert_eq!(enable.name, "~{OE}");
        assert_eq!(enable.shape, "line");
    } else {
        assert_eq!(
            enable.shape == "inverted",
            !active_high,
            "{name} unit {unit}"
        );
    }
    check_gate(body, &[a, y], "tri_state", name.ends_with("240"));
    if body.style_name == "IEC 60617" {
        assert_eq!(labels, ["1", "EN"]);
        assert!(body.artwork.graphics.iter().any(|g|matches!(&g.geometry,Geometry::Polyline{points} if points.len()==4 && points[0]==points[3] && points[0][1]==points[1][1] && points[0][1]>points[2][1])));
    }
}
