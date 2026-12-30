use super::{Edit, Editor, Point};
use crate::ComponentLibrary;
use tiara_circuit::{draft_symbols, library_symbol, spice_netlist};

type Test = Result<(), Box<dyn std::error::Error>>;

#[test]
fn power_marker_drawings_have_one_placement_each_and_round_trip() -> Test {
    let mut editor = Editor::default();
    let mut drawings = std::collections::BTreeSet::new();
    let mut groups = std::collections::BTreeMap::new();
    for (index, (kind, name)) in draft_symbols::power_symbols().enumerate() {
        let at = Point::new(i32::try_from(index)? * 10, 4);
        let added = editor.edit(Edit::Place {
            kind: kind.into(),
            at,
        })?;
        let part = added.parts.last().ok_or("missing marker")?;
        let symbol = draft_symbols::for_part(part).ok_or("drawing")?;
        assert!(drawings.insert(symbol.svg()), "{kind}");
        *groups
            .entry(draft_symbols::power_group(kind).ok_or("group")?)
            .or_insert(0) += 1;
        assert_eq!(part.pin_places().len(), 1);
        assert_eq!(part.pin_places()[0].1, at);
        assert_eq!(
            library_symbol::power_label(part).map(|(_, label)| label),
            draft_symbols::power_default(kind)
        );
        let choice =
            editor.last_component(&added.interactive_owner, &ComponentLibrary::default())?;
        assert_eq!(choice.tool, kind);
        assert_eq!(choice.name, name);
    }
    assert_eq!(groups["Power"], 4);
    assert_eq!(groups["Ground"], 6);
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("rails.tsm");
    let saved = editor.save(&path)?;
    let mut reopened = Editor::default();
    assert_eq!(reopened.open(&path)?.parts, saved.parts);
    let mut json: serde_json::Value = serde_json::from_slice(&std::fs::read(path)?)?;
    assert_eq!(json["version"], 54);
    json["version"] = 53.into();
    assert!(tiara_core::macro_file::decode(&serde_json::to_vec(&json)?).is_err());
    Ok(())
}

#[test]
fn power_marker_edits_change_the_net_without_replacing_the_symbol() -> Test {
    let mut editor = Editor::default();
    for (x, kind) in [(0, "PowerRail"), (10, "PowerPositive"), (20, "GND")] {
        editor.edit(Edit::Place {
            kind: kind.into(),
            at: Point::new(x, 0),
        })?;
        editor.edit(Edit::Wire {
            from: Point::new(x, 0),
            to: Point::new(x, 4),
        })?;
    }
    let node = |editor: &Editor, x| {
        spice_netlist::node_at(editor.sheet.document(), Point::new(x, 4)).ok_or("node")
    };
    let change = |id, value: &str| Edit::Value {
        id,
        value: value.into(),
    };
    let ids: Vec<_> = editor
        .sheet
        .document()
        .parts()
        .iter()
        .map(|p| p.id.number())
        .collect();
    assert_ne!(node(&editor, 0)?, node(&editor, 10)?);
    editor.edit(change(ids[1], "VCC"))?;
    assert_eq!(node(&editor, 0)?, node(&editor, 10)?);
    let names = super::net_names::of_document(editor.sheet.document());
    assert_eq!(names.iter().filter(|n| n.name == "VCC").count(), 1);
    let first = editor.sheet.document().wires()[0].id.number();
    assert_eq!(
        super::net_names::wire_selection(editor.sheet.document(), first)?.len(),
        2
    );
    editor.edit(Edit::Undo {})?;
    assert_ne!(node(&editor, 0)?, node(&editor, 10)?);
    editor.edit(Edit::Redo {})?;
    assert_eq!(node(&editor, 0)?, node(&editor, 10)?);
    for invalid in ["", " VCC", "VCC ", "${VCC}", "bad\tlabel"] {
        assert!(editor.edit(change(ids[1], invalid)).is_err());
    }
    assert_eq!(node(&editor, 20)?, "0");
    editor.edit(change(ids[2], "AGND"))?;
    assert_ne!(node(&editor, 20)?, "0");
    editor.edit(change(ids[2], "GND"))?;
    assert_eq!(node(&editor, 20)?, "0");
    Ok(())
}
