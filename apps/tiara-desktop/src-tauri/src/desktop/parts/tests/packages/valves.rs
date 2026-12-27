use super::super::{
    cern::{check, find},
    wiring::verify_wired_styles,
};
use super::{
    Edit, Editor, Fixture, Point, at, files, netlist, package, placement, saved, select_package,
};
use std::path::Path;
use tiara_parts::drawing::Geometry;

const MODELS: [&str; 7] = [
    "EM84", "ECH81", "EABC80", "PABC80", "UABC80", "6AK8", "9AK8",
];

#[test]
fn valve_sections_keep_pad_numbers_and_contacts_in_both_styles() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("sections.tsm");
    let file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries/kicad/Valve.kicad_sym");
    let items = files::load(&file, None)?;
    for model in MODELS {
        let item = find(&items, model)?;
        let units: &[&[(&str, &str)]] = match model {
            "EM84" => &[
                &[("3", "K"), ("6", "L"), ("7", "D")],
                &[("1", "G"), ("3", "K"), ("9", "A")],
                &[("4", "F1"), ("5", "F2")],
            ],
            "ECH81" => &[
                &[("3", "K"), ("8", "A"), ("9", "G")],
                &[
                    ("1", "G2,4"),
                    ("2", "G1"),
                    ("3", "K"),
                    ("6", "A"),
                    ("7", "G3"),
                ],
                &[("4", "F1"), ("5", "F2")],
            ],
            _ => &[
                &[("2", "A2"), ("3", "K2")],
                &[("1", "A3"), ("6", "A1"), ("7", "K")],
                &[("7", "K"), ("8", "G"), ("9", "AT")],
                &[("4", "F1"), ("5", "F2")],
            ],
        };
        for (number, expected) in (1_u16..).zip(units) {
            let body = verify_wired_styles(item, number, &path)?;
            assert_eq!(body.pins.len(), expected.len(), "{model} unit {number}");
            for &(pad, name) in *expected {
                let role = match name {
                    "K" | "K2" | "A1" | "A2" | "A3" | "L" => "passive",
                    "F1" | "F2" => "power_in",
                    "A" | "AT" => "output",
                    _ => "input",
                };
                check(&body, pad, name, role)?;
            }
            if model == "EM84" && number == 1 {
                // The deflector must reach the inner end of pin 7 at y = 2.54 mm.
                assert!(body.artwork.graphics.iter().any(|g|matches!(&g.geometry,Geometry::Polyline{points} if points.contains(&[5_080_000,2_540_000]))));
            }
        }
    }
    Ok(())
}

#[test]
fn common_valve_cathodes_follow_the_selected_package_after_reopening() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("cathodes.tsm");
    let file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries/kicad/Valve.kicad_sym");
    let items = files::load(&file, None)?;
    for model in MODELS {
        let item = find(&items, model)?;
        let (units, cathode) = match model {
            "EM84" | "ECH81" => ([1, 2], "3"),
            _ => ([2, 3], "7"),
        };
        let mut editor = Editor::default();
        for (copy, order) in [(0, units), (1, [units[1], units[0]])] {
            let mut instance = None;
            for (index, unit) in (0..).zip(order) {
                let mut entry = placement(item, unit, if index == 0 { 1 } else { 2 })?;
                if let Some(id) = instance {
                    select_package(&mut entry, id)?;
                }
                let state =
                    editor.place_model(&entry, Point::new(40 + index * 50, 40 + copy * 50))?;
                let part = state.parts.last().ok_or("lost section")?;
                instance = Some(package(part)?);
                if index == 0 {
                    let from = at(part, cathode)?;
                    editor.edit(Edit::Wire {
                        from,
                        to: Point::new(from.x, from.y + 2),
                    })?;
                }
            }
        }
        let doc = saved(&mut editor, &path)?;
        assert_eq!(netlist::nets(&doc).len(), 2, "{model}");
        assert_eq!(doc.parts().len(), 4);
        for pair in doc.parts().as_chunks::<2>().0 {
            let net = netlist::net_at(&doc, at(&pair[0], cathode)?).ok_or("lost cathode")?;
            assert_eq!(net.pins.len(), 2, "{model}");
            for part in pair {
                assert!(net.pins.contains(&(part.id, cathode.to_owned())));
                assert!(net.holds(at(part, cathode)?));
            }
        }
    }
    Ok(())
}
