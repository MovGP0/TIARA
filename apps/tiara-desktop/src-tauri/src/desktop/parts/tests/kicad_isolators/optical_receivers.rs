//! Optical receivers, switches and line monitors.
//! Rows list the package number, terminal, ERC type (! means inverted)
//! and original wire anchor on the 100 mil grid. Rows are separate units.
use super::super::{super::reference::iec_prefix, wiring::probe_unit};
use super::{Asset, Fixture, Path, files, find, isolators};
use tiara_parts::drawing::{Drawing, Geometry};

const PACKAGES: &[(&[&str], &[&str])] = &[
    (
        &["6N135", "6N135S", "6N136", "6N136S", "6N138", "6N139"],
        &[
            "1:NC:n:-3:2 2:A:p:-3:1 3:K:p:-3:-1 4:NC:n:-3:-2 5:GND:w:3:-2 6:VO:c:3:-1 7:VB:p:3:1 8:VCC:w:3:2",
        ],
    ),
    (
        &["HCPL2730", "HCPL2731", "PS8802-2"],
        &[
            "1:A1:p:-3:3 2:K1:p:-3:1 3:K2:p:-3:-1 4:A2:p:-3:-3 5:GND:w:3:-3 6:VO2:c:3:-2 7:VO1:c:3:2 8:VCC:w:3:3",
        ],
    ),
    (
        &[
            "HCPL-0600",
            "HCPL-0601",
            "HCPL-0611",
            "HCPL-061A",
            "HCPL-061N",
            "VO0600T",
            "VO0601T",
            "VO0611T",
        ],
        &[
            "1:NC:n:-3:2 2:A:p:-3:0 3:K:p:-3:-2 4:NC:n:-3:-1 5:GND:w:3:-2 6:VO:c!:3:0 7:EN:i:3:1 8:VCC:w:3:2",
        ],
    ),
    (
        &[
            "HCPL-0630",
            "HCPL-0631",
            "HCPL-063A",
            "HCPL-063N",
            "HCPL-0661",
            "VO0630T",
            "VO0631T",
            "VO0661T",
            "CPC-5002",
            "HCPL-2630",
            "HCPL-2631",
            "HCPL-263A",
            "HCPL-263N",
            "HCPL-4661",
            "VO2630",
            "VO2631",
            "VO4661",
        ],
        &[
            "1:A1:p:-3:3 2:K1:p:-3:1 3:K2:p:-3:-1 4:A2:p:-3:-3 5:GND:w:0:-5 6:VO2:c!:3:-2 7:VO1:c!:3:2 8:VCC:w:0:5",
        ],
    ),
    (
        &[
            "6N137",
            "HCPL-2601",
            "HCPL-2611",
            "HCPL-261A",
            "HCPL-261N",
            "VO2601",
            "VO2611",
        ],
        &[
            "1:NC:n:-3:2 2:A:p:-3:1 3:K:p:-3:-1 4:NC:n:-3:-2 5:GND:w:0:-4 6:VO:c!:3:0 7:EN:i:3:1 8:VCC:w:0:4",
        ],
    ),
    (
        &[
            "HCNW2201",
            "HCNW2211",
            "HCPL-0201",
            "HCPL-0211",
            "HCPL-2201",
            "HCPL-2211",
        ],
        &[
            "1:NC:n:-3:0 2:A:p:-3:1 3:K:p:-3:-1 4:NC:n:-1:-3 5:GND:w:0:-3 6:NC:n:3:-1 7:VO:o:3:0 8:VCC:w:0:3",
        ],
    ),
    (
        &["HCPL-2202", "HCPL-2212"],
        &[
            "1:NC:n:-3:0 2:A:p:-3:1 3:K:p:-3:-1 4:NC:n:-1:-3 5:GND:w:0:-3 6:VO:o:3:0 7:NC:n:3:-1 8:VCC:w:0:3",
        ],
    ),
    (
        &["PS8802-1"],
        &[
            "1:NC:n:-3:2 2:A:p:-3:1 3:K:p:-3:-1 4:NC:n:-3:-2 5:GND:w:3:-2 6:VO:c:3:-1 7:NC:n:3:1 8:VCC:w:3:2",
        ],
    ),
    (
        &["TLP127"],
        &["1:A:p:-3:1 3:K:p:-3:-1 4:E:p:3:-1 6:C:p:3:1"],
    ),
    (
        &["TLP130"],
        &["1:AC1:p:-3:1 3:AC2:p:-3:-1 4:E:p:3:-1 5:C:p:3:0 6:B:p:3:1"],
    ),
    (
        &["TLP131", "TLP137"],
        &["1:A:p:-3:1 3:K:p:-3:-1 4:E:p:3:-1 5:C:p:3:0 6:B:p:3:1"],
    ),
    (
        &["TLP3021", "TLP3022", "TLP3023"],
        &["1:A:p:-3:1 2:K:p:-3:-1 3:NC:n:-3:0 4:T1:p:3:-1 6:T2:p:3:1"],
    ),
    (
        &["TLP627"],
        &["1:A:p:-4:1 2:K:p:-4:-1 3:E:p:4:-1 4:C:p:4:1"],
    ),
    (
        &["TLP627-2"],
        &[
            "1:A1:p:-4:1 2:K1:p:-4:-1 7:E1:p:4:-1 8:C1:p:4:1",
            "3:A2:p:-4:1 4:K2:p:-4:-1 5:E2:p:4:-1 6:C2:p:4:1",
        ],
    ),
    (
        &["TLP627-4"],
        &[
            "1:A1:p:-4:1 2:K1:p:-4:-1 15:E1:p:4:-1 16:C1:p:4:1",
            "3:A2:p:-4:1 4:K2:p:-4:-1 13:E2:p:4:-1 14:C2:p:4:1",
            "5:A3:p:-4:1 6:K3:p:-4:-1 11:E3:p:4:-1 12:C3:p:4:1",
            "7:A4:p:-4:1 8:K4:p:-4:-1 9:E4:p:4:-1 10:C4:p:4:1",
        ],
    ),
    (
        &["TLP2310"],
        &["1:A:p:-4:2 3:K:p:-4:-2 4:GND:w:0:-4 5:VO:o:4:0 6:VCC:w:0:4"],
    ),
    (
        &["TLP2361"],
        &["1:A:p:-4:2 3:K:p:-4:-2 4:GND:w:0:-4 5:VO:o!:4:0 6:VCC:w:0:4"],
    ),
    (
        &["TLP2703"],
        &["1:A:p:-4:2 2:NC:n:-4:0 3:K:p:-4:-2 4:GND:w:0:-4 5:VO:c:4:0 6:VCC:w:0:4"],
    ),
    (
        &["TLP2745", "TLP2770"],
        &["1:A:p:-4:2 2:NC:n:-4:0 3:K:p:-4:-2 4:GND:w:0:-4 5:VO:o:4:0 6:VCC:w:0:4"],
    ),
    (
        &["TLP2748", "TLP2761", "TLP2767"],
        &["1:A:p:-4:2 2:NC:n:-4:0 3:K:p:-4:-2 4:GND:w:0:-4 5:VO:o!:4:0 6:VCC:w:0:4"],
    ),
    (
        &["TLP2768A"],
        &["1:A:p:-4:2 2:NC:n:-4:0 3:K:p:-4:-2 4:GND:w:0:-4 5:VO:c!:4:2 6:VCC:w:0:4"],
    ),
    (
        &["H11L1", "H11L2", "H11L3"],
        &["1:A:p:-3:1 2:K:p:-3:-1 3:NC:n:-3:0 4:VO:c!:3:0 5:GND:w:0:-3 6:VCC:w:0:3"],
    ),
    (
        &["MID400"],
        &[
            "1:VIN1:p:-4:1 2:NC:n:-4:0 3:VIN2:p:-4:-1 4:NC:n:4:0 5:GND:w:0:-3 6:VO:c!:4:-1 7:AUX:p:4:1 8:VCC:w:0:3",
        ],
    ),
    (
        &["NSL-32"],
        &["1:A:p:-3:1 2:K:p:-3:-1 3:R1:p:3:-1 4:R2:p:3:1"],
    ),
    (
        &["VOA300"],
        &[
            "1:K:p:-3:3 2:A:p:-3:1 3:K1:p:-3:-1 4:A1:p:-3:-3 5:A2:p:3:-3 6:K2:p:3:-1 7:NC:n:3:1 8:NC:n:3:3",
        ],
    ),
    (
        &["VTL5C"],
        &["1:K:p:-3:1 2:A:p:-3:-1 3:R1:p:3:1 4:R2:p:3:-1"],
    ),
    (
        &["VTL5Cx2"],
        &["1:K:p:-3:1 2:A:p:-3:-1 3:R1:p:3:1 4:COM:p:3:0 5:R2:p:3:-1"],
    ),
];

fn check_channel(body: &Drawing, table: &str, model: &str) -> Result<(), String> {
    assert_eq!(body.pins.len(), table.split_whitespace().count(), "{model}");
    for entry in table.split_whitespace() {
        let fields = entry.split(':').collect::<Vec<_>>();
        let &[number, label, role, x, y] = fields.as_slice() else {
            return Err(entry.into());
        };
        let pin = body.terminal(number).ok_or(model)?;
        assert_eq!(pin.name, label, "{model} {number}");
        assert!(!pin.hidden);
        assert_eq!(
            pin.shape,
            if role.ends_with('!') {
                "inverted"
            } else {
                "line"
            },
            "{model} {number}"
        );
        let kind = match role.trim_end_matches('!') {
            "c" => "open_collector",
            "n" => "no_connect",
            "w" => "power_in",
            "o" => "output",
            "i" => "input",
            "p" => "passive",
            _ => return Err(entry.into()),
        };
        assert_eq!(pin.electrical, kind, "{model} {number}");
        let grid = |s: &str| {
            s.parse::<i32>()
                .map(|v| v * 2_540_000)
                .map_err(|e| e.to_string())
        };
        assert_eq!(pin.position_nm, [grid(x)?, grid(y)?], "{model} {number}");
    }
    Ok(())
}

#[test]
fn receivers_keep_contacts_and_pin_styles_on_both_views() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("receiver.tsm");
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
            assert_eq!(
                iec_prefix(symbol),
                Some(match model {
                    "MID400" => "BAB",
                    "TLP3021" | "TLP3022" | "TLP3023" => "QAC",
                    _ => "TFC",
                }),
                "{model}"
            );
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
    assert_eq!((models.len(), channels, contacts), (77, 81, 561));
    Ok(())
}

#[test]
fn split_darlington_shunts_belong_only_to_the_dual_output_stages() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("shunts.tsm");
    let items = isolators()?;
    for (name, expected) in [
        ("6N138", 0),
        ("6N139", 0),
        ("HCPL2730", 2),
        ("HCPL2731", 2),
        ("PS8802-2", 0),
    ] {
        for style in [1, 2] {
            let (_, body) = probe_unit(find(&items, name)?, 1, style, &[], &path)?;
            let shunts=body.artwork.graphics.iter().filter(|g|matches!(&g.geometry,
            Geometry::Polyline{points}if matches!(points.as_slice(),
                [[left,top],[right,y],[x,bottom],[a,b],end] if *end==[*left,*top] &&
                left==a && right==x && top==y && bottom==b && top>bottom && right-left==440_000)
        )).count();
            assert_eq!(shunts, expected, "{name} style {style}");
        }
    }
    Ok(())
}

#[test]
fn receivers_follow_order_specific_packages_and_retirements() -> Result<(), String> {
    let items = isolators()?;
    for (name, field, notice, expected) in [
        ("VOA300", "Footprint", "SMDIP-8_W9.53mm_Clearance8mm", true),
        ("VOA300", "Description", "1.4 MHz", true),
        ("HCPL-061A", "Description", "50 V", true),
        ("HCPL-061N", "Description", "1 kV", true),
        ("CPC-5002", "ki_keywords", "EOL", true),
        ("HCPL-263A", "ki_keywords", "EOL", false),
        ("TLP127", "ki_keywords", "NRND", true),
        ("TLP131", "ki_keywords", "EOL", true),
        ("TLP3023", "ki_keywords", "EOL", true),
        ("MID400", "ki_keywords", "EOL", true),
        ("H11L1", "ki_keywords", "EOL", false),
    ] {
        let Asset::Symbol(sym) = &find(&items, name)?.asset else {
            return Err(name.into());
        };
        assert_eq!(
            sym.field(field).contains(notice),
            expected,
            "{name} {field}"
        );
    }
    Ok(())
}

#[test]
fn receiver_packages_follow_manufacturer_row_spacing() -> Result<(), String> {
    let items = isolators()?;
    for (models, name, count, pitch, spacing, length, height) in [
        (
            &[
                "HCPL-0600",
                "HCPL-0601",
                "HCPL-0611",
                "HCPL-061A",
                "HCPL-061N",
                "HCPL-0630",
                "HCPL-0631",
                "HCPL-063A",
                "HCPL-063N",
                "HCPL-0661",
                "HCPL-0201",
                "HCPL-0211",
            ][..],
            "Broadcom_SO-8_3.937x5.08mm_P1.27mm",
            8_u8,
            1.27,
            5.59,
            1.9,
            0.64,
        ),
        (
            &[
                "VO0600T", "VO0601T", "VO0611T", "VO0630T", "VO0631T", "VO0661T",
            ][..],
            "Vishay_SO-8_3.91x5mm_P1.27mm",
            8_u8,
            1.27,
            5.45,
            1.15,
            0.8,
        ),
        (
            &["6N135S", "6N136S"][..],
            "LiteOn_SMDIP-8_W9mm",
            8_u8,
            2.54,
            9.0,
            1.3,
            1.5,
        ),
        (
            &["HCNW2201", "HCNW2211"][..],
            "Broadcom_HCNW_DIP-8_W10.16mm",
            8_u8,
            2.54,
            10.16,
            1.8,
            1.8,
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
            assert!(pad.angle.abs() < 1e-6);
            let layers = if name.starts_with("Broadcom_HCNW") {
                assert_eq!(pad.kind, "thru_hole");
                assert_eq!(pad.shape, if number == 1 { "rect" } else { "circle" });
                &["*.Cu", "*.Mask"][..]
            } else {
                assert!(pad.shape == "rect" && pad.kind == "smd");
                &["F.Cu", "F.Paste", "F.Mask"][..]
            };
            for &layer in layers {
                assert!(pad.layers.iter().any(|name| name == layer));
            }
        }
    }
    Ok(())
}
