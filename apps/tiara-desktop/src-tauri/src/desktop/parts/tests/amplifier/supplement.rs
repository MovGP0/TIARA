//! Additional CERN amplifier and comparator layouts, including the quad DSL driver.
use super::CernLead;

const TLV7031QDBV: &[CernLead] = &[
    ("1", "OUT", "output"),
    ("2", "V-", "power_in"),
    ("3", "IN+", "input"),
    ("4", "IN-", "input"),
    ("5", "V+", "power_in"),
];

const AD8271: &[CernLead] = &[
    ("1", "P1", "passive"),
    ("2", "P2", "passive"),
    ("3", "P3", "passive"),
    ("4", "P4", "passive"),
    ("5", "-Vs", "power_in"),
    ("6", "+Vs", "power_in"),
    ("7", "OUT", "output"),
    ("8", "N1", "passive"),
    ("9", "N2", "passive"),
    ("10", "N3", "passive"),
];
const AD8274: &[CernLead] = &[
    ("1", "REF", "passive"),
    ("2", "IN-", "passive"),
    ("3", "IN+", "passive"),
    ("4", "-Vs", "power_in"),
    ("5", "SENSE", "passive"),
    ("6", "OUT", "output"),
    ("7", "+Vs", "power_in"),
    ("8", "NC", "no_connect"),
];
const AD8274_A: &[CernLead] = &[
    ("1", "REF", "passive"),
    ("2", "IN-", "passive"),
    ("3", "IN+", "passive"),
    ("4", "-Vs", "power_in"),
    ("5", "SENSE", "passive"),
    ("6", "OUT", "output"),
    ("7", "+Vs", "power_in"),
    ("8", "NC", "no_connect"),
];

const INA225: &[CernLead] = &[
    ("1", "IN+", "input"),
    ("2", "GND", "power_in"),
    ("3", "VS", "power_in"),
    ("4", "VO", "output"),
    ("5", "GS0", "input"),
    ("6", "GS1", "input"),
    ("7", "REF", "input"),
    ("8", "IN-", "input"),
];
const INA293B: &[CernLead] = &[
    ("1", "OUT", "output"),
    ("2", "GND", "power_in"),
    ("3", "VS", "power_in"),
    ("4", "IN+", "input"),
    ("5", "IN-", "input"),
];
const INA823: &[CernLead] = &[
    ("1", "RG", "passive"),
    ("2", "VIN-", "input"),
    ("3", "VIN+", "input"),
    ("4", "V-", "power_in"),
    ("5", "REF", "input"),
    ("6", "VO", "output"),
    ("7", "V+", "power_in"),
    ("8", "RG", "passive"),
];

const LMH6609MF: &[CernLead] = &[
    ("1", "OUT", "output"),
    ("2", "V-", "power_in"),
    ("3", "IN+", "input"),
    ("4", "IN-", "input"),
    ("5", "V+", "power_in"),
];
const OPA593: &[CernLead] = &[
    ("1", "E/D_COM", "input"),
    ("2", "NC", "no_connect"),
    ("3", "IN-", "input"),
    ("4", "IN+", "input"),
    ("5", "NC", "no_connect"),
    ("6", "V-", "power_in"),
    ("7", "~{C_FLAG}", "open_collector"),
    ("8", "~{T_FLAG}", "open_collector"),
    ("9", "VO", "tri_state"),
    ("10", "V+", "power_in"),
    ("11", "ILIM", "input"),
    ("12", "E/D", "input"),
    ("13", "EP", "passive"),
];

const PGA205: &[CernLead] = &[
    ("1", "Vo1", "output"),
    ("2", "NC", "no_connect"),
    ("3", "NC", "no_connect"),
    ("4", "VIN-", "input"),
    ("5", "VIN+", "input"),
    ("6", "VosAdj", "passive"),
    ("7", "VosAdj", "passive"),
    ("8", "V-", "power_in"),
    ("9", "Vo2", "output"),
    ("10", "REF", "input"),
    ("11", "Vo", "output"),
    ("12", "FB", "input"),
    ("13", "V+", "power_in"),
    ("14", "DGND", "power_in"),
    ("15", "A0", "input"),
    ("16", "A1", "input"),
];
const PGA849: &[CernLead] = &[
    ("1", "A2", "input"),
    ("2", "IN+", "input"),
    ("3", "IN-", "input"),
    ("4", "A0", "input"),
    ("5", "A1", "input"),
    ("6", "VS+", "power_in"),
    ("7", "LVDD", "power_in"),
    ("8", "NC", "no_connect"),
    ("9", "DA_IN+", "input"),
    ("10", "REF", "input"),
    ("11", "OUT", "output"),
    ("12", "DA_IN-", "input"),
    ("13", "NC", "no_connect"),
    ("14", "LVSS", "power_in"),
    ("15", "VS-", "power_in"),
    ("16", "DGND", "power_in"),
    ("17", "EP", "passive"),
];
const THS6204IPWP: &[CernLead] = &[
    ("1", "VS-", "power_in"),
    ("2", "BIAS-1/D1_D2", "input"),
    ("3", "BIAS-2/D1_D2", "input"),
    ("4", "D1_IN+", "input"),
    ("5", "D2_IN+", "input"),
    ("6", "GND", "power_in"),
    ("7", "IADJ", "passive"),
    ("8", "D3_IN+", "input"),
    ("9", "D4_IN+", "input"),
    ("10", "BIAS-2/D3_D4", "input"),
    ("11", "BIAS-1/D3_D4", "input"),
    ("12", "VS-", "power_in"),
    ("13", "VS+", "power_in"),
    ("14", "D4_OUT", "output"),
    ("15", "D4_IN-", "input"),
    ("16", "D3_IN-", "input"),
    ("17", "D3_OUT", "output"),
    ("18", "NC", "no_connect"),
    ("19", "NC", "no_connect"),
    ("20", "D2_OUT", "output"),
    ("21", "D2_IN-", "input"),
    ("22", "D1_IN-", "input"),
    ("23", "D1_OUT", "output"),
    ("24", "VS+", "power_in"),
    ("25", "EP", "passive"),
];

const TLV9001IDCK: &[CernLead] = &[
    ("1", "IN+", "input"),
    ("2", "V-", "power_in"),
    ("3", "IN-", "input"),
    ("4", "OUT", "output"),
    ("5", "V+", "power_in"),
];

const QPL1823: &[CernLead] = &[
    ("1", "NC", "no_connect"),
    ("2", "RF_IN+", "input"),
    ("3", "GND", "power_in"),
    ("4", "GND", "power_in"),
    ("5", "RF_IN-", "input"),
    ("6", "NC", "no_connect"),
    ("7", "IADJ", "passive"),
    ("8", "RF_OUT-/VDD2", "output"),
    ("9", "VG2", "passive"),
    ("10", "NC", "no_connect"),
    ("11", "RF_OUT+/VDD", "output"),
    ("12", "NC", "no_connect"),
    ("13", "EP/GND", "power_in"),
];
const TQP3M9018: &[CernLead] = &[
    ("1", "NIC", "passive"),
    ("2", "RFIN", "input"),
    ("3", "NIC", "passive"),
    ("4", "NIC", "passive"),
    ("5", "NIC", "passive"),
    ("6", "NIC", "passive"),
    ("7", "NIC", "passive"),
    ("8", "NIC", "passive"),
    ("9", "NIC", "passive"),
    ("10", "NIC", "passive"),
    ("11", "RFOUT/VDD", "output"),
    ("12", "NIC", "passive"),
    ("13", "NIC", "passive"),
    ("14", "NIC", "passive"),
    ("15", "NIC", "passive"),
    ("16", "NIC", "passive"),
    ("17", "GND", "power_in"),
];

pub(super) const CHANNELS: &[(&str, &[&[CernLead]])] = &[
    ("TLV7031QDBV", &[TLV7031QDBV]),
    ("AD8271", &[AD8271]),
    ("AD8274", &[AD8274]),
    ("AD8274_a", &[AD8274_A]),
    ("INA225", &[INA225]),
    ("INA293B", &[INA293B]),
    ("INA823", &[INA823]),
    ("LMH6609MF", &[LMH6609MF]),
    ("OPA593", &[OPA593]),
    ("PGA205", &[PGA205]),
    ("PGA849", &[PGA849]),
    ("THS6204IPWP", &[THS6204IPWP]),
    ("TLV9001IDCK", &[TLV9001IDCK]),
    ("QPL1823", &[QPL1823]),
    ("TQP3M9018", &[TQP3M9018]),
];

type Pads = &'static [&'static str];

/// Checks the pad order, bonds and rectangular view of one amplifier drawing.
pub(super) fn check(name: &str, body: &tiara_parts::drawing::Drawing) -> Result<(), String> {
    let base = name.trim_end_matches(" [alt]");
    let alternate = base != name;

    let (first, second) = input_groups(base)?;
    let (uppers, lowers) = if alternate {
        (second, first)
    } else {
        (first, second)
    };
    for upper in uppers {
        for lower in lowers {
            check_above(name, upper, lower, body)?;
        }
    }
    for column in fixed_columns(base) {
        for pair in column.windows(2) {
            if let [upper, lower] = pair {
                check_above(name, upper, lower, body)?;
            }
        }
    }

    if base == "THS6204IPWP" {
        for (negative, positive, out) in [
            ("22", "4", "23"),
            ("21", "5", "20"),
            ("16", "8", "17"),
            ("15", "9", "14"),
        ] {
            let y = |pad: &str| body.terminal(pad).map(|p| p.position_nm[1]).ok_or(name);
            assert_eq!(
                i32::midpoint(y(negative)?, y(positive)?),
                y(out)?,
                "{name} output {out}"
            );
        }
    }
    if base == "OPA593" {
        assert_eq!(body.bonds.len(), 1, "{name} bond count");
        assert_eq!(body.bonds[0], ["6", "13"], "{name} bonded pads");
    }
    if body.style == 2 {
        if base == "TLV7031QDBV" {
            super::receivers::check_comparator_box(name, 1, body);
        } else {
            let channels = if base == "THS6204IPWP" { 4 } else { 1 };
            check_direction_box(name, channels, body);
        }
    }
    Ok(())
}

/// Input pads of the primary layout, upper group first. Alternate layouts swap the groups.
fn input_groups(base: &str) -> Result<(Pads, Pads), String> {
    let groups: (Pads, Pads) = match base {
        "TLV7031QDBV" | "LMH6609MF" => (&["4"], &["3"]),
        "AD8271" => (&["8", "9", "10"], &["1", "2", "3", "4"]),
        "AD8274" | "INA823" | "PGA849" => (&["2"], &["3"]),
        "AD8274_a" => (&["5"], &["1"]),
        "INA225" => (&["1"], &["8"]),
        "INA293B" => (&["5"], &["4"]),
        "OPA593" => (&["3"], &["4"]),
        "PGA205" => (&["4"], &["5"]),
        "THS6204IPWP" => (&["22"], &["4"]),
        "TLV9001IDCK" => (&["3"], &["1"]),
        "QPL1823" => (&["2"], &["5"]),
        // A single-ended input has no pair to order.
        "TQP3M9018" => (&[], &[]),
        _ => return Err(format!("{base} has no expected pad order")),
    };
    Ok(groups)
}

/// Further pads listed from top to bottom, in an order that no layout reverses.
fn fixed_columns(base: &str) -> &'static [Pads] {
    match base {
        "THS6204IPWP" => &[
            &["22", "4", "21", "5", "16", "8", "15", "9"],
            &["23", "20", "17", "14"],
        ],
        // The difference amplifier summing nodes straddle OUT and REF.
        "AD8271" => &[&["8", "9", "10", "1", "2", "3", "4"]],
        "PGA849" => &[&["9", "11", "10", "12"]],
        "QPL1823" => &[&["11", "8"]],
        "TQP3M9018" => &[&["11", "17"]],
        _ => &[],
    }
}

fn check_above(
    name: &str,
    upper: &str,
    lower: &str,
    body: &tiara_parts::drawing::Drawing,
) -> Result<(), String> {
    let above = body
        .terminal(upper)
        .ok_or_else(|| format!("{name} missing {upper}"))?;
    let below = body
        .terminal(lower)
        .ok_or_else(|| format!("{name} missing {lower}"))?;
    assert!(
        above.position_nm[1] > below.position_nm[1],
        "{name} pad {upper} must be above pad {lower}"
    );
    Ok(())
}

/// The rectangular view has one box and one small rightward triangle per channel.
fn check_direction_box(name: &str, channels: usize, body: &tiara_parts::drawing::Drawing) {
    use tiara_parts::drawing::Geometry;

    // Direction marks stay within two 2.54 mm grid steps, unlike amplifier outlines.
    let limit_nm = 5_080_000;
    let mut boxes = 0;
    let mut triangles = 0;
    for graphic in &body.artwork.graphics {
        match &graphic.geometry {
            Geometry::Rectangle { .. } => boxes += 1,
            Geometry::Polyline { points } => {
                if let [start, tip, corner, end] = points.as_slice()
                    && start == end
                    && start[0] == corner[0]
                {
                    assert!(tip[0] > start[0], "{name} triangle must point right");
                    assert!(
                        tip[1] > start[1].min(corner[1]) && tip[1] < start[1].max(corner[1]),
                        "{name} triangle tip must lie between its base corners"
                    );
                    assert!(
                        tip[0].abs_diff(start[0]) <= limit_nm
                            && start[1].abs_diff(corner[1]) <= limit_nm,
                        "{name} direction triangle must be small"
                    );
                    triangles += 1;
                }
            }
            _ => {}
        }
    }
    assert_eq!(boxes, 1, "{name} rectangles");
    assert_eq!(triangles, channels, "{name} direction triangles");
}
