use super::*;

#[test]
fn target_picking_changes_neither_selection_nor_content_history_and_refuses_invalid_ids()
-> Result<(), String> {
    let mut editor = Editor::default();
    editor.example();
    editor.sheet.mark_saved();
    let before = editor.sheet.project_document();
    let selected = editor.snapshot().selected;
    let part = editor.sheet.document().parts()[1].id;
    let history = (editor.sheet.can_undo(), editor.sheet.can_redo());
    let picked = editor.set_optimization_target(Some(part.number()))?;
    let target = picked.optimization_target.ok_or("Target")?;
    assert_eq!(target.id, part.number());
    assert!(target.node.is_some());
    assert_eq!(picked.selected, selected);
    assert!(before.same_contents(&editor.sheet.project_document()));
    assert!(!editor.is_modified());
    assert_eq!((editor.sheet.can_undo(), editor.sheet.can_redo()), history);
    let current = serde_json::to_value(editor.snapshot()).unwrap();
    assert!(editor.set_optimization_target(Some(u32::MAX)).is_err());
    assert!(
        editor
            .set_optimization_target(Some(editor.sheet.document().wires()[0].id.number()))
            .is_err()
    );
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), current);
    assert!(
        editor
            .set_optimization_target(None)?
            .optimization_target
            .is_none()
    );
    assert!(before.same_contents(&editor.sheet.project_document()));
    Ok(())
}

#[test]
fn deleting_or_hiding_a_target_deactivates_it_and_undo_restores_its_identity() -> Result<(), String>
{
    let mut editor = Editor::default();
    let id = editor
        .sheet
        .place_pinned("R", Point::new(0, 0), definition("R").0);
    editor.set_optimization_target(Some(id.number()))?;
    editor.sheet.select(id, false);
    assert!(editor.edit(Edit::Delete {})?.optimization_target.is_none());
    assert_eq!(
        editor
            .edit(Edit::Undo {})?
            .optimization_target
            .ok_or("Restored target")?
            .id,
        id.number()
    );
    assert!(editor.edit(Edit::Hide {})?.optimization_target.is_none());
    assert!(editor.set_optimization_target(Some(id.number())).is_err());
    assert_eq!(
        editor
            .edit(Edit::Undo {})?
            .optimization_target
            .ok_or("Unhidden target")?
            .id,
        id.number()
    );
    assert!(editor.new_document().optimization_target.is_none());
    Ok(())
}

#[test]
fn equal_component_ids_in_macro_bodies_and_selection_scopes_do_not_share_targets()
-> Result<(), String> {
    let mut child = Sheet::default();
    let child_id = child.place_pinned("C", Point::new(0, 0), definition("C").0);
    let mut editor = Editor::default();
    let root_id = editor
        .sheet
        .place_pinned("R", Point::new(10, 10), definition("R").0);
    assert_eq!(root_id, child_id);
    let instance = editor.sheet.place("Macro", Point::new(20, 20));
    editor
        .sheet
        .set_macro_body(instance, child.project_document());
    editor.set_optimization_target(Some(root_id.number()))?;
    editor.sheet.select(instance, false);
    assert!(editor.enter_macro_scope()?.optimization_target.is_none());
    editor.set_optimization_target(Some(child_id.number()))?;
    assert_eq!(
        editor
            .leave_macro_scope()?
            .optimization_target
            .ok_or("Parent target")?
            .id,
        root_id.number()
    );
    editor.sheet.select(root_id, false);
    assert!(editor.enter_macro_scope()?.optimization_target.is_none());
    editor.set_optimization_target(Some(root_id.number()))?;
    editor.leave_macro_scope()?;
    editor.sheet.select(instance, false);
    let target = editor
        .enter_macro_scope()?
        .optimization_target
        .ok_or("Child target")?;
    assert_eq!(target.id, child_id.number());
    assert_eq!(target.label, "C1");
    Ok(())
}

#[test]
fn successful_open_resets_a_target_but_failed_open_and_save_preserve_it() -> Result<(), String> {
    let path = test_file("target-open.tsm").map_err(|error| error.to_string())?;
    let mut editor = Editor::default();
    editor.example();
    let part = editor.sheet.document().parts()[1].id;
    editor.set_optimization_target(Some(part.number()))?;
    editor.set_control_object(Some(part.number()))?;
    assert_eq!(
        editor
            .save(&path)?
            .optimization_target
            .ok_or("Saved target")?
            .id,
        part.number()
    );
    assert_eq!(
        editor.control_object().ok_or("Saved control")?.id,
        part.number()
    );
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    assert!(editor.open(&path.join("missing.tsm")).is_err());
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    assert!(editor.open(&path)?.optimization_target.is_none());
    assert!(editor.snapshot().control_object.is_none());
    std::fs::remove_file(path).map_err(|error| error.to_string())?;
    Ok(())
}

#[test]
fn control_picking_is_independent_of_target_selection_content_and_symbolic_result()
-> Result<(), String> {
    let mut editor = Editor::default();
    editor.example();
    editor.sheet.mark_saved();
    let target = editor.sheet.document().parts()[1].id;
    let control = editor.sheet.document().parts()[2].id;
    editor.set_optimization_target(Some(target.number()))?;
    let completed = editor.prepare_symbolic_transfer()?.execute()?;
    editor.finish_symbolic_transfer(completed)?;
    let before = editor.sheet.project_document();
    let selection = editor.snapshot().selected;
    let history = (editor.sheet.can_undo(), editor.sheet.can_redo());
    let snapshot = editor.set_control_object(Some(control.number()))?;
    assert_eq!(
        snapshot.control_object.ok_or("Control")?.id,
        control.number()
    );
    assert_eq!(
        snapshot.optimization_target.ok_or("Target")?.id,
        target.number()
    );
    assert_eq!(snapshot.selected, selection);
    assert!(before.same_contents(&editor.sheet.project_document()));
    assert!(!editor.is_modified());
    assert_eq!((editor.sheet.can_undo(), editor.sheet.can_redo()), history);
    assert!(editor.symbolic_result_is_current());
    let snapshot = serde_json::to_value(editor.snapshot()).unwrap();
    for id in [u32::MAX, editor.sheet.document().wires()[0].id.number()] {
        assert!(editor.set_control_object(Some(id)).is_err());
        assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), snapshot);
    }
    let cleared = editor.set_control_object(None)?;
    assert!(cleared.control_object.is_none());
    assert_eq!(
        cleared.optimization_target.ok_or("Target retained")?.id,
        target.number()
    );
    Ok(())
}

#[test]
fn deleting_or_hiding_a_control_deactivates_it_and_undo_restores_it() -> Result<(), String> {
    let mut editor = Editor::default();
    let id = editor
        .sheet
        .place_pinned("R", Point::new(0, 0), definition("R").0);
    editor.set_control_object(Some(id.number()))?;
    editor.sheet.select(id, false);
    for edit in [Edit::Delete {}, Edit::Hide {}] {
        assert!(editor.edit(edit)?.control_object.is_none());
        assert!(editor.set_control_object(Some(id.number())).is_err());
        assert_eq!(
            editor
                .edit(Edit::Undo {})?
                .control_object
                .ok_or("Restored control")?
                .id,
            id.number()
        );
    }
    assert!(editor.new_document().control_object.is_none());
    Ok(())
}

#[test]
fn identical_macro_and_selected_part_scopes_keep_independent_control_objects() -> Result<(), String>
{
    let mut child = Sheet::default();
    let child_id = child.place_pinned("C", Point::new(0, 0), definition("C").0);
    let mut editor = Editor::default();
    let root_id = editor
        .sheet
        .place_pinned("R", Point::new(0, 0), definition("R").0);
    assert_eq!(root_id, child_id);
    let first = editor.sheet.place("Macro", Point::new(20, 20));
    let second = editor.sheet.place("Macro", Point::new(40, 20));
    for instance in [first, second] {
        editor
            .sheet
            .set_macro_body(instance, child.project_document());
    }
    editor.set_control_object(Some(root_id.number()))?;
    editor.sheet.select(first, false);
    assert!(editor.enter_macro_scope()?.control_object.is_none());
    editor.set_control_object(Some(child_id.number()))?;
    assert_eq!(
        editor
            .leave_macro_scope()?
            .control_object
            .ok_or("Parent control")?
            .label,
        "R1"
    );
    editor.sheet.select(second, false);
    assert!(editor.enter_macro_scope()?.control_object.is_none());
    editor.leave_macro_scope()?;
    editor.sheet.select(root_id, false);
    assert!(editor.enter_macro_scope()?.control_object.is_none());
    editor.set_control_object(Some(root_id.number()))?;
    editor.leave_macro_scope()?;
    editor.sheet.select(first, false);
    assert_eq!(
        editor
            .enter_macro_scope()?
            .control_object
            .ok_or("First macro control")?
            .label,
        "C1"
    );
    Ok(())
}
