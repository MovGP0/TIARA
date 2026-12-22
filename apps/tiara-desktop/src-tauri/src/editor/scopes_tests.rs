use super::*;

fn inside_macro() -> (Editor, Id) {
    let mut child = Sheet::default();
    child.place_pinned("R", Point::new(10, 10), definition("R").0);
    let mut editor = Editor::default();
    editor.sheet.place("L", Point::new(30, 30));
    let instance = editor.sheet.place("Macro", Point::new(0, 0));
    assert!(
        editor
            .sheet
            .set_macro_body(instance, child.project_document())
    );
    editor.sheet.mark_saved();
    editor.sheet.select(instance, false);
    editor.enter_macro_scope().unwrap();
    (editor, instance)
}

#[test]
fn leaving_without_a_parent_is_refused_without_state_changes() {
    let mut editor = Editor::default();
    editor.example();
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    assert!(
        editor
            .leave_macro_scope()
            .unwrap_err()
            .contains("no parent")
    );
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
}

#[test]
fn leaving_an_unchanged_macro_restores_parent_selection_and_history() -> Result<(), String> {
    let (mut editor, instance) = inside_macro();
    let before = editor.sheet.project_document();
    let parent = editor.leave_macro_scope()?;
    assert_eq!(parent.macro_depth, 0);
    assert_eq!(parent.selected, [instance.number()]);
    assert_eq!(parent.parts.len(), 2);
    assert!(before.same_contents(&editor.sheet.project_document()));
    assert!(!parent.modified && parent.can_undo && !parent.can_redo);
    Ok(())
}

#[test]
fn leaving_an_edited_macro_keeps_its_body_as_one_parent_undo_step() -> Result<(), String> {
    let (mut editor, instance) = inside_macro();
    let before = editor.sheet.project_document();
    editor.edit(Edit::Place {
        kind: "C".into(),
        at: Point::new(20, 20),
    })?;
    editor.edit(Edit::Place {
        kind: "L".into(),
        at: Point::new(25, 25),
    })?;
    let parent = editor.leave_macro_scope()?;
    assert!(parent.modified && parent.can_undo);
    assert_eq!(parent.parts.len(), 2);
    assert_eq!(
        editor
            .sheet
            .document()
            .macro_body(instance)
            .ok_or("Macro body")?
            .parts()
            .len(),
        3
    );
    editor.edit(Edit::Undo {})?;
    assert!(before.same_contents(&editor.sheet.project_document()));
    assert!(!editor.sheet.is_modified());
    editor.edit(Edit::Redo {})?;
    assert_eq!(
        editor
            .sheet
            .document()
            .macro_body(instance)
            .ok_or("Redone macro body")?
            .parts()
            .len(),
        3
    );
    Ok(())
}

#[test]
fn leaving_a_scope_invalidates_properties_even_when_parent_part_ids_and_content_match()
-> Result<(), String> {
    let mut child = Sheet::default();
    child.place_pinned("R", Point::new(10, 10), definition("R").0);
    let mut editor = Editor::default();
    editor
        .sheet
        .place_pinned("R", Point::new(10, 10), definition("R").0);
    let instance = editor.sheet.place("Macro", Point::new(0, 0));
    assert!(
        editor
            .sheet
            .set_macro_body(instance, child.project_document())
    );
    editor.sheet.select(instance, false);
    assert!(editor.sheet.enter_macro());
    editor.sheet.select_all();
    let pending = editor.component_properties(editor.sheet.document().parts()[0].id.number())?;
    editor.leave_macro_scope()?;
    let before = editor.sheet.project_document();
    assert!(
        editor
            .apply_component_properties(&pending.session, "Wrong sheet".into(), "2k".into())
            .is_err()
    );
    assert!(before.same_contents(&editor.sheet.project_document()));
    Ok(())
}

#[test]
fn entering_without_components_is_refused_atomically() -> Result<(), String> {
    let mut editor = Editor::default();
    for annotation in [false, true] {
        if annotation {
            editor.edit(Edit::Note {
                kind: NoteKind::Text,
                at: Point::new(5, 5),
            })?;
            editor.sheet.select_all();
        }
        let before = serde_json::to_value(editor.snapshot()).unwrap();
        assert!(
            editor
                .enter_macro_scope()
                .unwrap_err()
                .contains("Select a component")
        );
        assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    }
    Ok(())
}

#[test]
fn entering_a_selected_part_invalidates_parent_properties_without_modifying_the_project()
-> Result<(), String> {
    let mut editor = Editor::default();
    let id = editor
        .sheet
        .place_pinned("R", Point::new(10, 10), definition("R").0);
    editor
        .sheet
        .place_pinned("C", Point::new(30, 10), definition("C").0);
    editor.sheet.mark_saved();
    editor.sheet.select(id, false);
    let pending = editor.component_properties(id.number())?;
    let before = editor.sheet.project_document();
    let scoped = editor.enter_macro_scope()?;
    assert_eq!(scoped.macro_depth, 1);
    assert_eq!(scoped.parts.len(), 1);
    assert_eq!(scoped.parts[0].id, id);
    assert!(!scoped.modified && !scoped.can_undo && !scoped.can_redo);
    assert!(before.same_contents(&editor.sheet.project_document()));
    assert!(
        editor
            .apply_component_properties(&pending.session, "Old session".into(), "2k".into())
            .is_err()
    );
    editor.leave_macro_scope()?;
    assert!(before.same_contents(&editor.sheet.project_document()));
    Ok(())
}

#[test]
fn nested_scoped_save_writes_the_full_project_and_retains_its_saved_checkpoint()
-> Result<(), String> {
    let path = test_file("nested-scoped-project.tsm").map_err(|error| error.to_string())?;
    let mut editor = Editor::default();
    let id = editor
        .sheet
        .place_pinned("R", Point::new(10, 10), definition("R").0);
    let other = editor
        .sheet
        .place_pinned("C", Point::new(30, 10), definition("C").0);
    editor.sheet.select(id, false);
    editor.enter_macro_scope()?;
    editor.sheet.select(id, false);
    assert_eq!(editor.enter_macro_scope()?.macro_depth, 2);
    editor.edit(Edit::Value {
        id: id.number(),
        value: "3k".into(),
    })?;
    let saved = editor.save(&path)?;
    assert!(!saved.modified);
    assert_eq!(saved.macro_depth, 2);
    let loaded = macro_file::read(&path).map_err(|error| error.to_string())?;
    assert_eq!(loaded.circuit.parts().len(), 2);
    assert!(
        loaded
            .circuit
            .parts()
            .iter()
            .any(|part| part.id == other && part.kind == "C")
    );
    assert!(
        loaded
            .circuit
            .parts()
            .iter()
            .any(|part| part.id == id && part.value == "3k")
    );
    assert!(!editor.leave_macro_scope()?.modified);
    let parent = editor.leave_macro_scope()?;
    assert!(!parent.modified && parent.can_undo);
    assert_eq!(parent.parts.len(), 2);
    assert!(editor.edit(Edit::Undo {})?.modified);
    assert!(!editor.edit(Edit::Redo {})?.modified);
    std::fs::remove_file(path).map_err(|error| error.to_string())?;
    Ok(())
}

#[test]
fn saving_an_unchanged_native_scope_preserves_every_parent_record() -> Result<(), String> {
    let source = Path::new(env!("TIARA_EXAMPLES")).join("1st Steps/RLC_1.TSC");
    let path = test_file("scoped-native-copy.tsc").map_err(|error| error.to_string())?;
    let original = std::fs::read(&source).map_err(|error| error.to_string())?;
    let mut editor = Editor::default();
    let opened = editor.open(&source)?;
    let part = opened.parts.first().ok_or("Native component")?.id;
    editor.edit(Edit::Select {
        id: Some(part.number()),
    })?;
    let scoped = editor.enter_macro_scope()?;
    assert_eq!(scoped.format, Format::Tsc);
    assert_eq!(scoped.macro_depth, 1);
    assert!(!editor.save(&path)?.modified);
    assert_eq!(
        std::fs::read(&path).map_err(|error| error.to_string())?,
        original
    );
    let parent = editor.leave_macro_scope()?;
    assert_eq!(parent.parts.len(), opened.parts.len());
    assert!(!parent.modified);
    std::fs::remove_file(path).map_err(|error| error.to_string())?;
    Ok(())
}
