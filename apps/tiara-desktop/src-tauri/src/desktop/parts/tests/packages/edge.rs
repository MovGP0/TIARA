use super::super::cern::find;
use super::{Editor, Fixture, Point, files, library_symbol, placement, saved};
use std::path::Path;
use tiara_parts::drawing::{Drawing, Geometry};

fn check_pin_numbers(body: &Drawing, name: &str) {
    if name.starts_with("Bus_ISA") {
        for index in 1..=body.pins.len() {
            assert!(body.terminal(&index.to_string()).is_some());
        }
        return;
    }
    let pci = name.starts_with("Bus_PCI_32bit");
    let last = if pci { 62 } else { body.pins.len() / 2 };
    for row in ['A', 'B'] {
        for index in 1..=last {
            let key = pci
                && (matches!(index, 50 | 51)
                    || (name.ends_with("Universal") && matches!(index, 12 | 13)));
            assert_eq!(
                body.terminal(&format!("{row}{index}")).is_none(),
                key,
                "{name} {row}{index}"
            );
        }
    }
}

fn verify_banks(body: &Drawing, banks: &[i32]) -> Result<(), String> {
    let count = usize::try_from(banks.iter().sum::<i32>() * 2).map_err(|why| why.to_string())?;
    assert_eq!(body.pins.len(), count);
    let graphics = &body.artwork.graphics;
    let mut frames = Vec::new();
    let mut body_center = None;
    let mut marks = Vec::new();
    for g in graphics {
        match &g.geometry {
            Geometry::Rectangle { start, end } if start[0] == -1_600_000 && end[0] == 1_600_000 => {
                frames.push((start[1], end[1]));
            }
            Geometry::Rectangle { start, end } => {
                assert_eq!(start[0], -end[0]);
                assert!(body_center.is_none());
                body_center = Some(i32::midpoint(start[1], end[1]));
            }
            Geometry::Polyline { points } => marks.push(points.as_slice()),
            _ => {}
        }
    }
    assert_eq!(marks.len(), count);
    assert_eq!(frames.len(), banks.len());
    frames.sort_unstable_by_key(|frame| std::cmp::Reverse(frame.0));
    let first = frames.first().ok_or("missing first bank")?;
    let last = frames.last().ok_or("missing last bank")?;
    assert_eq!(Some(i32::midpoint(first.0, last.1)), body_center);
    for gap in frames.windows(2) {
        assert_eq!(gap[0].1 - gap[1].0, 1_400_000);
    }
    for ((top, bottom), &positions) in frames.into_iter().zip(banks) {
        assert_eq!(top - bottom, (positions + 1) * 700_000);
        for slot in 1..=positions {
            let y = top - slot * 700_000;
            for side in [-1, 1] {
                let contact = [[side * 1_600_000, y], [side * 550_000, y]];
                assert!(marks.contains(&contact.as_slice()));
            }
        }
    }
    Ok(())
}

#[test]
fn card_edges_show_both_contact_rows_and_the_key_gaps() -> Result<(), String> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries/kicad/Connector.kicad_sym");
    let items = files::load(&path, None)?;
    let f = Fixture::new()?;
    let file = f.0.join("edge.tsm");
    for (name, banks) in [
        ("Bus_ISA_8bit", &[31][..]),
        ("Bus_ISA_16bit", &[31, 18][..]),
        ("Bus_PCI_32bit_5V", &[49, 11][..]),
        ("Bus_PCI_32bit_Universal", &[11, 36, 11][..]),
        ("Bus_PCI_Express_x1", &[11, 7][..]),
        ("Bus_PCI_Express_x4", &[11, 21][..]),
        ("Bus_PCI_Express_x8", &[11, 38][..]),
        ("Bus_PCI_Express_x16", &[11, 71][..]),
    ] {
        let entry = placement(find(&items, name)?, 1, 1)?;
        let mut editor = Editor::default();
        editor.place_model(&entry, Point::new(100, 120))?;
        let doc = saved(&mut editor, &file)?;
        let body = library_symbol::embedded(&doc.parts()[0]).ok_or("lost card drawing")?;
        check_pin_numbers(body, name);
        verify_banks(body, banks)?;
    }
    Ok(())
}
