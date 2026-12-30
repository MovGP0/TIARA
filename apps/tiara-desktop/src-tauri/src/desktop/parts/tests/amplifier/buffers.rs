//! CERN buffer, isolated amplifier and legacy amplifier package assignments.
//! Tables follow the manufacturer pin diagrams, including sparse packages.
use super::CernLead;
use tiara_parts::drawing::{Drawing, Geometry};

const BUF802IRGT_1: &[CernLead] = &[
    ("1", "VS+", "power_in"),
    ("2", "IN", "input"),
    ("3", "IN_Bias", "input"),
    ("4", "IN_Aux", "input"),
    ("5", "VS-", "power_in"),
    ("6", "Aux_Bias", "power_in"),
    ("7", "R_Bias", "input"),
    ("8", "VS-", "power_in"),
    ("9", "NC", "no_connect"),
    ("10", "VSO-", "power_in"),
    ("11", "OUT", "output"),
    ("12", "VSO+", "power_in"),
    ("13", "NC", "no_connect"),
    ("14", "CLL", "input"),
    ("15", "CLH", "input"),
    ("16", "NC", "no_connect"),
    ("17", "EP", "passive"),
];

const BUFFER_1_1: &[CernLead] = &[
    ("1", "V1+", "power_in"),
    ("2", "V2-", "power_in"),
    ("3", "NC", "no_connect"),
    ("4", "IN", "input"),
    ("5", "V1-", "power_in"),
    ("6", "NC", "no_connect"),
    ("7", "V2+", "power_in"),
    ("8", "OUT", "output"),
];

const BUFFER_2_1: &[CernLead] = &[
    ("1", "V+", "power_in"),
    ("2", "IN", "input"),
    ("3", "NC", "no_connect"),
    ("4", "V-", "power_in"),
    ("5", "NC", "no_connect"),
    ("6", "NC", "no_connect"),
    ("7", "OUT", "output"),
    ("8", "NC", "no_connect"),
];

const BUFFER_3_1: &[CernLead] = &[
    ("1", "BW", "input"),
    ("2", "NC", "no_connect"),
    ("3", "IN", "input"),
    ("4", "V-", "power_in"),
    ("5", "NC", "no_connect"),
    ("6", "OUT", "output"),
    ("7", "V+", "power_in"),
    ("8", "NC", "no_connect"),
];

const BUFFER_4_1: &[CernLead] = &[
    ("1", "BW", "input"),
    ("2", "NC", "no_connect"),
    ("3", "IN", "input"),
    ("4", "V-", "power_in"),
    ("5", "NC", "no_connect"),
    ("6", "OUT", "output"),
    ("7", "V+", "power_in"),
    ("8", "NC", "no_connect"),
    ("9", "V-", "power_in"),
];

const LME49600_1: &[CernLead] = &[
    ("1", "BW", "input"),
    ("2", "IN", "input"),
    ("3", "VEE", "power_in"),
    ("4", "OUT", "output"),
    ("5", "VCC", "power_in"),
    ("6", "TAB", "power_in"),
];

const LMH6321MR_1: &[CernLead] = &[
    ("1", "~{EF}", "open_collector"),
    ("2", "CL", "input"),
    ("3", "IN", "input"),
    ("4", "V-", "power_in"),
    ("5", "GND", "input"),
    ("6", "OUT", "output"),
    ("7", "V+", "power_in"),
    ("8", "NC", "no_connect"),
    ("9", "EP", "power_in"),
];

const LMH6321TS_1: &[CernLead] = &[
    ("1", "IN", "input"),
    ("2", "GND", "input"),
    ("3", "OUT", "output"),
    ("4", "V-", "power_in"),
    ("5", "V+", "power_in"),
    ("6", "~{EF}", "open_collector"),
    ("7", "CL", "input"),
    ("8", "TAB", "power_in"),
];

const ACPL_790B_1: &[CernLead] = &[
    ("1", "VDD1", "power_in"),
    ("2", "VIN+", "input"),
    ("3", "VIN-", "input"),
    ("4", "GND1", "power_in"),
    ("5", "GND2", "power_in"),
    ("6", "VOUT-", "output"),
    ("7", "VOUT+", "output"),
    ("8", "VDD2", "power_in"),
];

const ACPL_C87B_1: &[CernLead] = &[
    ("1", "VDD1", "power_in"),
    ("2", "VIN", "input"),
    ("3", "SHDN", "input"),
    ("4", "GND1", "power_in"),
    ("5", "GND2", "power_in"),
    ("6", "VOUT-", "output"),
    ("7", "VOUT+", "output"),
    ("8", "VDD2", "power_in"),
];

const AMC1300_1: &[CernLead] = &[
    ("1", "VDD1", "power_in"),
    ("2", "INP", "input"),
    ("3", "INN", "input"),
    ("4", "GND1", "power_in"),
    ("5", "GND2", "power_in"),
    ("6", "OUTN", "output"),
    ("7", "OUTP", "output"),
    ("8", "VDD2", "power_in"),
];

const HCPL_788J_1: &[CernLead] = &[
    ("1", "VIN+", "input"),
    ("2", "VIN-", "input"),
    ("3", "CH", "passive"),
    ("4", "CL", "passive"),
    ("5", "VDD1", "power_in"),
    ("6", "VLED+", "no_connect"),
    ("7", "VDD1", "power_in"),
    ("8", "GND1", "power_in"),
    ("9", "GND2", "power_in"),
    ("10", "VDD2", "power_in"),
    ("11", "VREF", "input"),
    ("12", "VOUT", "output"),
    ("13", "ABSVAL", "output"),
    ("14", "~{FAULT}", "open_collector"),
    ("15", "VDD2", "power_in"),
    ("16", "GND2", "power_in"),
];

const ISO122P_1: &[CernLead] = &[
    ("1", "+Vs1", "power_in"),
    ("2", "-Vs1", "power_in"),
    ("7", "VOUT", "output"),
    ("8", "GND2", "power_in"),
    ("9", "+Vs2", "power_in"),
    ("10", "-Vs2", "power_in"),
    ("15", "VIN", "input"),
    ("16", "GND1", "power_in"),
];

const ISO122U_1: &[CernLead] = &[
    ("1", "+Vs1", "power_in"),
    ("2", "-Vs1", "power_in"),
    ("13", "VOUT", "output"),
    ("14", "GND2", "power_in"),
    ("15", "+Vs2", "power_in"),
    ("16", "-Vs2", "power_in"),
    ("27", "VIN", "input"),
    ("28", "GND1", "power_in"),
];

const ISO124U_1: &[CernLead] = &[
    ("1", "+Vs1", "power_in"),
    ("2", "-Vs1", "power_in"),
    ("13", "VOUT", "output"),
    ("14", "GND2", "power_in"),
    ("15", "+Vs2", "power_in"),
    ("16", "-Vs2", "power_in"),
    ("27", "VIN", "input"),
    ("28", "GND1", "power_in"),
];

const ISO224_1: &[CernLead] = &[
    ("1", "VCAP", "passive"),
    ("2", "IN", "input"),
    ("3", "VDD1", "power_in"),
    ("4", "GND1", "power_in"),
    ("5", "GND2", "power_in"),
    ("6", "OUTN", "output"),
    ("7", "OUTP", "output"),
    ("8", "VDD2", "power_in"),
];

const L272D_1: &[CernLead] = &[
    ("1", "NC", "no_connect"),
    ("2", "NC", "no_connect"),
    ("3", "OUT", "output"),
    ("4", "+Vs", "power_in"),
    ("6", "GND", "power_in"),
    ("13", "IN+", "input"),
    ("14", "IN-", "input"),
    ("15", "NC", "no_connect"),
    ("16", "NC", "no_connect"),
];

const L272D_2: &[CernLead] = &[
    ("4", "+Vs", "power_in"),
    ("5", "OUT", "output"),
    ("6", "GND", "power_in"),
    ("7", "NC", "no_connect"),
    ("8", "NC", "no_connect"),
    ("9", "NC", "no_connect"),
    ("10", "NC", "no_connect"),
    ("11", "IN-", "input"),
    ("12", "IN+", "input"),
];

const L272M_1: &[CernLead] = &[
    ("1", "OUT", "output"),
    ("2", "+Vs", "power_in"),
    ("4", "GND", "power_in"),
    ("7", "IN+", "input"),
    ("8", "IN-", "input"),
];

const L272M_2: &[CernLead] = &[
    ("2", "+Vs", "power_in"),
    ("3", "OUT", "output"),
    ("4", "GND", "power_in"),
    ("5", "IN-", "input"),
    ("6", "IN+", "input"),
];

const LM201AD_1: &[CernLead] = &[
    ("1", "BAL/COMP", "passive"),
    ("2", "IN-", "input"),
    ("3", "IN+", "input"),
    ("4", "V-", "power_in"),
    ("5", "BALANCE", "passive"),
    ("6", "OUT", "output"),
    ("7", "V+", "power_in"),
    ("8", "COMP2", "passive"),
];

const LM2876_1: &[CernLead] = &[
    ("1", "V+", "power_in"),
    ("2", "NC", "no_connect"),
    ("3", "VO", "output"),
    ("4", "V-", "power_in"),
    ("5", "NC", "passive"),
    ("6", "NC", "no_connect"),
    ("7", "GND", "power_in"),
    ("8", "MUTE", "input"),
    ("9", "IN-", "input"),
    ("10", "IN+", "input"),
    ("11", "NC", "no_connect"),
];

const LM747CN_1: &[CernLead] = &[
    ("1", "IN-", "input"),
    ("2", "IN+", "input"),
    ("3", "OFFSET", "passive"),
    ("4", "V-", "power_in"),
    ("12", "OUT", "output"),
    ("13", "V+", "power_in"),
    ("14", "OFFSET", "passive"),
];

const LM747CN_2: &[CernLead] = &[
    ("4", "V-", "power_in"),
    ("5", "OFFSET", "passive"),
    ("6", "IN+", "input"),
    ("7", "IN-", "input"),
    ("8", "OFFSET", "passive"),
    ("9", "V+", "power_in"),
    ("10", "OUT", "output"),
    ("11", "NC", "no_connect"),
];

pub(super) const CHANNELS: &[(&str, &[&[CernLead]])] = &[
    ("BUF802IRGT", &[BUF802IRGT_1]),
    ("Buffer AmplifierType1", &[BUFFER_1_1]),
    ("Buffer AmplifierType2", &[BUFFER_2_1]),
    ("Buffer AmplifierType3", &[BUFFER_3_1]),
    ("Buffer AmplifierType4", &[BUFFER_4_1]),
    ("LME49600", &[LME49600_1]),
    ("LMH6321MR", &[LMH6321MR_1]),
    ("LMH6321TS", &[LMH6321TS_1]),
    ("ACPL-790B", &[ACPL_790B_1]),
    ("ACPL-C87B", &[ACPL_C87B_1]),
    ("AMC1300", &[AMC1300_1]),
    ("HCPL-788J", &[HCPL_788J_1]),
    ("ISO122P", &[ISO122P_1]),
    ("ISO122U", &[ISO122U_1]),
    ("ISO124U", &[ISO124U_1]),
    ("ISO224", &[ISO224_1]),
    ("L272D", &[L272D_1, L272D_2]),
    ("L272M", &[L272M_1, L272M_2]),
    ("LM201AD", &[LM201AD_1]),
    ("LM2876", &[LM2876_1]),
    ("LM747CN", &[LM747CN_1, LM747CN_2]),
];

pub(super) fn single_layout(model: &str) -> bool {
    matches!(
        model,
        "BUF802IRGT"
            | "Buffer AmplifierType1"
            | "Buffer AmplifierType2"
            | "Buffer AmplifierType3"
            | "Buffer AmplifierType4"
            | "LME49600"
            | "LMH6321MR"
            | "LMH6321TS"
            | "HCPL-788J"
            | "ISO122P"
            | "ISO122U"
            | "ISO124U"
    )
}

pub(super) fn check(name: &str, body: &Drawing) -> Result<(), String> {
    let model = name.trim_end_matches(" [alt]");
    let mirrored = name != model;
    let (pairs, isolation): (&[(&str, &str)], bool) = match model {
        "ACPL-790B" | "AMC1300" => (&[("2", "3"), ("6", "7")], true),
        "ACPL-C87B" | "ISO224" => (&[("6", "7")], true),
        "ISO122P" | "ISO122U" | "ISO124U" => (&[], true),
        "HCPL-788J" => (&[("1", "2")], true),
        "LM201AD" => (&[("2", "3")], false),
        "LM2876" => (&[("9", "10")], false),
        "L272D" if body.terminal("3").is_some() => (&[("14", "13")], false),
        "L272D" => (&[("11", "12")], false),
        "L272M" if body.terminal("1").is_some() => (&[("8", "7")], false),
        "L272M" => (&[("5", "6")], false),
        "LM747CN" if body.terminal("12").is_some() => (&[("1", "2")], false),
        "LM747CN" => (&[("7", "6")], false),
        _ => (&[], false),
    };
    for &(upper, lower) in pairs {
        let y = |id| body.terminal(id).map(|p| p.position_nm[1]).ok_or(name);
        let (top, bottom) = if mirrored {
            (lower, upper)
        } else {
            (upper, lower)
        };
        assert!(
            y(top)? > y(bottom)?,
            "{name} polarity at {top} and {bottom}"
        );
    }
    if body.style == 2 {
        check_iec(name, body, isolation);
    }
    Ok(())
}

fn check_iec(name: &str, body: &Drawing, isolation: bool) {
    let mut frames = 0;
    let mut gains = 0;
    let mut slashes = 0;
    let mut factors = Vec::new();
    for graphic in &body.artwork.graphics {
        match &graphic.geometry {
            Geometry::Polyline { points } => match points.as_slice() {
                [a, b, c, d, end]
                    if a == end && a[1] == b[1] && b[0] == c[0] && c[1] == d[1] && d[0] == a[0] =>
                {
                    frames += 1;
                }
                [a, b, c, end]
                    if a == end
                        && a[0] == c[0]
                        && b[0] > a[0]
                        && b[1] == i32::midpoint(a[1], c[1]) =>
                {
                    gains += 1;
                }
                [a, b] if a[0] < b[0] && a[1] < b[1] => {
                    slashes += 1;
                }
                _ => panic!("{name} unexpected IEC strokes"),
            },
            Geometry::Text { label } if matches!(label.value.as_str(), "1" | "∞") => {
                factors.push(label.value.as_str());
            }
            _ => {}
        }
    }
    assert_eq!(frames, 1, "{name}");
    if isolation {
        assert_eq!((gains, slashes), (2, 2), "{name} isolation mark");
    } else {
        assert_eq!((gains, slashes), (1, 0), "{name}");
        let open_loop = name.starts_with("L272")
            || name.starts_with("LM201")
            || name.starts_with("LM2876")
            || name.starts_with("LM747");
        assert_eq!(factors, [if open_loop { "∞" } else { "1" }], "{name}");
    }
}
