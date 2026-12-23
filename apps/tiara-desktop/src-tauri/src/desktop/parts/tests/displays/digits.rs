use super::{Drawing, Geometry, check_pad};
use tiara_parts::drawing::Fill;

// Package drawings linked from libraries/README.md. Each row gives the pads
// for a through g and the decimal point, followed by the common leads.
type Row = ([u8; 8], &'static [u8]);
const DUAL: &[Row] = &[
    ([17, 16, 4, 2, 1, 19, 20, 5], &[3, 18]),
    ([12, 11, 9, 7, 6, 14, 15, 10], &[8, 13]),
];
const TRIPLE: &[Row] = &[
    ([27, 24, 3, 2, 1, 28, 25, 4], &[26]),
    ([22, 19, 7, 6, 5, 23, 20, 9], &[8, 21]),
    ([16, 14, 12, 11, 10, 17, 18, 13], &[15]),
];
const QUAD: &[Row] = &[
    ([34, 33, 3, 2, 1, 36, 35, 4], &[32]),
    ([29, 28, 8, 6, 5, 30, 7, 9], &[31]),
    ([25, 24, 12, 11, 10, 27, 26, 13], &[23]),
    ([20, 19, 17, 15, 14, 21, 16, 18], &[22]),
];
const SEGMENTS: [&str; 7] = ["a", "b", "c", "d", "e", "f", "g"];

fn check_segments(body: &Drawing, pads: [u8; 8], point: &str) {
    for (pad, label) in pads.into_iter().zip(SEGMENTS.into_iter().chain([point])) {
        check_pad(body, &pad.to_string(), label, "passive");
    }
}

// The shared DP pin drives a colon between D2 and D3 on the HDSP-B04E.
fn check_colon(body: &Drawing) {
    let graphics = &body.artwork.graphics;
    let digit_x = |digit: &str| {
        graphics.iter().find_map(|g| match &g.geometry {
            Geometry::Text { label } if label.value == digit => Some(label.at[0]),
            _ => None,
        })
    };
    let dots: Vec<_> = graphics
        .iter()
        .filter(|g| g.fill == Fill::Outline)
        .map(|g| {
            let Geometry::Circle { center, .. } = &g.geometry else {
                panic!("expected a round colon dot");
            };
            *center
        })
        .collect();
    assert_eq!(dots.len(), 2);
    assert_eq!(dots[0][0], dots[1][0]);
    assert_ne!(dots[0][1], dots[1][1]);
    assert!(digit_x("D2").is_some_and(|x| x < dots[0][0]));
    assert!(digit_x("D3").is_some_and(|x| x > dots[0][0]));
}

pub(super) fn check(name: &str, unit: u16, body: &Drawing, labels: &[&str]) -> bool {
    let index = usize::from(unit - 1);
    let rows: &[Row] = match name {
        "DS_KINGBRIGHT_ACDC04-41" | "DS_KINGBRIGHT_KCDC03-105" => DUAL,
        "DS_KINGBRIGHT_KCDC03-105_a" => &DUAL[index..=index],
        "DS_KINGBRIGHT_BC56-13CGKWA" => &TRIPLE[index..=index],
        "DS_KINGBRIGHT_CC56-11CGKWA" => &QUAD[index..=index],
        "DS_LUMEX_LDD-C812RI" => &[
            ([16, 15, 3, 2, 1, 18, 17, 4], &[14]),
            ([11, 10, 8, 6, 5, 12, 7, 9], &[13]),
        ],
        "DS_AVAGO_HDSP-B04E" => {
            check_colon(body);
            &[([11, 7, 4, 2, 1, 10, 5, 3], &[12, 9, 8, 6])]
        }
        "DS_SIEMENS_DL-330M" => &[([10, 8, 5, 3, 2, 11, 9, 6], &[1, 4, 7])],
        _ => return false,
    };
    let mut expected = vec!["DPY".to_owned()];
    let mut count = 0;
    for (i, &(pads, commons)) in rows.iter().enumerate() {
        count += pads.len() + commons.len();
        let point = if rows.len() == 1 {
            "DP"
        } else {
            ["DP1", "DP2"][i]
        };
        check_segments(body, pads, point);
        // Multiplexed parts share the segment bus across all digits.
        let bus = match name {
            "DS_AVAGO_HDSP-B04E" => Some(("AN", "U+")),
            "DS_SIEMENS_DL-330M" => Some(("C-D", "U−")),
            _ => None,
        };
        if bus.is_none() {
            expected.push(format!("D{}", index + i + 1));
            expected.extend(SEGMENTS.map(str::to_owned));
        }
        for (j, pad) in commons.iter().enumerate() {
            let common = if let Some((prefix, sign)) = bus {
                expected.push(format!("D{}", j + 1));
                expected.push(sign.to_owned());
                format!("{prefix}{}", j + 1)
            } else {
                expected.push("U−".to_owned());
                "C".to_owned()
            };
            check_pad(body, &pad.to_string(), &common, "passive");
        }
    }
    assert_eq!(body.pins.len(), count, "{name} unit {unit}");
    let mut actual = labels.to_vec();
    actual.sort_unstable();
    expected.sort_unstable();
    assert_eq!(actual, expected, "{name} unit {unit}");
    true
}
