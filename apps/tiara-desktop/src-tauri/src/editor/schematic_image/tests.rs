use super::*;
use crate::editor::Editor;
use tiara_circuit::{netlist, spice_netlist};
use tiara_simulation::dc_solver;

// This same JSON is checked against the actual PNG scan in the browser.
fn divider() -> Candidate {
    serde_json::from_str(include_str!(
        "../../../../examples/image-import/Divider.json"
    ))
    .unwrap()
}

fn output(draft: &Document) -> f64 {
    let list = spice_netlist::of(draft, "Image");
    assert!(list.wanting.is_empty(), "{:?}", list.wanting);
    let load = list
        .lines
        .iter()
        .find(|line| line.starts_with("R2 "))
        .unwrap();
    let node = load.split_whitespace().nth(1).unwrap();
    let dc = dc_solver::operating_point(&list).unwrap();
    dc.column(&format!("V({node})")).unwrap()[0]
}

#[test]
fn recognized_divider_is_editable_and_solvable() -> Result<(), String> {
    let mut image = divider();
    let draft = image.draft()?;
    assert_eq!(netlist::nets(&draft).len(), 3);
    assert_eq!(draft.virtual_connections().0[0].label, "@OUT");
    assert!((output(&draft) - 10.0 * 1000.0 / (1000.0 + 1000.0)).abs() < 1e-9);
    let load = &mut image.parts[1];
    "3kΩ".clone_into(&mut load.value);
    let source = &mut image.parts[2];
    std::mem::swap(&mut source.a, &mut source.b);
    assert!((output(&image.draft()?) + 10.0 * 3000.0 / (1000.0 + 3000.0)).abs() < 1e-9);
    Ok(())
}

#[test]
fn paired_labels_join_a_break_and_export_with_checked_connectivity() -> Result<(), String> {
    let mut image = divider();
    let mut editor = Editor {
        sheet: Sheet::imported(image.draft()?),
        ..Editor::default()
    };
    assert!(
        editor
            .prepare_tina_export()
            .is_err_and(|e| e.contains("OUT"))
    );
    let lead = image.wires.remove(8);
    image.labels.push(Label {
        text: "OUT".into(),
        at: lead.b,
    });
    let draft = image.draft()?;
    assert!((output(&draft) - 5.).abs() < 1e-9);
    editor.sheet = Sheet::imported(draft);
    let prepared = editor.prepare_tina_export()?;
    let dir = tempfile::tempdir().map_err(|why| why.to_string())?;
    let path = dir.path().join("divider.tsc");
    editor.export_tina_circuit(&prepared, Some(&path))?;
    let mut native = Editor::default();
    assert_eq!(native.open(&path)?.parts.len(), 4);
    assert!(native.native_file);
    Ok(())
}

#[test]
fn refused_ambiguous_connections_and_invalid_parts() {
    let mut image = divider();
    image.wires[0].b.y += 1;
    assert!(image.draft().is_err());
    image = divider();
    image.wires[1].b = image.wires.remove(2).b;
    assert!(image.draft().is_err_and(|e| e.contains("Split")));
    image = divider();
    image.labels[0].at.x -= 1;
    assert!(image.draft().is_err());
    image = divider();
    "R1".clone_into(&mut image.parts[1].label);
    assert!(image.draft().is_err());
    image = divider();
    "NaN".clone_into(&mut image.parts[1].value);
    assert!(image.draft().is_err());
    image = divider();
    image.parts[0].a.x = i32::MIN;
    assert!(image.draft().is_err());
}

#[test]
fn tiny_passives_and_adjacent_nodes_do_not_merge_on_projection() -> Result<(), String> {
    let mut image = divider();
    image.wires.clear();
    image.parts.truncate(2);
    for (p, (kind, y)) in image.parts.iter_mut().zip([("C", 1), ("L", 2)]) {
        kind.clone_into(&mut p.kind);
        p.label = format!("{kind}1");
        "10n".clone_into(&mut p.value);
        p.a = Point::new(1, y);
        p.b = Point::new(2, y);
    }
    image.labels[0].at = image.parts[0].a;
    "W12".clone_into(&mut image.labels[0].text);
    let doc = image.draft()?;
    assert!(doc.virtual_connection_errors().is_empty());
    assert_eq!(
        doc.parts()
            .iter()
            .flat_map(tiara_circuit::schematic_document::Part::joins)
            .collect::<BTreeSet<_>>()
            .len(),
        4
    );
    Ok(())
}
