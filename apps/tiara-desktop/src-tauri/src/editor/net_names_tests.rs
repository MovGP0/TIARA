use super::*;

fn names(editor: &Editor) -> serde_json::Value {
    serde_json::to_value(editor.snapshot()).unwrap()["netNames"].clone()
}

#[test]
fn net_names_use_first_drawn_endpoints_and_follow_connectivity_and_undo() {
    let mut editor = Editor::default();
    editor
        .sheet
        .draw_wire(Point::new(20, 10), Point::new(5, 10), WireKind::Wire);
    editor
        .sheet
        .draw_wire(Point::new(5, 10), Point::new(5, 3), WireKind::Wire);
    editor
        .sheet
        .draw_wire(Point::new(-10, -10), Point::new(-5, -10), WireKind::Wire);
    let expected = serde_json::json!([
        {"at":{"x":20,"y":10},"name":"N1"},
        {"at":{"x":-10,"y":-10},"name":"N2"}
    ]);
    assert_eq!(names(&editor), expected);
    editor
        .sheet
        .draw_wire(Point::new(5, 3), Point::new(-10, -10), WireKind::Wire);
    assert_eq!(
        names(&editor),
        serde_json::json!([{"at":{"x":20,"y":10},"name":"N1"}])
    );
    editor.sheet.undo();
    assert_eq!(names(&editor), expected);
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
}

#[test]
fn wire_names_do_not_evaluate_component_pins_outside_the_coordinate_range() {
    let mut editor = Editor::default();
    editor
        .edit(Edit::Place {
            kind: "R".into(),
            at: Point::new(i32::MAX, 6),
        })
        .unwrap();
    editor.sheet.draw_wire(
        Point::new(i32::MIN, 0),
        Point::new(i32::MIN, 5),
        WireKind::Wire,
    );
    assert_eq!(
        names(&editor),
        serde_json::json!([{"at":{"x":i32::MIN,"y":0},"name":"N1"}])
    );
}

#[test]
fn jumper_wire_selection_skips_out_of_range_part_geometry() {
    let mut editor = Editor::default();
    editor
        .edit(Edit::Place {
            kind: "R".into(),
            at: Point::new(i32::MAX, 6),
        })
        .unwrap();
    let mut wires = Vec::new();
    for x in [0, 20] {
        let wire = editor
            .sheet
            .draw_wire(Point::new(x, 0), Point::new(x + 4, 0), WireKind::Wire)
            .unwrap();
        wires.push(wire.number());
        let id = editor.sheet.place_registry(
            tiara_circuit::component_registry::Identity {
                id: "id_component_jumper".into(),
                name: "Jumper".into(),
                code: 3,
                handler: "TJumper".into(),
                library: "AnaComps.dll".into(),
                symbol: tiara_circuit::device_catalogue::Symbol::Default("3".into()),
                designator: "J".into(),
            },
            Point::new(x, 0),
            vec![tiara_circuit::schematic_document::Pin::new(
                "1",
                Point::default(),
            )],
        );
        editor.sheet.rename(id, "CLK");
    }
    assert_eq!(
        names(&editor),
        serde_json::json!([{"at":{"x":0,"y":0},"name":"N1"}])
    );
    let selection = editor.edit(Edit::SelectNet { id: wires[1] }).unwrap();
    assert_eq!(selection.selected, wires);
}

#[test]
fn empty_sheets_and_isolated_parts_have_no_names_but_buses_use_the_main_net_names() {
    let mut editor = Editor::default();
    assert_eq!(names(&editor), serde_json::json!([]));
    editor.sheet.place("R", Point::new(4, 5));
    assert_eq!(names(&editor), serde_json::json!([]));
    editor
        .sheet
        .draw_wire(Point::new(9, 7), Point::new(15, 7), WireKind::Bus);
    assert_eq!(
        names(&editor),
        serde_json::json!([{"at":{"x":9,"y":7},"name":"N1"}])
    );
}

#[test]
fn macro_and_document_switches_never_reuse_another_sheets_net_positions() {
    let mut workspace = Workspace::default();
    let editor = workspace.active_mut();
    editor
        .sheet
        .draw_wire(Point::new(2, 3), Point::new(6, 3), WireKind::Wire);
    let mut child = Sheet::default();
    child.draw_wire(Point::new(70, 80), Point::new(90, 80), WireKind::Wire);
    let instance = editor.sheet.place("Macro", Point::new(0, 0));
    assert!(
        editor
            .sheet
            .set_macro_body(instance, child.project_document())
    );
    editor.sheet.select(instance, false);
    let root = serde_json::to_value(workspace.snapshot()).unwrap();
    workspace.active_mut().enter_macro_scope().unwrap();
    assert_eq!(
        names(workspace.active_mut()),
        serde_json::json!([{"at":{"x":70,"y":80},"name":"N1"}])
    );
    workspace.active_mut().leave_macro_scope().unwrap();
    assert_eq!(names(workspace.active_mut()), root["netNames"]);
    let owner = workspace.snapshot().document_id;
    workspace.new_document(false);
    assert_eq!(workspace.snapshot().net_names.len(), 0);
    let restored = serde_json::to_value(workspace.activate(&owner).unwrap()).unwrap();
    assert_eq!(restored["netNames"], root["netNames"]);
}

#[test]
fn native_wire_projection_uses_native_sheet_positions_without_modifying_the_file() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../.temp")
        .join(format!(
            "net-names-{}-{}.tsc",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut sheet = Sheet::default();
    sheet.draw_wire(Point::new(80, 12), Point::new(3, 12), WireKind::Wire);
    schematic_file::write(&path, &mut sheet).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    let mut editor = Editor::default();
    editor.open(&path).unwrap();
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    assert_eq!(
        names(&editor),
        serde_json::json!([{"at":{"x":80,"y":12},"name":"N1"}])
    );
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    std::fs::remove_file(path).unwrap();
}
