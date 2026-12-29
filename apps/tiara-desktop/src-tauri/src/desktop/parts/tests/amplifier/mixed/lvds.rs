//! Differential line drivers, receivers and transceivers.
//!
//! Check every channel's pins, contacts and direction marks after placement.
use super::{Drawing, ExpectedUnit, Geometry, Pin, check_devices};

/// In these packages the low-active enables all enter on the left.
/// The complementary half of a differential input pair is not an enable.
fn check_active_low(body: &Drawing, context: &str) {
    for pin in &body.pins {
        if !matches!(pin.name.as_str(), "~{EN}" | "~{G}" | "~{RE}") {
            assert_eq!(pin.shape, "line", "{context} pin {}", pin.number);
            continue;
        }
        assert_eq!(pin.shape, "input_low", "{context} pin {}", pin.number);
        assert_eq!(pin.angle, 0, "{context} input orientation");
        let [x, row] = pin.position_nm;
        assert_eq!(x, -5_080_000, "{context} enable contact");
        let edge = x + pin.length_nm;
        assert_eq!(edge, 0, "{context} input at left border");

        let mut labels = 0;
        for graphic in &body.artwork.graphics {
            match &graphic.geometry {
                Geometry::Text { label } if label.value == pin.name && label.at[1] == row => {
                    labels += 1;
                }
                Geometry::Polyline { points } => assert!(
                    // Row dividers can meet the border half a pitch from the lead.
                    points
                        .iter()
                        .all(|p| p[0] > edge || (p[0] == edge && p[1].abs_diff(row) >= 1_270_000)),
                    "{context} drawn stroke on pin {}",
                    pin.number
                ),
                _ => (),
            }
        }
        assert_eq!(labels, 1, "{context} enable label on pin {}", pin.number);
    }
}

fn check_enable_groups(name: &str, body: &Drawing, context: &str) {
    let row = |name: &str| {
        let Some(pin) = body.pins.iter().find(|p| p.name == name) else {
            panic!("{context} missing {name}")
        };
        pin.position_nm[1]
    };
    let common = |signal: [&str; 4], active: &str, inverted: &str| {
        let mut marks = signal.map(|s| ("1", row(s))).to_vec();
        marks.push(("EN1", i32::midpoint(row(active), row(inverted))));
        marks
    };
    let mut expected = match name {
        "DS90LV048A" | "ADN4668ARUZ" => common(["RO1", "RO2", "RO3", "RO4"], "EN", "~{EN}"),
        "MAX9122" | "MAX9173" | "MAX9173ETE" | "NB3N4666C" => {
            common(["OUT1", "OUT2", "OUT3", "OUT4"], "EN", "~{EN}")
        }

        "SN75172DW" | "SN75172N" => common(["1A", "2A", "3A", "4A"], "G", "~{G}"),
        "SNx5LVDx390" | "SNx5LVDT390" => vec![
            ("1", row("1Y")),
            ("1", row("2Y")),
            ("2", row("3Y")),
            ("2", row("4Y")),
            ("EN1", row("EN1,2")),
            ("EN2", row("EN3,4")),
        ],
        "MAX3030E" => common(["DI1", "DI2", "DI3", "DI4"], "EN", "~{EN}"),
        "MAX3094E" => vec![
            ("1", row("YA")),
            ("1", row("YC")),
            ("2", row("YB")),
            ("2", row("YD")),
            ("EN1", row("ENAC")),
            ("EN2", row("ENBD")),
        ],
        // Always active: no enable labels and no active-low marks.
        "MAX3097E" | "MAX3280E" => Vec::new(),
        _ => return,
    };
    expected.sort_unstable();
    let mut groups = Vec::new();
    for graphic in &body.artwork.graphics {
        if let Geometry::Text { label } = &graphic.geometry
            && matches!(label.value.as_str(), "1" | "2" | "EN1" | "EN2")
        {
            groups.push((label.value.as_str(), label.at[1]));
        }
    }
    groups.sort_unstable();
    assert_eq!(groups, expected, "{context} enable dependencies");
}

/// Check full-duplex pairs, their polarity marks and each channel's enable labels.
fn check_duplex(name: &str, body: &Drawing, context: &str) {
    let channels: &[&str] = match name {
        "SN75C1167" | "SN65C1168" | "SN65LVDM051" => &["1", "2"],
        "SN75LBC179A" => &[""],
        _ => return,
    };
    let at = |pin_name: &str| {
        let Some(pin) = body.pins.iter().find(|pin| pin.name == pin_name) else {
            panic!("{context} missing {pin_name}")
        };
        pin.position_nm
    };
    let (min_x, max_x) = body
        .pins
        .iter()
        .map(|pin| pin.position_nm[0])
        .fold((i32::MAX, i32::MIN), |(l, h), x| (l.min(x), h.max(x)));
    let center = i32::midpoint(min_x, max_x);

    let mut wanted = Vec::new();
    let mut expected = Vec::new();
    for channel in channels {
        for (signal, positive, negative) in [("D", "Y", "Z"), ("R", "A", "B")] {
            let logic = at(&format!("{channel}{signal}"));
            let plus = at(&format!("{channel}{positive}"));
            let minus = at(&format!("{channel}{negative}"));
            assert!(
                logic[0] < center && plus[0] > center && minus[0] > center,
                "{context} {channel}{signal} sides"
            );
            assert_eq!(
                i32::midpoint(plus[1], minus[1]),
                logic[1],
                "{context} {channel}{signal} row"
            );
            wanted.extend([(plus[1], true), (minus[1], false)]);
            // Receivers without an enable label are always active.
            let enable = match (name, signal) {
                ("SN75C1167", "D") => "DE".to_owned(),
                ("SN75C1167", _) => "~{RE}".to_owned(),
                ("SN65C1168" | "SN65LVDM051", "D") => format!("{channel}DE"),
                _ => continue,
            };
            expected.push((enable, logic[1]));
        }
    }

    let mut found = Vec::new();
    for graphic in &body.artwork.graphics {
        if let Geometry::Text { label } = &graphic.geometry {
            let text = label.value.as_str();
            // Control names also appear at their own pins.
            if matches!(text, "DE" | "1DE" | "2DE" | "RE" | "~{RE}" | "EN")
                && !body
                    .pins
                    .iter()
                    .any(|pin| pin.name == text && pin.position_nm[1] == label.at[1])
            {
                found.push((text.to_owned(), label.at[1]));
            }
        }
    }
    expected.sort_unstable();
    found.sort_unstable();
    assert_eq!(found, expected, "{context} enable assignments");

    check_sign_marks(body, center, true, &mut wanted, context);
}

/// Check each repeater channel's enable expression and the output family text.
fn check_repeater(name: &str, body: &Drawing, context: &str) {
    let row = |pin_name: &str| {
        let Some(pin) = body.pins.iter().find(|pin| pin.name == pin_name) else {
            panic!("{context} missing {pin_name}")
        };
        pin.position_nm[1]
    };
    let middle =
        |channel: &str| i32::midpoint(row(&format!("{channel}Y")), row(&format!("{channel}Z")));
    let labels: Vec<(&str, i32)> = body
        .artwork
        .graphics
        .iter()
        .filter_map(|graphic| {
            if let Geometry::Text { label } = &graphic.geometry {
                Some((label.value.as_str(), label.at[1]))
            } else {
                None
            }
        })
        .collect();
    let mut expected: Vec<(String, i32)> = match name {
        // Both translators drive their outputs continuously.
        "SN65LVDS100" | "SN65LVDS101" => {
            let family = if name == "SN65LVDS100" {
                "LVDS"
            } else {
                "LVPECL"
            };
            let families: Vec<&str> = labels
                .iter()
                .map(|(text, _)| *text)
                .filter(|text| matches!(*text, "LVDS" | "LVPECL"))
                .collect();
            assert_eq!(families, [family], "{context} output family");
            Vec::new()
        }
        "SN65LVDS104" => {
            Vec::from(["1", "2", "3", "4"].map(|channel| (format!("EN{channel}"), middle(channel))))
        }
        "SN65LVDS108" => Vec::from(
            ["A", "B", "C", "D", "E", "F", "G", "H"]
                .map(|channel| (format!("ENM & EN{channel}"), middle(channel))),
        ),
        "SN65LVDS22" => vec![
            ("0".to_owned(), i32::midpoint(row("1A"), row("1B"))),
            ("1".to_owned(), i32::midpoint(row("2A"), row("2B"))),
            ("1DE".to_owned(), middle("1")),
            ("SEL = S0".to_owned(), middle("1")),
            ("2DE".to_owned(), middle("2")),
            ("SEL = S0 XOR S1".to_owned(), middle("2")),
        ],
        _ => return,
    };
    check_pair_signs(name, body, context, false);
    check_pair_signs(name, body, context, true);
    let mut found: Vec<(String, i32)> = labels
        .into_iter()
        .filter(|(text, y)| {
            // Control names also appear at input pins. Only compare internal labels.
            (text.starts_with("EN")
                || text.ends_with("DE")
                || text.starts_with("SEL")
                || matches!(*text, "0" | "1"))
                && !body
                    .pins
                    .iter()
                    .any(|pin| pin.name == *text && pin.position_nm[1] == *y)
        })
        .map(|(text, at)| (text.to_owned(), at))
        .collect();
    expected.sort_unstable();
    found.sort_unstable();
    assert_eq!(found, expected, "{context} enable expressions");
}

fn check_controls(name: &str, gates: &[&str], loads: &[&str], terminated: usize, context: &str) {
    let expected: &[&str] = match name {
        "DS90LV048A" | "SN65LVDS348" | "ADN4668ARUZ" | "MAX9122" | "MAX9173" | "MAX9173ETE" => {
            &["&"]
        }
        "SN75172DW" | "SN75172N" | "NB3N4666C" | "MAX3030E" | "MAX3097E" => &["≥1"],

        _ => &[],
    };
    assert_eq!(gates, expected, "{context} enable gate");
    let resistance = match name {
        "DS90LT012A" => "102 Ω",
        "MAX9122" => "107 Ω",
        "NBA3N012CSN" => "100 Ω",
        _ => "110 Ω",
    };
    assert_eq!(
        loads,
        vec![resistance; terminated],
        "{context} termination values"
    );
}

/// Match the delay symbol, a horizontal stroke between two vertical bars, to the ALARMD row.
fn check_delay(name: &str, body: &Drawing, context: &str) {
    if name != "MAX3097E" {
        return;
    }
    let Some(alarm) = body.pins.iter().find(|pin| pin.name == "ALARMD") else {
        panic!("{context} missing ALARMD")
    };
    let mut bars = Vec::new();
    let mut strokes = Vec::new();
    for graphic in &body.artwork.graphics {
        let Geometry::Polyline { points } = &graphic.geometry else {
            continue;
        };
        let [a, b] = points.as_slice() else {
            continue;
        };
        if a[0] == b[0] && a[1] != b[1] {
            bars.push((a[0], i32::midpoint(a[1], b[1])));
        } else if a[1] == b[1] && a[0] != b[0] {
            strokes.push((a[0], b[0], a[1]));
        }
    }
    let delays: Vec<i32> = strokes
        .into_iter()
        .filter(|&(left, right, y)| bars.contains(&(left, y)) && bars.contains(&(right, y)))
        .map(|(_, _, y)| y)
        .collect();
    assert_eq!(delays, [alarm.position_nm[1]], "{context} delay marker");
}

/// One symbol unit and the marks expected in its alternate drawing.
struct Bank {
    /// Each whitespace-separated entry gives the pad, name and electrical role.
    pins: &'static str,
    /// Direction marks pointing right.
    right: usize,
    /// Direction marks pointing left.
    left: usize,
    /// Channels with an internal termination resistor.
    terminated: usize,
}

fn read_pin(entry: &str) -> Result<Pin<'_>, String> {
    let (number, rest) = entry
        .split_once(':')
        .ok_or_else(|| format!("{entry} lacks a pin name"))?;
    let (name, code) = rest
        .rsplit_once(':')
        .ok_or_else(|| format!("{entry} lacks a pin role"))?;
    let role = match code {
        "i" => "input",
        "t" => "tri_state",
        "o" => "output",
        "n" => "no_connect",
        "w" => "power_in",
        "p" => "passive",

        _ => return Err(format!("{entry} has an unknown pin role")),
    };
    Ok((number, name, role))
}

impl ExpectedUnit for Bank {
    fn pins(&self) -> Result<Vec<Pin<'_>>, String> {
        self.pins.split_whitespace().map(read_pin).collect()
    }

    fn check_standard(&self, name: &str, body: &Drawing, context: &str) {
        assert!(
            body.pins.iter().all(|pin| pin.shape == "line"),
            "{context} default pin shapes"
        );
        if matches!(name, "DS90LV012A" | "DS90LT012A") {
            check_polarity(name, body, context);
        }
    }
    fn check_iec(&self, name: &str, body: &Drawing, context: &str) {
        let mut markers = Vec::new();
        let mut channels = Vec::new();
        let mut loads = Vec::new();

        let mut gates = Vec::new();
        let mut rectangles = 0;
        let mut terminations = Vec::new();
        let mut right = 0;
        let mut left = 0;
        for graphic in &body.artwork.graphics {
            let points = match &graphic.geometry {
                Geometry::Rectangle { .. } => {
                    rectangles += 1;
                    continue;
                }
                Geometry::Text { label } => {
                    match label.value.as_str() {
                        v @ ("&" | "≥1") => gates.push(v),
                        v if v.ends_with(" Ω") => terminations.push(v),
                        _ => (),
                    }
                    continue;
                }
                Geometry::Polyline { points } => points.as_slice(),
                _ => panic!("{context} unexpected graphic"),
            };
            if let [a, b, c, d, end] = points
                && a == end
                && a[0] != c[0]
                && a[1] != c[1]
                && ((a[1] == b[1] && b[0] == c[0] && c[1] == d[1] && d[0] == a[0])
                    || (a[0] == b[0] && b[1] == c[1] && c[0] == d[0] && d[1] == a[1]))
            {
                loads.push(i32::midpoint(a[1], c[1]));
            }
            let [a, b, c, end] = points else {
                continue;
            };
            if a != end {
                continue;
            }
            // Try each corner as the tip. Library coordinates increase upwards.
            for [first, tip, last] in [[a, b, c], [b, c, a], [c, a, b]] {
                if first[0] == last[0] && tip[1] == i32::midpoint(first[1], last[1]) {
                    channels.push((tip[1], tip[0] > first[0]));
                    right += usize::from(tip[0] > first[0]);
                    left += usize::from(tip[0] < first[0]);
                }
                let level = first[1] == last[1] && first[0] != last[0];
                if level && tip[1] < first[1] {
                    assert_eq!(
                        tip[0],
                        i32::midpoint(first[0], last[0]),
                        "{context} marker symmetry"
                    );
                    markers.push((tip[0], i32::midpoint(first[1], tip[1])));
                }
            }
        }

        assert_eq!(rectangles, 1, "{context} rectangular body");
        assert_eq!(right, self.right, "{context} right direction marks");
        assert_eq!(left, self.left, "{context} left direction marks");

        let mut outputs: Vec<(i32, i32)> = body
            .pins
            .iter()
            .filter(|pin| pin.electrical == "tri_state")
            .map(|pin| pin.position_nm.into())
            .collect();
        // Compare the side and row of every marker relative to the body, even when its origin is a corner.
        let (min_x, max_x) = body
            .pins
            .iter()
            .map(|p| p.position_nm[0])
            .fold((i32::MAX, i32::MIN), |(l, h), x| (l.min(x), h.max(x)));
        let center = i32::midpoint(min_x, max_x);
        let rows = |points: &mut [(i32, i32)]| {
            for (x, _) in points.iter_mut() {
                *x = (*x - center).signum();
            }
            points.sort_unstable();
        };
        rows(&mut markers);
        rows(&mut outputs);
        assert_eq!(markers, outputs, "{context} high impedance outputs");
        check_active_low(body, context);
        check_enable_groups(name, body, context);
        check_repeater(name, body, context);
        check_duplex(name, body, context);
        check_delay(name, body, context);
        check_controls(name, &gates, &terminations, self.terminated, context);
        assert_eq!(
            loads.len(),
            self.terminated,
            "{context} termination resistors"
        );
        check_channels(name, body, &mut channels, &mut loads, context);
    }
}

/// Name of the inverting partner of a noninverting pin. Signs take priority over letters.
/// NB3N4666C instead marks its inverting inputs with an overbar.
fn complement(name: &str, label: &str, input: bool) -> Option<String> {
    if name == "NB3N4666C" {
        return (input && label.starts_with("IN")).then(|| format!("~{{{label}}}"));
    }
    if let Some(base) = label.strip_prefix('+') {
        return Some(format!("-{base}"));
    }
    if label.starts_with('-') {
        return None;
    }
    if let Some(base) = label.strip_suffix('+') {
        return Some(format!("{base}-"));
    }
    if !input && let Some(base) = label.strip_suffix('Y') {
        return Some(format!("{base}Z"));
    }
    // Plain outputs such as OUTA and OUTB are separate channels.
    label
        .strip_suffix('A')
        .filter(|_| input)
        .map(|base| format!("{base}B"))
}

/// Receivers with an internal resistor across each input pair.
fn has_termination(name: &str) -> bool {
    name.starts_with("SN65LVDT")
        || matches!(
            name,
            "SNx5LVDT390" | "DS90LT012A" | "MAX9122" | "NBA3N012CSN"
        )
}

/// Match each polarity mark to its pin row on the differential side.
fn check_polarity(name: &str, body: &Drawing, context: &str) {
    check_pair_signs(name, body, context, matches!(name, "ADN4661" | "MAX3030E"));
}

fn check_pair_signs(name: &str, body: &Drawing, context: &str, driver: bool) {
    let (min_x, max_x) = body
        .pins
        .iter()
        .map(|pin| pin.position_nm[0])
        .fold((i32::MAX, i32::MIN), |(l, h), x| (l.min(x), h.max(x)));
    let center = i32::midpoint(min_x, max_x);

    let mut wanted = Vec::new();
    for pin in &body.pins {
        let input = pin.electrical == "input";
        if input == driver || pin.name.starts_with("EN") {
            continue;
        }
        let Some(other) = complement(name, &pin.name, input) else {
            continue;
        };
        let Some(pair) = body.pins.iter().find(|p| p.name == other) else {
            panic!("{context} missing {other}")
        };
        for (member, positive) in [(pin, true), (pair, false)] {
            assert_eq!(
                member.position_nm[0] > center,
                driver,
                "{context} differential side"
            );
            wanted.push((member.position_nm[1], positive));
        }
    }
    assert!(!wanted.is_empty(), "{context} missing differential pins");
    check_sign_marks(body, center, driver, &mut wanted, context);
}

fn check_sign_marks(
    body: &Drawing,
    center: i32,
    right: bool,
    wanted: &mut [(i32, bool)],
    context: &str,
) {
    const LONGEST_MARK_NM: u32 = 1_270_000;
    let mut horizontal = Vec::new();
    let mut vertical = Vec::new();
    for graphic in &body.artwork.graphics {
        let Geometry::Polyline { points } = &graphic.geometry else {
            continue;
        };
        let [a, b] = points.as_slice() else {
            continue;
        };
        let middle = [i32::midpoint(a[0], b[0]), i32::midpoint(a[1], b[1])];
        let length = a[0].abs_diff(b[0]).max(a[1].abs_diff(b[1]));
        if (middle[0] > center) != right || length == 0 || length > LONGEST_MARK_NM {
            continue;
        }
        if a[1] == b[1] {
            horizontal.push(middle);
        } else if a[0] == b[0] {
            vertical.push(middle);
        }
    }
    // A plus is a horizontal stroke crossed at its middle by a vertical stroke.
    let mut marks: Vec<(i32, bool)> = horizontal
        .iter()
        .map(|middle| (middle[1], vertical.contains(middle)))
        .collect();
    marks.sort_unstable();
    wanted.sort_unstable();
    assert_eq!(marks.as_slice(), wanted, "{context} polarity marks");
}

// Pair signed names first, then Y with Z, then A with B at receiver inputs.
// The dual transceiver puts receivers on the right, facing left.
fn check_channels(
    name: &str,
    body: &Drawing,
    channels: &mut [(i32, bool)],
    loads: &mut [i32],
    context: &str,
) {
    let mut wanted = Vec::new();
    let mut terminated = Vec::new();
    for pin in &body.pins {
        if pin.name.starts_with("EN") {
            continue;
        }
        let input = pin.electrical == "input";
        let Some(partner) = complement(name, &pin.name, input) else {
            continue;
        };
        let Some(other) = body
            .pins
            .iter()
            .find(|p| p.name == partner && (p.electrical == "input") == input)
        else {
            continue;
        };
        let mid = i32::midpoint(pin.position_nm[1], other.position_nm[1]);
        let right = !matches!(
            name,
            "SN65LVDS1050" | "SN65C1168" | "SN75C1167" | "SN65LVDM051" | "SN75LBC179A"
        ) || partner.ends_with('Z');
        wanted.push((mid, right));
        if input && has_termination(name) {
            terminated.push(mid);
        }
    }
    wanted.sort_unstable();
    channels.sort_unstable();
    assert_eq!(channels, wanted.as_slice(), "{context} signal directions");
    loads.sort_unstable();
    terminated.sort_unstable();
    assert_eq!(loads, terminated.as_slice(), "{context} termination rows");
    if matches!(
        name,
        "DS90LV012A"
            | "DS90LT012A"
            | "ADN4661"
            | "ADN4662"
            | "ADN4668ARUZ"
            | "MAX9111EKA+"
            | "MAX9122"
            | "MAX9130"
            | "MAX9173"
            | "MAX9173ETE"
            | "NB3N4666C"
            | "NBA3N012CSN"
            | "MAX3030E"
            | "MAX3094E"
            | "MAX3097E"
            | "MAX3280E"
    ) {
        check_polarity(name, body, context);
    }
}

#[test]
fn cern_lvds_channels() -> Result<(), String> {
    check_devices("cern/SchLib/Analog & Interface", "Alternate", DEVICES)
}

const DEVICES: &[(&str, &[Bank])] = &[
    (
        "SN65C1168",
        &[Bank {
            pins: "12:2DE:i 4:1DE:i 15:1D:i 3:1R:o 9:2D:i 5:2R:o 16:VCC:w \
                   14:1Y:t 13:1Z:t 2:1A:i 1:1B:i 10:2Y:t 11:2Z:t 6:2A:i 7:2B:i 8:GND:w",
            right: 2,
            left: 2,
            terminated: 0,
        }],
    ),
    (
        "SN75C1167",
        &[Bank {
            pins: "12:DE:i 4:~{RE}:i 15:1D:i 3:1R:t 9:2D:i 5:2R:t 16:VCC:w \
                   14:1Y:t 13:1Z:t 2:1A:i 1:1B:i 10:2Y:t 11:2Z:t 6:2A:i 7:2B:i 8:GND:w",
            right: 2,
            left: 2,
            terminated: 0,
        }],
    ),
    (
        "SN65LVDM051",
        &[Bank {
            pins: "15:1D:i 4:1DE:i 3:1R:o 9:2D:i 12:2DE:i 5:2R:o 16:VCC:w \
                   14:1Y:t 13:1Z:t 2:1A:i 1:1B:i 10:2Y:t 11:2Z:t 6:2A:i 7:2B:i 8:GND:w",
            right: 2,
            left: 2,
            terminated: 0,
        }],
    ),
    (
        "SN75LBC179A",
        &[Bank {
            pins: "2:R:o 3:D:i 1:VCC:w 8:A:i 7:B:i 5:Y:o 6:Z:o 4:GND:w",
            right: 1,
            left: 1,
            terminated: 0,
        }],
    ),
    (
        "SN65LVDS100",
        &[Bank {
            pins: "2:A:i 3:B:i 4:VBB:o 8:VCC:w 7:Y:o 6:Z:o 1:NC:n 5:GND:w",
            right: 2,
            left: 0,
            terminated: 0,
        }],
    ),
    (
        "SN65LVDS101",
        &[Bank {
            pins: "2:A:i 3:B:i 4:VBB:o 8:VCC:w 7:Y:o 6:Z:o 1:NC:n 5:GND:w",
            right: 2,
            left: 0,
            terminated: 0,
        }],
    ),
    (
        "SN65LVDS104",
        &[Bank {
            pins: "1:EN1:i 2:EN2:i 3:EN3:i 8:EN4:i 6:A:i 7:B:i 16:1Y:t 15:1Z:t \
                   14:2Y:t 13:2Z:t 12:3Y:t 11:3Z:t 10:4Y:t 9:4Z:t 4:VCC:w 5:GND:w",
            right: 5,
            left: 0,
            terminated: 0,
        }],
    ),
    (
        "SN65LVDS108",
        &[Bank {
            pins: "5:ENM:i 6:ENA:i 7:ENB:i 8:ENC:i 9:END:i 12:ENE:i 13:ENF:i 14:ENG:i \
                   15:ENH:i 10:A:i 11:B:i 4:NC:n 16:NC:n 20:NC:n 21:NC:n 38:NC:n \
                   37:AY:t 36:AZ:t 35:BY:t 34:BZ:t 33:CY:t 32:CZ:t 31:DY:t 30:DZ:t \
                   29:EY:t 28:EZ:t 27:FY:t 26:FZ:t 25:GY:t 24:GZ:t 23:HY:t 22:HZ:t \
                   2:VCC:w 18:VCC:w 1:GND:w 3:GND:w 17:GND:w 19:GND:w",
            right: 9,
            left: 0,
            terminated: 0,
        }],
    ),
    (
        "SN65LVDS22",
        &[Bank {
            pins: "2:1A:i 1:1B:i 4:1DE:i 12:2DE:i 3:S0:i 5:S1:i 6:2A:i 7:2B:i \
                   15:VCC:w 16:VCC:w 14:1Y:t 13:1Z:t 10:2Y:t 11:2Z:t 8:GND:w 9:GND:w",
            right: 4,
            left: 0,
            terminated: 0,
        }],
    ),
    (
        "MAX3030E",
        &[Bank {
            pins: "4:EN:i 12:~{EN}:i 1:DI1:i 7:DI2:i 9:DI3:i 15:DI4:i 16:VCC:w 2:DO1+:t \
                   3:DO1-:t 6:DO2+:t 5:DO2-:t 10:DO3+:t 11:DO3-:t 14:DO4+:t 13:DO4-:t 8:GND:w",
            right: 4,
            left: 0,
            terminated: 0,
        }],
    ),
    (
        "MAX3094E",
        &[Bank {
            pins: "4:ENAC:i 12:ENBD:i 2:A+:i 1:A-:i 14:B+:i 15:B-:i 6:C+:i 7:C-:i \
                   10:D+:i 9:D-:i 16:VCC:w 3:YA:t 13:YB:t 5:YC:t 11:YD:t 8:GND:w",
            right: 4,
            left: 0,
            terminated: 0,
        }],
    ),
    (
        "MAX3097E",
        &[Bank {
            pins: "1:A+:i 2:A-:i 3:B+:i 4:B-:i 5:Z+:i 6:Z-:i 16:VCC:w 15:ALARMA:o \
                   14:OUTA:o 13:ALARMB:o 12:OUTB:o 11:ALARMZ:o 10:OUTZ:o 9:ALARMD:o 8:DELAY:p 7:GND:w",
            right: 3,
            left: 0,
            terminated: 0,
        }],
    ),
    (
        "MAX3280E",
        &[Bank {
            pins: "5:A:i 4:B:i 1:VCC:w 3:RO:o 2:GND:w",
            right: 1,
            left: 0,
            terminated: 0,
        }],
    ),
    (
        "ADN4661",
        &[Bank {
            pins: "2:DIN:i 1:VCC:w 3:NC:n 7:DOUT+:o 8:DOUT-:o 4:GND:w 5:NC:n 6:NC:n",
            right: 1,
            left: 0,
            terminated: 0,
        }],
    ),
    (
        "ADN4662",
        &[Bank {
            pins: "2:RIN+:i 1:RIN-:i 8:VCC:w 3:NC:n 4:NC:n 7:ROUT:o 5:GND:w 6:NC:n",
            right: 1,
            left: 0,
            terminated: 0,
        }],
    ),
    (
        "ADN4668ARUZ",
        &[Bank {
            pins: "2:RI1+:i 1:RI1-:i 3:RI2+:i 4:RI2-:i 6:RI3+:i 5:RI3-:i 7:RI4+:i 8:RI4-:i 16:EN:i 9:~{EN}:i 15:RO1:t 14:RO2:t 11:RO3:t 10:RO4:t 13:VCC:w 12:GND:w",
            right: 4,
            left: 0,
            terminated: 0,
        }],
    ),
    (
        "MAX9111EKA+",
        &[Bank {
            pins: "7:IN+:i 8:IN-:i 4:NC:n 1:VCC:w 3:OUT:o 5:NC:n 6:NC:n 2:GND:w",
            right: 1,
            left: 0,
            terminated: 0,
        }],
    ),
    (
        "MAX9122",
        &[Bank {
            pins: "2:IN1+:i 1:IN1-:i 3:IN2+:i 4:IN2-:i 6:IN3+:i 5:IN3-:i 7:IN4+:i 8:IN4-:i 16:EN:i 9:~{EN}:i 15:OUT1:t 14:OUT2:t 11:OUT3:t 10:OUT4:t 13:VCC:w 12:GND:w",
            right: 4,
            left: 0,
            terminated: 4,
        }],
    ),
    (
        "MAX9130",
        &[Bank {
            pins: "4:IN+:i 3:IN-:i 1:VCC:w 6:OUT:o 5:GND:w 2:GND:w",
            right: 1,
            left: 0,
            terminated: 0,
        }],
    ),
    (
        "MAX9173",
        &[Bank {
            pins: "2:IN1+:i 1:IN1-:i 3:IN2+:i 4:IN2-:i 6:IN3+:i 5:IN3-:i 7:IN4+:i 8:IN4-:i 16:EN:i 9:~{EN}:i 15:OUT1:t 14:OUT2:t 11:OUT3:t 10:OUT4:t 13:VCC:w 12:GND:w",
            right: 4,
            left: 0,
            terminated: 0,
        }],
    ),
    (
        "MAX9173ETE",
        &[Bank {
            pins: "16:IN1+:i 15:IN1-:i 1:IN2+:i 2:IN2-:i 4:IN3+:i 3:IN3-:i 5:IN4+:i 6:IN4-:i 14:EN:i 7:~{EN}:i 13:OUT1:t 12:OUT2:t 9:OUT3:t 8:OUT4:t 11:VCC:w 10:GND:w 17:EP:w",
            right: 4,
            left: 0,
            terminated: 0,
        }],
    ),
    (
        "NB3N4666C",
        &[Bank {
            pins: "2:IN1:i 1:~{IN1}:i 6:IN2:i 7:~{IN2}:i 10:IN3:i 9:~{IN3}:i 14:IN4:i 15:~{IN4}:i 4:EN:i 12:~{EN}:i 3:OUT1:t 5:OUT2:t 11:OUT3:t 13:OUT4:t 16:VCC:w 8:GND:w",
            right: 4,
            left: 0,
            terminated: 0,
        }],
    ),
    (
        "NBA3N012CSN",
        &[Bank {
            pins: "3:IN+:i 4:IN-:i 1:VDD:w 5:Q:o 2:GND:w",
            right: 1,
            left: 0,
            terminated: 1,
        }],
    ),
    (
        "DS90LT012A",
        &[Bank {
            pins: "3:IN+:i 4:IN-:i 1:VDD:w 5:TTLOUT:o 2:GND:w",
            right: 1,
            left: 0,
            terminated: 1,
        }],
    ),
    (
        "DS90LV011A",
        &[Bank {
            pins: "5:TTLIN:i 1:VDD:w 4:OUT+:o 3:OUT-:o 2:GND:w",
            right: 1,
            left: 0,
            terminated: 0,
        }],
    ),
    (
        "DS90LV012A",
        &[Bank {
            pins: "4:IN-:i 3:IN+:i 1:VDD:w 5:TTLOUT:o 2:GND:w",
            right: 1,
            left: 0,
            terminated: 0,
        }],
    ),
    (
        "DS90LV027AQ",
        &[Bank {
            pins: "2:DI1:i 3:DI2:i 1:VCC:w 7:DO1+:o 8:DO1-:o 6:DO2+:o 5:DO2-:o 4:GND:w",
            right: 2,
            left: 0,
            terminated: 0,
        }],
    ),
    (
        "DS90LV048A",
        &[Bank {
            pins: "2:RI1+:i 1:RI1-:i 3:RI2+:i 4:RI2-:i 6:RI3+:i 5:RI3-:i 7:RI4+:i 8:RI4-:i 16:EN:i 9:~{EN}:i 15:RO1:t 14:RO2:t 11:RO3:t 10:RO4:t 13:VCC:w 12:GND:w",
            right: 4,
            left: 0,
            terminated: 0,
        }],
    ),
    (
        "DS90LVRA2",
        &[Bank {
            pins: "2:+RIN1:i 1:-RIN1:i 3:+RIN2:i 4:-RIN2:i 8:VCC:w 7:ROUT1:o 6:ROUT2:o 5:GND:w",
            right: 2,
            left: 0,
            terminated: 0,
        }],
    ),
    (
        "DS9637A",
        &[Bank {
            pins: "8:+INA:i 7:-INA:i 6:+INB:i 5:-INB:i 1:VCC:w 2:OUTA:o 3:OUTB:o 4:GND:w",
            right: 2,
            left: 0,
            terminated: 0,
        }],
    ),
    (
        "SN75172DW",
        &[Bank {
            pins: "1:1A:i 9:2A:i 11:3A:i 19:4A:i 5:G:i 15:~{G}:i 3:NC:n 20:VCC:w 2:1Y:t 4:1Z:t 8:2Y:t 6:2Z:t 12:3Y:t 14:3Z:t 18:4Y:t 16:4Z:t 17:NC:n 13:NC:n 7:NC:n 10:GND:w",
            right: 4,
            left: 0,
            terminated: 0,
        }],
    ),
    (
        "SN75172N",
        &[Bank {
            pins: "1:1A:i 7:2A:i 9:3A:i 15:4A:i 4:G:i 12:~{G}:i 16:VCC:w 2:1Y:t 3:1Z:t 6:2Y:t 5:2Z:t 10:3Y:t 11:3Z:t 14:4Y:t 13:4Z:t 8:GND:w",
            right: 4,
            left: 0,
            terminated: 0,
        }],
    ),
    (
        "SN75ALS191",
        &[Bank {
            pins: "2:1A:i 3:2A:i 1:VCC:w 8:1Y:o 7:1Z:o 6:2Y:o 5:2Z:o 4:GND:w",
            right: 2,
            left: 0,
            terminated: 0,
        }],
    ),
    (
        "SNx5LVDT390",
        &[Bank {
            pins: "1:1A:i 2:1B:i 3:2A:i 4:2B:i 5:3A:i 6:3B:i 7:4A:i 8:4B:i 16:EN1,2:i 9:EN3,4:i 15:1Y:t 14:2Y:t 11:3Y:t 10:4Y:t 13:VCC:w 12:GND:w",
            right: 4,
            left: 0,
            terminated: 4,
        }],
    ),
    (
        "SNx5LVDx390",
        &[Bank {
            pins: "1:1A:i 2:1B:i 3:2A:i 4:2B:i 5:3A:i 6:3B:i 7:4A:i 8:4B:i 16:EN1,2:i 9:EN3,4:i 15:1Y:t 14:2Y:t 11:3Y:t 10:4Y:t 13:VCC:w 12:GND:w",
            right: 4,
            left: 0,
            terminated: 0,
        }],
    ),
    (
        "SN65LVDS1050",
        &[Bank {
            pins: "15:1D:i 12:DE:i 9:2D:i 3:1R:t 4:~{RE}:i 5:2R:t 16:VCC:w 14:1Y:t 13:1Z:t 10:2Y:t 11:2Z:t 2:1A:i 1:1B:i 6:2A:i 7:2B:i 8:GND:w",
            right: 2,
            left: 2,
            terminated: 0,
        }],
    ),
    (
        "SN65LVDS1D",
        &[Bank {
            pins: "2:D:i 1:VCC:w 3:NC:n 7:Y:o 8:Z:o 4:GND:w 5:NC:n 6:NC:n",
            right: 1,
            left: 0,
            terminated: 0,
        }],
    ),
    (
        "SN65LVDS1DBV",
        &[Bank {
            pins: "5:D:i 1:VCC:w 4:Y:o 3:Z:o 2:GND:w",
            right: 1,
            left: 0,
            terminated: 0,
        }],
    ),
    (
        "SN65LVDS2D",
        &[Bank {
            pins: "2:A:i 1:B:i 8:VCC:w 3:NC:n 7:R:o 5:GND:w 4:NC:n 6:NC:n",
            right: 1,
            left: 0,
            terminated: 0,
        }],
    ),
    (
        "SN65LVDS2DBV",
        &[Bank {
            pins: "3:A:i 4:B:i 1:VCC:w 5:R:o 2:GND:w",
            right: 1,
            left: 0,
            terminated: 0,
        }],
    ),
    (
        "SN65LVDS34",
        &[Bank {
            pins: "8:1A:i 7:1B:i 6:2A:i 5:2B:i 1:VCC:w 2:1Y:o 3:2Y:o 4:GND:w",
            right: 2,
            left: 0,
            terminated: 0,
        }],
    ),
    (
        "SN65LVDS348",
        &[Bank {
            pins: "2:RIN1+:i 1:RIN1-:i 3:RIN2+:i 4:RIN2-:i 6:RIN3+:i 5:RIN3-:i 7:RIN4+:i 8:RIN4-:i 16:EN:i 9:~{EN}:i 13:VCC:w 15:ROUT1:t 14:ROUT2:t 11:ROUT3:t 10:ROUT4:t 12:GND:w",
            right: 4,
            left: 0,
            terminated: 0,
        }],
    ),
    (
        "SN65LVDS386",
        &[
            Bank {
                pins: "1:A1A:i 2:A1B:i 3:A2A:i 4:A2B:i 5:A3A:i 6:A3B:i 7:A4A:i 8:A4B:i 60:ENA:i 59:A1Y:t 58:A2Y:t 57:A3Y:t 56:A4Y:t",
                right: 4,
                left: 0,
                terminated: 0,
            },
            Bank {
                pins: "9:B1A:i 10:B1B:i 11:B2A:i 12:B2B:i 13:B3A:i 14:B3B:i 15:B4A:i 16:B4B:i 55:ENB:i 54:B1Y:t 53:B2Y:t 52:B3Y:t 51:B4Y:t",
                right: 4,
                left: 0,
                terminated: 0,
            },
            Bank {
                pins: "17:C1A:i 18:C1B:i 19:C2A:i 20:C2B:i 21:C3A:i 22:C3B:i 23:C4A:i 24:C4B:i 42:ENC:i 46:C1Y:t 45:C2Y:t 44:C3Y:t 43:C4Y:t",
                right: 4,
                left: 0,
                terminated: 0,
            },
            Bank {
                pins: "25:D1A:i 26:D1B:i 27:D2A:i 28:D2B:i 29:D3A:i 30:D3B:i 31:D4A:i 32:D4B:i 37:END:i 41:D1Y:t 40:D2Y:t 39:D3Y:t 38:D4Y:t",
                right: 4,
                left: 0,
                terminated: 0,
            },
            Bank {
                pins: "34:VCC:w 35:VCC:w 48:VCC:w 49:VCC:w 62:VCC:w 63:VCC:w 33:GND:w 36:GND:w 47:GND:w 50:GND:w 61:GND:w 64:GND:w",
                right: 0,
                left: 0,
                terminated: 0,
            },
        ],
    ),
    (
        "SN65LVDS387",
        &[
            Bank {
                pins: "6:A1A:i 7:A2A:i 8:A3A:i 9:A4A:i 5:ENA:i 64:A1Y:t 63:A1Z:t 62:A2Y:t 61:A2Z:t 60:A3Y:t 59:A3Z:t 58:A4Y:t 57:A4Z:t",
                right: 4,
                left: 0,
                terminated: 0,
            },
            Bank {
                pins: "11:B1A:i 12:B2A:i 13:B3A:i 14:B4A:i 10:ENB:i 56:B1Y:t 55:B1Z:t 54:B2Y:t 53:B2Z:t 52:B3Y:t 51:B3Z:t 50:B4Y:t 49:B4Z:t",
                right: 4,
                left: 0,
                terminated: 0,
            },
            Bank {
                pins: "19:C1A:i 20:C2A:i 21:C3A:i 22:C4A:i 23:ENC:i 48:C1Y:t 47:C1Z:t 46:C2Y:t 45:C2Z:t 44:C3Y:t 43:C3Z:t 42:C4Y:t 41:C4Z:t",
                right: 4,
                left: 0,
                terminated: 0,
            },
            Bank {
                pins: "24:D1A:i 25:D2A:i 26:D3A:i 27:D4A:i 28:END:i 40:D1Y:t 39:D1Z:t 38:D2Y:t 37:D2Z:t 36:D3Y:t 35:D3Z:t 34:D4Y:t 33:D4Z:t",
                right: 4,
                left: 0,
                terminated: 0,
            },
            Bank {
                pins: "2:VCC:w 3:VCC:w 16:VCC:w 17:VCC:w 30:VCC:w 31:VCC:w 1:GND:w 4:GND:w 15:GND:w 18:GND:w 29:GND:w 32:GND:w",
                right: 0,
                left: 0,
                terminated: 0,
            },
        ],
    ),
    (
        "SN65LVDS388A",
        &[
            Bank {
                pins: "1:A1A:i 2:A1B:i 3:A2A:i 4:A2B:i 6:B1A:i 7:B1B:i 8:B2A:i 9:B2B:i 36:ENA:i 33:ENB:i 35:A1Y:t 34:A2Y:t 32:B1Y:t 31:B2Y:t",
                right: 4,
                left: 0,
                terminated: 0,
            },
            Bank {
                pins: "11:C1A:i 12:C1B:i 13:C2A:i 14:C2B:i 16:D1A:i 17:D1B:i 18:D2A:i 19:D2B:i 25:ENC:i 22:END:i 27:C1Y:t 26:C2Y:t 24:D1Y:t 23:D2Y:t",
                right: 4,
                left: 0,
                terminated: 0,
            },
            Bank {
                pins: "21:VCC:w 37:VCC:w 29:DVCC:w 5:AGND:w 10:AGND:w 15:AGND:w 20:GND:w 38:GND:w 28:DGND:w 30:DGND:w",
                right: 0,
                left: 0,
                terminated: 0,
            },
        ],
    ),
    (
        "SN65LVDS389",
        &[
            Bank {
                pins: "5:A1A:i 6:A2A:i 7:A3A:i 8:A4A:i 4:ENA:i 38:A1Y:t 37:A1Z:t 36:A2Y:t 35:A2Z:t 34:A3Y:t 33:A3Z:t 32:A4Y:t 31:A4Z:t",
                right: 4,
                left: 0,
                terminated: 0,
            },
            Bank {
                pins: "12:B1A:i 13:B2A:i 14:B3A:i 15:B4A:i 16:ENB:i 27:B1Y:t 26:B1Z:t 25:B2Y:t 24:B2Z:t 23:B3Y:t 22:B3Z:t 21:B4Y:t 20:B4Z:t",
                right: 4,
                left: 0,
                terminated: 0,
            },
            Bank {
                pins: "28:NC:n 29:NC:n 30:NC:n 2:VCC:w 10:VCC:w 18:VCC:w 1:GND:w 3:GND:w 9:GND:w 11:GND:w 17:GND:w 19:GND:w",
                right: 0,
                left: 0,
                terminated: 0,
            },
        ],
    ),
    (
        "SN65LVDS390",
        &[Bank {
            pins: "1:1A:i 2:1B:i 3:2A:i 4:2B:i 5:3A:i 6:3B:i 7:4A:i 8:4B:i 16:EN1,2:i 9:EN3,4:i 15:1Y:t 14:2Y:t 11:3Y:t 10:4Y:t 13:VCC:w 12:GND:w",
            right: 4,
            left: 0,
            terminated: 0,
        }],
    ),
    (
        "SN65LVDS391",
        &[Bank {
            pins: "2:1A:i 3:2A:i 6:3A:i 7:4A:i 1:EN1,2:i 8:EN3,4:i 16:1Y:t 15:1Z:t 14:2Y:t 13:2Z:t 12:3Y:t 11:3Z:t 10:4Y:t 9:4Z:t 4:VCC:w 5:GND:w",
            right: 4,
            left: 0,
            terminated: 0,
        }],
    ),
    (
        "SN65LVDS4",
        &[Bank {
            pins: "2:A:i 3:B:i 4:NC:n 5:VCC:w 10:VDD:w 8:R:o 6:NC:n 9:NC:n 1:GND:w 7:GND:w",
            right: 1,
            left: 0,
            terminated: 0,
        }],
    ),
    (
        "SN65LVDT2D",
        &[Bank {
            pins: "2:A:i 1:B:i 8:VCC:w 7:R:o 5:GND:w 3:NC:n 4:NC:n 6:NC:n",
            right: 1,
            left: 0,
            terminated: 1,
        }],
    ),
    (
        "SN65LVDT2DBV",
        &[Bank {
            pins: "3:A:i 4:B:i 1:VCC:w 5:R:o 2:GND:w",
            right: 1,
            left: 0,
            terminated: 1,
        }],
    ),
    (
        "SN65LVDT388A",
        &[
            Bank {
                pins: "1:A1A:i 2:A1B:i 3:A2A:i 4:A2B:i 6:B1A:i 7:B1B:i 8:B2A:i 9:B2B:i 36:ENA:i 33:ENB:i 35:A1Y:t 34:A2Y:t 32:B1Y:t 31:B2Y:t",
                right: 4,
                left: 0,
                terminated: 4,
            },
            Bank {
                pins: "11:C1A:i 12:C1B:i 13:C2A:i 14:C2B:i 16:D1A:i 17:D1B:i 18:D2A:i 19:D2B:i 25:ENC:i 22:END:i 27:C1Y:t 26:C2Y:t 24:D1Y:t 23:D2Y:t",
                right: 4,
                left: 0,
                terminated: 4,
            },
            Bank {
                pins: "21:VCC:w 37:VCC:w 29:DVCC:w 5:AGND:w 10:AGND:w 15:AGND:w 20:GND:w 38:GND:w 28:DGND:w 30:DGND:w",
                right: 0,
                left: 0,
                terminated: 0,
            },
        ],
    ),
    (
        "SN75LVDS391",
        &[Bank {
            pins: "2:1A:i 3:2A:i 6:3A:i 7:4A:i 1:EN1,2:i 8:EN3,4:i 16:1Y:t 15:1Z:t 14:2Y:t 13:2Z:t 12:3Y:t 11:3Z:t 10:4Y:t 9:4Z:t 4:VCC:w 5:GND:w",
            right: 4,
            left: 0,
            terminated: 0,
        }],
    ),
];
