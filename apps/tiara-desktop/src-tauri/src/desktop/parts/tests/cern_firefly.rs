use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_unit;
use super::{Asset, Fixture, placement};
use tiara_circuit::schematic_document::Point;
use tiara_parts::drawing::Geometry;

#[test]
fn firefly_ecuo_tables_reverse_lane_parity_but_keep_the_control_header() -> Result<(), String> {
    let items = library("PCB Modules")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("ecuo.tsm");
    let controls = [
        "VCC", "GND", "PRESENTL", "SELECTL", "INTL", "RESETL", "SDA", "SCL", "Reserved", "VCC",
    ];
    for (name, kind, top, bottom) in [
        ("PCBM_SAMTEC_ECUO-R12-14", "RX", 10, 11),
        ("PCBM_SAMTEC_ECUO-T12-14", "TX", 11, 10),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.to_owned());
        };
        assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"]);
        assert!(symbol.exclude_from_sim && symbol.on_board && symbol.include_in_bom);
        for style in 1..=2 {
            let (_, body) = probe_unit(item, 1, style, &[], &saved)?;
            assert!(body.pins.is_empty());
            let points: Vec<_> = body
                .artwork
                .graphics
                .iter()
                .filter_map(|g| match &g.geometry {
                    Geometry::Text { label } => Some(label),
                    _ => None,
                })
                .skip_while(|label| label.value != "1")
                .collect();
            assert_eq!(points.len(), 96);
            for pair in points.as_chunks::<2>().0 {
                let [x, y] = pair[0].at;
                let [u, v] = pair[1].at;
                assert_eq!(y, v);
                assert!((4_000_000..4_500_000).contains(&(u - x)));
            }
            let text = labels(&body);
            let mut cells = text.iter().skip_while(|v| **v != "1");
            for (i, sig) in controls.iter().enumerate() {
                assert_eq!(cells.next().copied(), Some((i + 1).to_string().as_str()));
                assert_eq!(cells.next(), Some(sig));
            }
            // Each edge starts and ends with a return. Pairs run N then P,
            // counting down by two lanes per group on each side.
            for (row, start) in [("A", top), ("B", bottom)] {
                for i in 0..19 {
                    assert_eq!(
                        cells.next().copied(),
                        Some(format!("{row}{}", i + 1).as_str())
                    );
                    let role = match i % 3 {
                        0 => "GND".to_owned(),
                        1 => format!("{kind}_{}N", start - 2 * (i / 3)),
                        _ => format!("{kind}_{}P", start - 2 * (i / 3)),
                    };
                    assert_eq!(cells.next().copied(), Some(role.as_str()));
                }
            }
            assert!(cells.next().is_none());
        }
    }
    Ok(())
}

#[test]
fn firefly_uec5_rows_have_independent_passive_contacts_and_anchors() -> Result<(), String> {
    let items = library("Connectors")?;
    let item = find(&items, "Connector 38ab Female (2x19) + 2x1")?;
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(item.name.clone());
    };
    assert_eq!(symbol.field("Reference"), "J");
    assert_eq!(iec_prefix(symbol), Some("XGA"));
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("uec5.tsm");
    for (unit, row) in [(1, "A"), (2, "B")] {
        let (first, a) = probe_unit(item, unit, 1, &[], &saved)?;
        let (other, b) = probe_unit(item, unit, 2, &[], &saved)?;
        assert_eq!(first, other);
        assert_eq!(a.pins, b.pins);
        assert_eq!(a.pins.len(), 20);
        assert_eq!(labels(&a), labels(&b));
        // Both insets use 1.87 times the footprint dimensions. Use drill
        // diameters for bores and the circular land size for the outer ring.
        for drawing in [&a, &b] {
            let mut circles = Vec::new();
            for g in &drawing.artwork.graphics {
                if let Geometry::Circle { center, radius_nm } = &g.geometry {
                    circles.push((*center, *radius_nm));
                }
            }
            assert_eq!(circles.len(), 12);
            for diameter in [750_000, 900_000, 1_000_000] {
                let radius = diameter * 187 / 200;
                let matching: Vec<_> = circles.iter().filter(|(_, r)| *r == radius).collect();
                assert_eq!(matching.len(), 4);
                if diameter == 750_000 {
                    for (center, _) in matching {
                        assert!(circles.contains(&(*center, 935_000)));
                    }
                }
            }
        }
        for layout in ["UEC5-019-1", "UEC5-019-2"] {
            assert!(labels(&b).contains(&layout));
        }
        for i in (1..=19).chain([21]) {
            let id = if i == 21 {
                format!("G{unit}")
            } else {
                format!("{row}{i}")
            };
            check(&b, &id, &id, "passive")?;
            let p = b.terminal(&id).ok_or("lost UEC5 contact")?;
            assert_eq!(p.position_nm, [-5_080_000, -2_540_000 * i]);
            assert_eq!((p.angle, p.length_nm), (0, 5_080_000));
            assert_eq!(p.shape, "line");
        }
        for (style, expected) in [(1, "J1"), (2, "XGA1")] {
            let mut editor = crate::Editor::default();
            let placed = editor.place_model(&placement(item, unit, style)?, Point::new(0, 0))?;
            assert_eq!(placed.parts[0].label, expected);
        }
    }
    Ok(())
}
