use super::Drawing;

pub(super) fn function_mark(name: &str) -> Option<&'static str> {
    match name {
        "DS7820" | "DS89C21" | "MC3486N" | "UA9637" => Some("RX"),
        "DS7830" | "DS8830" | "EL7242C" => Some("&"),
        "MC3487DX" | "MC3487N" => Some("TX"),
        _ if name.starts_with("UA9638C") => Some("TX"),
        "ADV7611" => Some("HDMI"),
        "TPD12S520DBT" => Some("ESD"),
        "FX614" => Some("FSK"),
        "HT9170D" => Some("DTMF"),
        "Si3210" => Some("SLIC"),
        _ => None,
    }
}

fn pin(body: &Drawing, number: &str, label: &str, kind: &str) {
    let p = body
        .terminal(number)
        .unwrap_or_else(|| panic!("missing pad {number}"));
    assert_eq!(p.name, label, "pad {number}");
    assert_eq!(p.electrical, kind, "pad {number}");
}

fn inverted(body: &Drawing, number: &str) {
    if body.style_name == "IEC 60617" {
        assert!(
            body.terminal(number).is_some_and(|p| p.shape == "inverted"),
            "pad {number}"
        );
    }
}

fn check_driver_marks(body: &Drawing) {
    use super::Geometry;
    const MAX_SIZE_NM: i64 = 2_000_000;
    const CENTER_TOLERANCE_NM: i64 = 200_000;

    if body.style_name != "IEC 60617" {
        return;
    }

    // Doubled vertical centers keep the comparison exact in integers.
    let mut marker_centers = Vec::new();
    let mut amplifier_marks = 0_usize;
    for graphic in &body.artwork.graphics {
        let Geometry::Polyline { points, .. } = &graphic.geometry else {
            continue;
        };
        let [first, second, third, last] = points.as_slice() else {
            continue;
        };
        if first != last {
            continue;
        }
        assert!(graphic.stroke.width_nm >= 100_000 && graphic.stroke.color.is_none());
        assert!(matches!(graphic.fill, tiara_parts::drawing::Fill::None));
        let [first_x, first_y] = first.map(i64::from);
        let [second_x, second_y] = second.map(i64::from);
        let [third_x, third_y] = third.map(i64::from);

        let points_down = first_y == second_y
            && first_x != second_x
            && third_y < first_y
            && 2 * third_x == first_x + second_x;
        if points_down {
            let width = (second_x - first_x).abs();
            let height = first_y - third_y;
            assert!(
                (800_000..=MAX_SIZE_NM).contains(&width)
                    && (800_000..=MAX_SIZE_NM).contains(&height),
                "high impedance marker size: {width} x {height} nm"
            );
            assert!(
                (4_000_000..=6_300_000).contains(&third_x),
                "mark must sit beside output"
            );
            marker_centers.push(first_y + third_y);
        }

        let points_right = first_x == third_x
            && first_y != third_y
            && second_x > first_x
            && 2 * second_y == first_y + third_y;
        assert!(points_down || points_right);
        if points_right
            && (800_000..=MAX_SIZE_NM).contains(&(second_x - first_x))
            && (800_000..=MAX_SIZE_NM).contains(&(third_y - first_y).abs())
        {
            assert!(second_x.abs() < 1_000_000 && second_y.abs() < 1_000_000);
            amplifier_marks += 1;
        }
    }

    let mut pin_centers: Vec<i64> = body
        .pins
        .iter()
        .filter(|pin| pin.electrical == "tri_state")
        .map(|pin| 2 * i64::from(pin.position_nm[1]))
        .collect();
    marker_centers.sort_unstable();
    pin_centers.sort_unstable();

    assert!(
        !pin_centers.is_empty(),
        "interface has no three-state outputs"
    );
    assert_eq!(
        marker_centers.len(),
        pin_centers.len(),
        "each three-state output needs exactly one high impedance marker"
    );
    for (marker, pin) in marker_centers.iter().zip(&pin_centers) {
        assert!(
            (marker - pin).abs() <= 2 * CENTER_TOLERANCE_NM,
            "high impedance marker is off its output: doubled centers {marker} and {pin} nm"
        );
    }
    assert_eq!(
        amplifier_marks, 1,
        "interface needs exactly one small right-facing triangle"
    );
}

// TI MC3486 and MC3487 pin tables. Each pair of channels shares one enable.
fn quad(body: &Drawing, receiver: bool, unit: u16) {
    check_driver_marks(body);
    let (a, b, y, en) = match unit {
        1 => ("1", "2", "3", "4"),
        2 => ("7", "6", "5", "4"),
        3 => ("9", "10", "11", "12"),
        4 => ("15", "14", "13", "12"),
        _ => panic!("unexpected channel {unit}"),
    };
    pin(body, "8", "GND", "power_in");
    pin(body, "16", "VCC", "power_in");
    pin(body, en, if unit <= 2 { "1,2EN" } else { "3,4EN" }, "input");
    if body.style_name == "IEC 60617" {
        for n in [en, b, if receiver { y } else { a }] {
            assert!(
                body.terminal(n)
                    .is_some_and(|p| p.shape == "line" && !p.hidden)
            );
        }
    }
    if receiver {
        pin(body, a, &format!("{unit}B"), "input");
        pin(body, b, &format!("{unit}A"), "input");
        pin(body, y, &format!("{unit}Y"), "tri_state");
        inverted(body, a);
    } else {
        pin(body, a, &format!("{unit}A"), "input");
        pin(body, b, &format!("{unit}Y"), "tri_state");
        pin(body, y, &format!("{unit}Z"), "tri_state");
        inverted(body, y);
    }
}

fn line(body: &Drawing, name: &str, unit: u16) {
    match name {
        "MC3486N" | "MC3487N" | "MC3487DX" => quad(body, name == "MC3486N", unit),
        "DS7820" => {
            pin(body, "6", "1OUT", "output");
            pin(body, "8", "2OUT", "output");
            for n in ["2", "5", "9", "12"] {
                assert!(body.terminal(n).is_some_and(|p| p.electrical == "passive"));
            }
            for n in ["1", "4", "10", "13"] {
                inverted(body, n);
            }
        }
        "DS7830" | "DS8830" => {
            for (n, label) in [("5", "AY"), ("6", "~{AY}"), ("8", "~{BY}"), ("9", "BY")] {
                pin(body, n, label, "output");
            }
            inverted(body, "6");
            inverted(body, "8");
        }
        "DS89C21" => {
            pin(body, "5", "~{DO}", "output");
            pin(body, "7", "~{RI}", "input");
            inverted(body, "5");
            inverted(body, "7");
        }
        "EL7242C" => {
            pin(body, "5", "GND", "power_in");
            pin(body, "8", "V+", "power_in");
            let (n, label, out, output) = if unit == 1 {
                ("2", "~{B}", "7", "OUTA")
            } else {
                ("4", "~{D}", "6", "OUTB")
            };
            pin(body, n, label, "input");
            inverted(body, n);
            pin(body, out, output, "output");
        }
        "UA9637" => {
            let (negative, positive, out) = if unit == 1 {
                ("7", "8", "2")
            } else {
                ("5", "6", "3")
            };
            pin(body, negative, &format!("{unit}IN-"), "input");
            pin(body, positive, &format!("{unit}IN+"), "input");
            pin(body, out, &format!("{unit}OUT"), "output");
            inverted(body, negative);
        }
        _ if name.starts_with("UA9638C") => {
            let (input, y, z) = if unit == 1 {
                ("2", "8", "7")
            } else {
                ("3", "6", "5")
            };
            pin(body, input, &format!("{unit}A"), "input");
            pin(body, y, &format!("{unit}Y"), "output");
            pin(body, z, &format!("{unit}Z"), "output");
            inverted(body, z);
        }
        _ => panic!("unexpected line interface {name}"),
    }
}

fn hdmi(body: &Drawing, name: &str) {
    if name == "ADV7611" {
        pin(body, "1", "HPA_A/INT2", "output");
        pin(body, "47", "VS/FIELD/ALSB", "bidirectional");
        pin(body, "65", "GND", "power_in");
        inverted(body, "56");
        // Pixel data is interrupted by supplies and LLC on the package.
        let pads = (15..=22).chain(26..=33).chain(35..=39).chain(41..=43);
        for (bit, n) in (0..24).rev().zip(pads) {
            pin(body, &n.to_string(), &format!("P{bit}"), "output");
        }
    } else {
        assert_eq!(name, "TPD12S520DBT");
        for first in [4, 6, 7, 9, 10, 12, 13, 15] {
            let a = body
                .terminal(&first.to_string())
                .unwrap_or_else(|| panic!("missing TMDS pad {first}"));
            let b = body
                .terminal(&(39 - first).to_string())
                .unwrap_or_else(|| panic!("unpaired TMDS pad {first}"));
            assert!(b.hidden && !a.hidden);
            assert_eq!(a.position_nm, b.position_nm);
            assert_eq!(a.name, b.name);
            assert_eq!(a.electrical, "passive");
            assert_eq!(b.electrical, "passive");
        }
    }
}

fn telecom(body: &Drawing, name: &str) {
    match name {
        "FX614" => {
            pin(body, "9", "VBIAS", "output");
            pin(body, "15", "~{RDYN}", "open_collector");
            inverted(body, "15");
        }
        "HT9170D" => {
            pin(body, "10", "OE", "input");
            for bit in 0..4 {
                pin(
                    body,
                    &(11 + bit).to_string(),
                    &format!("D{bit}"),
                    "tri_state",
                );
            }
        }
        "Si3210" => {
            pin(body, "2", "~{INT}", "open_collector");
            pin(body, "5", "DTX", "tri_state");
            pin(body, "36", "SDO", "tri_state");
            pin(body, "8", "SDCH", "input");
            pin(body, "9", "SDCL", "input");
            for (n, label) in [
                ("25", "IRINGN"),
                ("26", "IRINGP"),
                ("28", "ITIPP"),
                ("29", "ITIPN"),
            ] {
                pin(body, n, label, "output");
            }
            for n in ["11", "12", "14", "22", "24"] {
                assert!(body.terminal(n).is_some_and(|p| p.electrical == "passive"));
            }
            assert!(body.terminal("38").is_some_and(|p| p.shape == "clock"));
        }
        _ => panic!("unexpected telecom interface {name}"),
    }
}

pub(super) fn check(body: &Drawing, lib: &str, name: &str, unit: u16) {
    match lib {
        "Interface_LineDriver" => line(body, name, unit),
        "Interface_HDMI" => hdmi(body, name),
        "Interface_Telecom" => telecom(body, name),
        _ => (),
    }
}
