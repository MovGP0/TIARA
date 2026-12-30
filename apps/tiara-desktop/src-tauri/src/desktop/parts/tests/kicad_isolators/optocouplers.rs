//! Independent package tables. Each row describes a separate optical path.
//! ILD74 and ILQ74 alternate polarity between adjacent channels.
use super::super::{super::reference::iec_prefix, wiring::probe_unit};
use super::{Asset, Fixture, Path, files, find, isolators};
use tiara_parts::drawing::{Drawing, Geometry};

const PACKAGES: &[(&[&str], &[&str])] = &[
    (
        &[
            "4N25",
            "4N26",
            "4N27",
            "4N28",
            "4N35",
            "4N36",
            "4N37",
            "CNY17-1",
            "CNY17-2",
            "CNY17-3",
            "CNY17-4",
            "SFH601-1",
            "SFH601-2",
            "SFH601-2X007",
            "SFH601-3X017",
            "TIL111",
        ],
        &["1:A 2:K 3:NC 4:E 5:C 6:B"],
    ),
    (&["H11AA1"], &["1:AC1 2:AC2 3:NC 4:E 5:C 6:B"]),
    (
        &[
            "Optocoupler_DC_PhotoNPN_AKEC",
            "SFH617A-1",
            "SFH617A-1X001",
            "SFH617A-1X006",
            "SFH617A-1X007T",
            "SFH617A-1X016",
            "SFH617A-2",
            "SFH617A-2X001",
            "SFH617A-2X006",
            "SFH617A-2X009T",
            "SFH617A-2X016",
            "SFH617A-2X017T",
            "SFH617A-2X019T",
            "SFH617A-3",
            "SFH617A-3X001",
            "SFH617A-3X006",
            "SFH617A-3X007T",
            "SFH617A-3X016",
            "SFH617A-3X017T",
            "SFH617A-4",
            "SFH617A-4X001",
            "SFH617A-4X006",
            "SFH617A-4X016",
            "TCMT1100",
            "TCMT1101",
            "TCMT1102",
            "TCMT1103",
            "TCMT1104",
            "TCMT1105",
            "TCMT1106",
            "TCMT1107",
            "TCMT1108",
            "TCMT1109",
            "VO615A",
            "VO615A-1",
            "VO615A-2",
            "VO615A-3",
            "VO615A-4",
            "VO615A-5",
            "VO615A-6",
            "VO615A-7",
            "VO615A-8",
            "VO615A-9",
            "LTV-352T",
            "LTV-355T",
            "LTV-356T",
            "LTV-357T",
            "LTV-358T",
            "LTV-817",
            "LTV-817M",
            "LTV-817S",
            "EL817",
            "PC817",
            "FODM217A",
            "FODM217B",
            "FODM217C",
            "FODM217D",
            "TLP291",
            "TLP293",
            "TLP785",
            "TLP785F",
            "VOS618A",
        ],
        &["1:A 2:K 3:E 4:C"],
    ),
    (
        &[
            "SFH6206-1T",
            "SFH6206-2T",
            "SFH6206-2X001T",
            "SFH6206-3T",
            "SFH6206-3X001T",
            "SFH620A-1",
            "SFH620A-1X001",
            "SFH620A-1X006",
            "SFH620A-2",
            "SFH620A-2X001",
            "SFH620A-2X006",
            "SFH620A-2X007T",
            "SFH620A-2X016",
            "SFH620A-2X017T",
            "SFH620A-3",
            "SFH620A-3X001",
            "SFH620A-3X006",
            "SFH620A-3X016",
            "LTV-354T",
            "LTV-814",
            "EL814",
            "PC3H4",
            "PC3H4A",
            "FODM214",
            "FODM214A",
            "ACPL-214-500E",
            "TCMT1600",
            "TLP290",
            "TLP292",
        ],
        &["1:AC1 2:AC2 3:E 4:C"],
    ),
    (&["ILD74"], &["1:A 2:K 7:C 8:E", "3:K 4:A 5:E 6:C"]),
    (
        &["ILQ74"],
        &[
            "1:A 2:K 15:C 16:E",
            "3:K 4:A 13:E 14:C",
            "5:A 6:K 11:C 12:E",
            "7:K 8:A 9:E 10:C",
        ],
    ),
    (
        &[
            "TCMT4100", "TCMT4106", "LTV-247", "LTV-847M", "LTV-847S", "LTV-847", "PC847",
            "TLP291-4", "TLP293-4",
        ],
        &[
            "1:A 2:K 15:E 16:C",
            "3:A 4:K 13:E 14:C",
            "5:A 6:K 11:E 12:C",
            "7:A 8:K 9:E 10:C",
        ],
    ),
    (
        &["LTV-824"],
        &["1:AC1 2:AC2 7:E 8:C", "3:AC1 4:AC2 5:E 6:C"],
    ),
    (
        &[
            "LTV-827M", "LTV-827S", "LTV-827", "PC827", "MOCD207M", "MOCD208M", "MOCD211M",
            "MOCD213M", "MOCD217M",
        ],
        &["1:A 2:K 7:E 8:C", "3:A 4:K 5:E 6:C"],
    ),
    (
        &["LTV-844", "TCMT4600", "TCMT4606", "TLP290-4", "TLP292-4"],
        &[
            "1:AC1 2:AC2 15:E 16:C",
            "3:AC1 4:AC2 13:E 14:C",
            "5:AC1 6:AC2 11:E 12:C",
            "7:AC1 8:AC2 9:E 10:C",
        ],
    ),
    (
        &["PC837"],
        &["1:A 2:K 11:E 12:C", "3:A 4:K 9:E 10:C", "5:A 6:K 7:E 8:C"],
    ),
    (&["TLP184", "TLP184xSE"], &["1:AC1 3:AC2 4:E 6:C"]),
    (&["TLP185", "TLP185xSE"], &["1:A 3:K 4:E 6:C"]),
];

fn check_channel(body: &Drawing, table: &str, model: &str) -> Result<(), String> {
    let count = table.split_whitespace().count();
    assert_eq!(body.pins.len(), count, "{model}");
    for entry in table.split_whitespace() {
        let (number, label) = entry.split_once(':').ok_or(model)?;
        let pin = body.terminal(number).ok_or(model)?;
        assert_eq!(pin.name, label, "{model} {number}");
        assert!(!pin.hidden);
        assert_eq!(pin.shape, "line");
        assert_eq!(
            pin.electrical,
            if label == "NC" {
                "no_connect"
            } else {
                "passive"
            }
        );
        let sign = if matches!(label, "A" | "K" | "AC1" | "AC2" | "NC") {
            -1
        } else {
            1
        };
        let row = match label {
            "NC" => 0,
            "C" if count == 6 => 0,
            "E" | "K" | "AC2" => -1,
            _ => 1,
        };
        let width = if model == "LTV-352T" { 4 } else { 3 };
        assert_eq!(
            pin.position_nm,
            [width * sign * 2_540_000, row * 2_540_000],
            "{model} {number}"
        );
    }
    Ok(())
}

#[test]
fn phototransistors_keep_every_isolated_path_on_both_styles() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("optocoupler.tsm");
    let items = isolators()?;
    let mut models = std::collections::BTreeSet::new();
    let mut channels = 0;
    let mut contacts = 0;
    for &(names, tables) in PACKAGES {
        for &model in names {
            assert!(models.insert(model));
            let item = find(&items, model)?;
            let Asset::Symbol(symbol) = &item.asset else {
                return Err(model.into());
            };
            assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"]);
            assert_eq!(symbol.field("Reference"), "U");
            assert_eq!(iec_prefix(symbol), Some("TFC"), "{model}");
            let mut used = std::collections::BTreeSet::new();
            for (i, &table) in tables.iter().enumerate() {
                let unit = u16::try_from(i + 1).map_err(|e| e.to_string())?;
                let (normal, first) = probe_unit(item, unit, 1, &[], &path)?;
                let (iec, second) = probe_unit(item, unit, 2, &[], &path)?;
                assert_eq!(normal, iec, "{model} unit {unit}");
                check_channel(&first, table, model)?;
                check_channel(&second, table, model)?;
                for (number, _) in normal {
                    assert!(used.insert(number), "{model}");
                }
                channels += 1;
            }
            contacts += used.len();
        }
    }
    assert_eq!((models.len(), channels, contacts), (139, 197, 822));
    Ok(())
}

#[test]
fn optical_paths_show_emission_and_the_correct_input_diodes() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("optical-path.tsm");
    let items = isolators()?;
    for (model, bars, rays) in [
        ("SFH617A-3X007T", &[(-3_180_000, -1_270_000)][..], 0),
        (
            "SFH620A-1",
            &[(-3_620_000, 720_000), (-1_700_000, -720_000)][..],
            0,
        ),
        ("4N25", &[(-3_180_000, -1_270_000)][..], -1_270_000),
        (
            "LTV-352T",
            &[(-5_760_000, -1_270_000), (5_940_000, 830_000)][..],
            1_120_000,
        ),
        ("LTV-355T", &[(-3_220_000, -1_270_000)][..], 1_120_000),
    ] {
        let (_, body) = probe_unit(find(&items, model)?, 1, 2, &[], &path)?;
        let lines: Vec<_> = body
            .artwork
            .graphics
            .iter()
            .filter_map(|g| match &g.geometry {
                Geometry::Polyline { points } => Some(points.as_slice()),
                _ => None,
            })
            .collect();
        if model == "LTV-352T" {
            // The first emitter ends at the second base. It must not reach
            // the reverse protection diode on the collector-emitter path.
            for style in [1, 2] {
                let (_, stage) = probe_unit(find(&items, model)?, 1, style, &[], &path)?;
                let ends = stage
                    .artwork
                    .graphics
                    .iter()
                    .filter_map(|g| match &g.geometry {
                        Geometry::Polyline { points } => match points.as_slice() {
                            [[_, 0], [x, 0]] => Some(*x),
                            _ => None,
                        },
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                assert_eq!(ends, [2_620_000]);
            }
        }
        for &(x, y) in bars {
            assert!(lines.iter().any(|line|matches!(line,[[left,top],[right,bottom]] if *left<x && *right>x && *top==y && *bottom==y)),"{model}");
        }
        for y in [rays - 510_000, rays + 510_000] {
            assert!(
                lines
                    .iter()
                    .any(|line| matches!(line,[[x,_],[tip,h],[z,_],_] if x==z && x<tip && *h==y)),
                "{model}"
            );
        }
        let arrows=lines.iter().filter(|line|matches!(line,[[left,top],[tip,row],[right,bottom]] if tip>left && tip>right && row<top && row<bottom)).count();
        assert_eq!(
            arrows,
            if model.starts_with("LTV-35") { 2 } else { 1 },
            "{model}"
        );
    }
    Ok(())
}

#[test]
fn ranking_and_retirement_apply_only_to_the_documented_order() -> Result<(), String> {
    let items = isolators()?;
    for (name, notice, expected) in [
        ("SFH617A-3X007T", "CTR 100-200%", true),
        ("SFH617A-3X007T", "40-80%", false),
        ("SFH601-2", "EOL", false),
        ("SFH601-2X007", "EOL", true),
        ("SFH601-3X017", "EOL", true),
        ("TLP184", "NRND", true),
        ("TLP184xSE", "NRND", false),
        ("TLP290", "NRND", true),
        ("TLP290-4", "NRND", false),
        ("TLP292", "NRND", false),
    ] {
        let Asset::Symbol(sym) = &find(&items, name)?.asset else {
            return Err(name.into());
        };
        for key in ["Description", "ki_keywords"] {
            assert_eq!(sym.field(key).contains(notice), expected, "{name} {key}");
        }
    }
    Ok(())
}

#[test]
fn optocoupler_lands_follow_manufacturer_row_spacing() -> Result<(), String> {
    let items = isolators()?;
    for (models, name, count, pitch, spacing, length, height) in [
        (
            &["PC3H4", "PC3H4A"][..],
            "Sharp_SOP-4_4.4x2.6mm_P1.27mm",
            4_u8,
            1.27,
            6.3,
            1.5,
            0.8,
        ),
        (
            &[
                "LTV-352T", "LTV-354T", "LTV-355T", "LTV-356T", "LTV-357T", "LTV-358T",
            ][..],
            "LiteOn_SO-4_4.4x3.85mm_P2.54mm",
            4_u8,
            2.54,
            6.5,
            1.0,
            0.8,
        ),
        (
            &[
                "TCMT1100", "TCMT1101", "TCMT1102", "TCMT1103", "TCMT1104", "TCMT1105", "TCMT1106",
                "TCMT1107", "TCMT1108", "TCMT1109", "TCMT1600",
            ][..],
            "Vishay_SSOP-4_4.4x2.6mm_P1.27mm",
            4_u8,
            1.27,
            6.3,
            1.3,
            0.9,
        ),
        (
            &["TCMT4100", "TCMT4106", "TCMT4600", "TCMT4606"][..],
            "Vishay_SSOP-16_4.4x10.3mm_P1.27mm",
            16_u8,
            1.27,
            6.3,
            1.3,
            0.9,
        ),
    ] {
        for &model in models {
            let Asset::Symbol(sym) = &find(&items, model)?.asset else {
                return Err(model.into());
            };
            assert_eq!(sym.field("Footprint"), format!("TIARA:{name}"));
        }
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../libraries/kicad/TIARA.pretty")
            .join(format!("{name}.kicad_mod"));
        let parts = files::load(&path, None)?;
        let Asset::Footprint(footprint) = &parts.first().ok_or(name)?.asset else {
            return Err(name.into());
        };
        assert_eq!(footprint.pads.len(), usize::from(count));
        for number in 1..=count {
            let pad = footprint
                .pads
                .iter()
                .find(|p| p.number == number.to_string())
                .ok_or(name)?;
            let (sign, row) = if number <= count / 2 {
                (-1., number - 1)
            } else {
                (1., count - number)
            };
            let x = sign * spacing / 2.;
            let y = (f64::from(row) - f64::from(count / 2 - 1) / 2.) * pitch;
            assert!((pad.position_mm[0] - x).abs() < 1e-6 && (pad.position_mm[1] - y).abs() < 1e-6);
            assert!(
                (pad.size_mm[0] - length).abs() < 1e-6 && (pad.size_mm[1] - height).abs() < 1e-6
            );
            assert!(pad.angle.abs() < 1e-6 && pad.shape == "rect" && pad.kind == "smd");
            for layer in ["F.Cu", "F.Paste", "F.Mask"] {
                assert!(pad.layers.iter().any(|name| name == layer));
            }
        }
    }
    Ok(())
}
