use super::*;
use crate::schematic_document::{Arrange, Pin, Point, Sheet, WireKind};
use crate::spice_netlist::{independent_sources, of, resistive_sweep_targets};

fn branch(sheet: &mut Sheet, x: i32, kind: &str, label: &str, value: &str) -> Id {
    let at = Point::new(x, 0);
    let id = sheet.place_pinned_with_value(
        kind,
        at,
        vec![
            Pin::new("1", Point::default()),
            Pin::new("2", Point::new(0, 5)),
        ],
        value,
    );
    sheet.rename(id, label);
    id
}

fn rails() -> Sheet {
    let mut sheet = Sheet::default();
    for y in [0, 5] {
        for x in 0..13 {
            sheet.draw_wire(Point::new(x, y), Point::new(x + 1, y), WireKind::Wire);
        }
    }
    sheet.place_pinned(
        "GND",
        Point::new(0, 5),
        vec![Pin::new("1", Point::default())],
    );
    sheet
}

#[test]
fn repeated_draft_captions_keep_identity_across_order_edits_and_reopen()
-> Result<(), Box<dyn std::error::Error>> {
    let mut sheet = rails();
    let first = branch(&mut sheet, 2, "R", "R1", "1k");
    let second = branch(&mut sheet, 4, "R", "r1", "2k");
    let third = branch(&mut sheet, 6, "R", "R1", "3k");
    let explicit = branch(&mut sheet, 8, "R", "R1_2", "4k");
    let positive = branch(&mut sheet, 10, "I", "I1", "1m");
    let other = branch(&mut sheet, 12, "I", "i1", "2m");
    let before = element_references(sheet.document());
    let mut display = BTreeMap::from([(first, "Load".to_owned()), (second, "LOAD".to_owned())]);
    unique_references(
        &mut display,
        &BTreeSet::from(["load".into(), "Load_3".into()]),
    );
    assert_eq!(display[&first], "Load_2");
    assert_eq!(display[&second], "LOAD_4");
    for (id, name) in [
        (first, "R1"),
        (second, "r1_3"),
        (third, "R1_4"),
        (explicit, "R1_2"),
        (positive, "I1"),
        (other, "i1_2"),
    ] {
        assert_eq!(before[&id], name);
    }
    sheet.select(first, false);
    sheet.arrange(Arrange::ToFront);
    sheet.set_value(second, "7k");
    let reopened: Document = serde_json::from_slice(&serde_json::to_vec(sheet.document())?)?;
    assert_eq!(element_references(&reopened), before);
    assert_eq!(independent_sources(&reopened), ["I1", "i1_2"]);
    assert_eq!(
        resistive_sweep_targets(&reopened),
        ["R1", "R1_2", "R1_4", "r1_3"]
    );
    let deck = of(&reopened, "Stable");
    assert!(deck.wanting.is_empty(), "{:?}", deck.wanting);
    for part in reopened
        .parts()
        .iter()
        .filter(|part| before.contains_key(&part.id))
    {
        let expected = format!("{} 1 0 {}", before[&part.id], part.value);
        assert!(
            deck.lines.contains(&expected),
            "{expected} in {:?}",
            deck.lines
        );
    }
    assert_eq!(
        reopened
            .parts()
            .iter()
            .filter(|p| p.label.eq_ignore_ascii_case("R1"))
            .count(),
        3
    );
    Ok(())
}

#[test]
fn native_class_and_sanitized_caption_choose_the_namespace_before_numbering() {
    let mut sheet = rails();
    for (x, class, label) in [
        (1, 0x020f, "drive, 5 V"),
        (3, 0x0211, "V_drive=1"),
        (5, 0x0210, "drive"),
        (7, 0x020e, "I_drive"),
        (9, 0x020a, "load"),
        (11, 0x020a, "R_load, 1k"),
    ] {
        let id = branch(&mut sheet, x, "native", label, "1");
        sheet.load_native_identity(
            id,
            class,
            vec![
                Pin::new("+", Point::default()),
                Pin::new("-", Point::new(0, 5)),
            ],
            true,
        );
    }
    let hidden = branch(&mut sheet, 13, "V", "V_drive_2", "3");
    sheet.select(hidden, false);
    sheet.hide_or_reconnect_selection();
    assert_eq!(
        independent_sources(sheet.document()),
        ["I_drive", "I_drive_2", "V_drive", "V_drive_2"]
    );
    assert_eq!(
        resistive_sweep_targets(sheet.document()),
        ["R_load", "R_load_2"]
    );
    let deck = of(sheet.document(), "Missing models");
    assert!(deck.lines.is_empty());
    for name in [
        "I_drive",
        "I_drive_2",
        "V_drive",
        "V_drive_2",
        "R_load",
        "R_load_2",
    ] {
        assert!(
            deck.wanting
                .iter()
                .any(|why| why.starts_with(&format!("{name} is a native component"))),
            "{:?}",
            deck.wanting
        );
    }
}
