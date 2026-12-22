use super::*;
use tiara_core::user_settings::UserSettings;

fn loose_resistor() -> Result<Editor, String> {
    let mut editor = Editor::default();
    editor.edit(Edit::Place {
        kind: "R".into(),
        at: Point::new(12, 10),
    })?;
    editor.sheet.mark_saved();
    Ok(editor)
}

#[test]
fn manual_erc_runs_real_checks_and_selects_owned_targets_without_changing_history()
-> Result<(), String> {
    let mut editor = loose_resistor()?;
    let before = editor.sheet.project_document();
    let history = (
        editor.sheet.can_undo(),
        editor.sheet.can_redo(),
        editor.sheet.is_modified(),
    );
    let report = editor.check_rules();
    assert!(report.show_window && report.has_issues);
    let index = report
        .rows
        .iter()
        .position(|row| row.message.contains("R1 pin 1 is joined to nothing"))
        .ok_or("Loose-pin finding")?;
    let selected = editor.select_rules_result(&report.session, index)?;
    assert_eq!(selected.selected, [selected.parts[0].id.number()]);
    assert!(before.same_contents(&editor.sheet.project_document()));
    assert_eq!(
        (
            editor.sheet.can_undo(),
            editor.sheet.can_redo(),
            editor.sheet.is_modified()
        ),
        history
    );
    editor.close_rules();
    let closed = editor.snapshot().rules.ok_or("Retained report")?;
    assert!(!closed.show_window);
    assert_eq!(closed.rows.len(), report.rows.len());
    assert_eq!(editor.snapshot().selected, selected.selected);
    Ok(())
}

#[test]
fn stale_and_invalid_erc_rows_are_refused_atomically_but_selection_changes_are_allowed()
-> Result<(), String> {
    let mut editor = loose_resistor()?;
    let report = editor.check_rules();
    let index = report
        .rows
        .iter()
        .position(|row| !row.ids.is_empty())
        .ok_or("Finding target")?;
    editor.edit(Edit::Select { id: None })?;
    editor.select_rules_result(&report.session, index)?;
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    for (session, index) in [
        ("old", index),
        (report.session.as_str(), usize::MAX),
        (report.session.as_str(), 0),
    ] {
        assert!(editor.select_rules_result(session, index).is_err());
        assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    }
    editor.edit(Edit::Move { dx: 1, dy: 0 })?;
    let changed = serde_json::to_value(editor.snapshot()).unwrap();
    assert!(
        editor
            .select_rules_result(&report.session, index)
            .unwrap_err()
            .contains("circuit changed")
    );
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), changed);
    Ok(())
}

#[test]
fn automatic_erc_rechecks_content_edits_and_keeps_options_across_documents() -> Result<(), String> {
    let mut editor = loose_resistor()?;
    let options = RulesOptions {
        automatic: true,
        show_warnings: true,
        recurse: false,
    };
    editor.change_rules_options(options);
    let checked = editor
        .edit(Edit::Place {
            kind: "C".into(),
            at: Point::new(20, 10),
        })?
        .rules
        .ok_or("Automatic report")?;
    assert_eq!(checked.options, options);
    assert!(checked.show_window);
    let selected = editor
        .edit(Edit::SelectAll {})?
        .rules
        .ok_or("Retained report")?;
    assert_eq!(selected.session, checked.session);
    let moved = editor
        .edit(Edit::Move { dx: 1, dy: 0 })?
        .rules
        .ok_or("Moved report")?;
    assert_ne!(moved.session, checked.session);
    assert!(editor.new_document().rules.is_none());
    assert_eq!(editor.check_rules().options, options);
    Ok(())
}

#[test]
fn automatic_erc_suppresses_clean_and_warning_only_reports_until_requested() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.change_rules_options(RulesOptions {
        automatic: true,
        ..RulesOptions::default()
    });
    editor.refresh_automatic_rules();
    let clean = editor.snapshot().rules.ok_or("Clean automatic report")?;
    assert!(!clean.has_issues && !clean.show_window);
    let warnings = editor
        .edit(Edit::Place {
            kind: "R".into(),
            at: Point::new(12, 10),
        })?
        .rules
        .ok_or("Warning report")?;
    assert!(warnings.has_issues && !warnings.show_window);
    assert!(
        !warnings
            .rows
            .iter()
            .any(|row| row.kind == "error" || row.kind == "coverage")
    );
    editor.change_rules_options(RulesOptions {
        automatic: true,
        show_warnings: true,
        ..RulesOptions::default()
    });
    editor.refresh_automatic_rules();
    assert!(
        editor
            .snapshot()
            .rules
            .ok_or("Shown warning report")?
            .show_window
    );
    editor.sheet = Sheet::default();
    editor.refresh_automatic_rules();
    let resolved = editor.snapshot().rules.ok_or("Resolved report")?;
    assert!(resolved.show_window && !resolved.has_issues);
    editor.close_rules();
    editor.refresh_automatic_rules();
    assert!(!editor.snapshot().rules.ok_or("Clean report")?.show_window);
    Ok(())
}

#[test]
fn automatic_erc_always_presents_errors_and_incomplete_pin_coverage() -> Result<(), String> {
    use tiara_circuit::ddb_device::Facing;
    let mut editor = Editor::default();
    editor.change_rules_options(RulesOptions {
        automatic: true,
        ..RulesOptions::default()
    });
    for _ in 0..2 {
        editor.sheet.place_pinned(
            "TAnd2Gate",
            Point::new(0, 0),
            vec![
                Pin::new("A", Point::new(0, 0)).facing(Facing::Left),
                Pin::new("B", Point::new(0, 8)).facing(Facing::Left),
                Pin::new("Y", Point::new(8, 4)).facing(Facing::Right),
            ],
        );
    }
    editor
        .sheet
        .draw_wire(Point::new(8, 4), Point::new(12, 4), WireKind::Wire);
    editor.refresh_automatic_rules();
    let conflict = editor.snapshot().rules.ok_or("Conflicting outputs")?;
    assert!(conflict.show_window);
    assert!(
        conflict
            .rows
            .iter()
            .any(|row| row.kind == "error" && row.ids.len() == 2)
    );
    editor.sheet = Sheet::default();
    editor.sheet.place_pinned(
        "Unknown",
        Point::new(0, 0),
        vec![Pin::new("OUT", Point::new(0, 0))],
    );
    editor.refresh_automatic_rules();
    let incomplete = editor.snapshot().rules.ok_or("Incomplete coverage")?;
    assert!(incomplete.show_window && incomplete.has_issues);
    assert!(
        incomplete
            .rows
            .iter()
            .any(|row| row.kind == "coverage" && row.message.contains("OUT"))
    );
    Ok(())
}

#[test]
fn erc_options_persist_in_their_own_settings_file() -> Result<(), String> {
    let path = test_file("erc-preferences.json").map_err(|error| error.to_string())?;
    let mut editor = loose_resistor()?;
    editor.configure_rules(UserSettings::read(&path));
    let options = RulesOptions {
        automatic: true,
        show_warnings: true,
        recurse: true,
    };
    editor.change_rules_options(options);
    let mut reopened = Editor::default();
    reopened.configure_rules(UserSettings::read(&path));
    assert_eq!(reopened.check_rules().options, options);
    std::fs::remove_file(path).map_err(|error| error.to_string())?;
    Ok(())
}

#[test]
fn multi_level_erc_reveals_the_correct_macro_instance_and_returns_without_edits()
-> Result<(), String> {
    let mut child = Sheet::default();
    let part = child.place_pinned(
        "R",
        Point::new(10, 10),
        vec![Pin::new("1", Point::new(0, 0))],
    );
    child.set_properties(part, "InnerR".into(), "1k".into());
    let mut editor = Editor::default();
    let instance = editor.sheet.place("Macro", Point::new(0, 0));
    assert!(
        editor
            .sheet
            .set_macro_body(instance, child.project_document())
    );
    editor.sheet.mark_saved();
    assert!(
        !editor
            .check_rules()
            .rows
            .iter()
            .any(|row| row.message.contains("InnerR"))
    );
    editor.change_rules_options(RulesOptions {
        recurse: true,
        ..RulesOptions::default()
    });
    let before = editor.sheet.project_document();
    let report = editor.check_rules();
    let index = report
        .rows
        .iter()
        .position(|row| row.message.contains("InnerR pin"))
        .ok_or("Nested finding")?;
    assert_eq!(report.rows[index].path, [instance.number()]);
    let revealed = editor.select_rules_result(&report.session, index)?;
    assert_eq!(revealed.macro_depth, 1);
    assert_eq!(revealed.parts[0].label, "InnerR");
    assert_eq!(revealed.selected, [part.number()]);
    assert!(before.same_contents(&editor.sheet.project_document()));
    assert!(!revealed.modified);
    let parent = editor.leave_macro_scope()?;
    assert_eq!(parent.macro_depth, 0);
    assert_eq!(parent.parts[0].id, instance);
    assert!(before.same_contents(&editor.sheet.project_document()));
    assert!(!parent.modified);
    Ok(())
}
