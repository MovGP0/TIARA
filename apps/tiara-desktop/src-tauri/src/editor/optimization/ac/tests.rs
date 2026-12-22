use super::*;
use crate::editor::Edit;
use tiara_circuit::schematic_document::{Id, Pin, Point, WireKind};

fn part(editor: &Editor, label: &str) -> Id {
    editor
        .sheet
        .document()
        .parts()
        .iter()
        .find(|part| part.label == label)
        .unwrap()
        .id
}

fn low_pass() -> Result<Editor, String> {
    let mut editor = Editor::default();
    for y in [0, 16] {
        editor
            .sheet
            .draw_wire(Point::new(0, y), Point::new(20, y), WireKind::Wire);
    }
    editor
        .sheet
        .draw_wire(Point::new(0, 8), Point::new(8, 8), WireKind::Wire);
    for (kind, value, at, length) in [
        ("R", "1k", Point::new(0, 0), 8),
        ("C", "1u", Point::new(0, 8), 8),
        ("V", "2", Point::new(20, 0), 16),
    ] {
        editor.sheet.place_pinned_with_value(
            kind,
            at,
            vec![
                Pin::new("1", Point::new(0, 0)),
                Pin::new("2", Point::new(0, length)),
            ],
            value,
        );
    }
    editor.sheet.place_pinned(
        "GND",
        Point::new(0, 16),
        vec![Pin::new("1", Point::new(0, 0))],
    );
    editor.sheet.mark_saved();
    editor.set_optimization_target(Some(part(&editor, "C1").number()))?;
    editor.set_control_object(Some(part(&editor, "R1").number()))?;
    Ok(editor)
}

fn request(editor: &mut Editor) -> Result<(String, AcOptimizationDraft), String> {
    let info = editor.open_ac_optimization()?;
    assert!(!info.nodes.contains(&"0".into()));
    assert!(info.nodes.contains(&info.draft.node));
    let draft = AcOptimizationDraft {
        frequency: "1k".into(),
        magnitude: "1".into(),
        from: "1".into(),
        to: "10k".into(),
        ..info.draft
    };
    Ok((info.session, draft))
}

fn run(editor: &mut Editor) -> Result<AcOptimizationReport, String> {
    let (token, draft) = request(editor)?;
    let completed = editor.prepare_ac_optimization(&token, &draft)?.execute()?;
    editor.finish_ac_optimization(completed)
}

#[test]
fn actual_ac_search_uses_explicit_frequency_and_goal_without_editing_state() -> Result<(), String> {
    let mut editor = low_pass()?;
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    let settings = serde_json::to_value(editor.analysis_status()).unwrap();
    let report = run(&mut editor)?;
    let expected = 3.0_f64.sqrt() / (std::f64::consts::TAU * 1000.0 * 1e-6);
    assert!((report.value - expected).abs() < 1e-6);
    assert!((report.reached - 1.0).abs() < 1e-8);
    assert_eq!(report.control, "R1");
    assert_eq!(report.target, "C1");
    assert!(
        report.text.contains("AC Optimization") && report.text.contains("Voltage magnitude goal")
    );
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    assert_eq!(
        serde_json::to_value(editor.analysis_status()).unwrap(),
        settings
    );
    assert!(editor.optimization_result().is_none());
    assert!(editor.ac_optimization_result().is_some());
    Ok(())
}

#[test]
fn opening_and_canceling_does_not_create_a_result_or_change_the_document() -> Result<(), String> {
    let mut editor = low_pass()?;
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    let info = editor.open_ac_optimization()?;
    assert_eq!(info.document_id, editor.snapshot().document_id);
    assert!(info.draft.frequency.is_empty() && info.draft.magnitude.is_empty());
    assert_eq!(info.draft.from, "1");
    assert_eq!(info.draft.to, "1000000");
    editor.cancel_ac_optimization("another-session");
    assert!(editor.optimization.ac_session.is_some());
    editor.cancel_ac_optimization(&info.session);
    assert!(editor.optimization.ac_session.is_none());
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    assert!(editor.ac_optimization_result().is_none());
    Ok(())
}

#[test]
fn canceled_reopened_or_changed_sessions_cannot_publish_old_worker_results() -> Result<(), String> {
    let mut editor = low_pass()?;
    let previous = run(&mut editor)?.text;
    for change in ["cancel", "reopen", "control", "target", "contents"] {
        let (token, draft) = request(&mut editor)?;
        let completed = editor.prepare_ac_optimization(&token, &draft)?.execute()?;
        match change {
            "cancel" => editor.cancel_ac_optimization(&token),
            "reopen" => {
                editor.open_ac_optimization()?;
            }
            "control" => {
                editor.set_control_object(Some(part(&editor, "C1").number()))?;
            }
            "target" => {
                editor.set_optimization_target(Some(part(&editor, "R1").number()))?;
            }
            _ => {
                editor.edit(Edit::SelectAll {})?;
                editor.edit(Edit::Move { dx: 1, dy: 0 })?;
            }
        }
        assert!(
            editor.finish_ac_optimization(completed).is_err(),
            "{change}"
        );
        assert_eq!(editor.ac_optimization_result().unwrap().text, previous);
        if change == "contents" {
            editor.sheet.undo();
        }
        editor.set_control_object(Some(part(&editor, "R1").number()))?;
        editor.set_optimization_target(Some(part(&editor, "C1").number()))?;
    }
    Ok(())
}

#[test]
fn selection_changes_are_allowed_but_foreign_document_completion_is_refused() -> Result<(), String>
{
    let mut editor = low_pass()?;
    let (token, draft) = request(&mut editor)?;
    editor.edit(Edit::SelectAll {})?;
    let completed = editor.prepare_ac_optimization(&token, &draft)?.execute()?;
    editor.finish_ac_optimization(completed)?;
    let (token, draft) = request(&mut editor)?;
    let completed = editor.prepare_ac_optimization(&token, &draft)?.execute()?;
    let mut other = low_pass()?;
    request(&mut other)?;
    assert!(other.finish_ac_optimization(completed).is_err());
    assert!(other.prepare_ac_optimization(&token, &draft).is_err());
    assert!(other.ac_optimization_result().is_none());
    Ok(())
}

#[test]
fn invalid_inputs_and_failed_search_keep_the_previous_report_and_session() -> Result<(), String> {
    let mut editor = low_pass()?;
    let previous = run(&mut editor)?.text;
    let (token, good) = request(&mut editor)?;
    for (field, value) in [
        ("node", "0"),
        ("node", "missing"),
        ("frequency", "0"),
        ("frequency", "1e999"),
        ("magnitude", "-1"),
        ("from", "0"),
        ("to", "1"),
    ] {
        let mut draft = good.clone();
        match field {
            "node" => draft.node = value.into(),
            "frequency" => draft.frequency = value.into(),
            "magnitude" => draft.magnitude = value.into(),
            "from" => draft.from = value.into(),
            _ => draft.to = value.into(),
        }
        assert!(
            editor.prepare_ac_optimization(&token, &draft).is_err(),
            "{field}={value}"
        );
    }
    let bad = AcOptimizationDraft {
        magnitude: "3".into(),
        ..good.clone()
    };
    assert!(
        editor
            .prepare_ac_optimization(&token, &bad)?
            .execute()
            .is_err()
    );
    assert_eq!(editor.ac_optimization_result().unwrap().text, previous);
    assert!(editor.prepare_ac_optimization(&token, &good).is_ok());
    editor
        .sheet
        .draw_wire(Point::new(30, 0), Point::new(35, 0), WireKind::Wire);
    assert!(editor.prepare_ac_optimization(&token, &good).is_err());
    Ok(())
}

#[test]
fn unsupported_native_and_source_controls_are_refused_by_name() -> Result<(), String> {
    let mut editor = low_pass()?;
    editor.set_control_object(Some(part(&editor, "V1").number()))?;
    assert!(editor.open_ac_optimization().unwrap_err().contains("V1"));
    editor.native_file = true;
    assert!(
        editor
            .open_ac_optimization()
            .unwrap_err()
            .contains("Native")
    );
    Ok(())
}

#[test]
fn identical_macro_scopes_cannot_share_a_dialog_or_worker_completion() -> Result<(), String> {
    let body = low_pass()?.sheet.project_document();
    let mut editor = Editor::default();
    let first = editor.sheet.place("Macro", Point::new(0, 0));
    let second = editor.sheet.place("Macro", Point::new(40, 0));
    for instance in [first, second] {
        editor.sheet.set_macro_body(instance, body.clone());
    }
    editor.sheet.select(first, false);
    editor.enter_macro_scope()?;
    editor.set_control_object(Some(part(&editor, "R1").number()))?;
    editor.set_optimization_target(Some(part(&editor, "C1").number()))?;
    let (token, draft) = request(&mut editor)?;
    let completed = editor.prepare_ac_optimization(&token, &draft)?.execute()?;
    editor.leave_macro_scope()?;
    editor.sheet.select(second, false);
    editor.enter_macro_scope()?;
    editor.set_control_object(Some(part(&editor, "R1").number()))?;
    editor.set_optimization_target(Some(part(&editor, "C1").number()))?;
    assert!(editor.prepare_ac_optimization(&token, &draft).is_err());
    assert!(editor.finish_ac_optimization(completed).is_err());
    assert!(editor.ac_optimization_result().is_none());
    Ok(())
}

#[test]
fn capacitor_control_and_request_serialization_keep_the_units_and_explicit_inputs()
-> Result<(), String> {
    let mut editor = low_pass()?;
    editor.set_control_object(Some(part(&editor, "C1").number()))?;
    let info = editor.open_ac_optimization()?;
    assert_eq!(info.unit, "F");
    let draft = AcOptimizationDraft {
        frequency: "1k".into(),
        magnitude: "1".into(),
        from: "1n".into(),
        to: "1m".into(),
        ..info.draft
    };
    let encoded = serde_json::to_value(&draft).unwrap();
    let draft: AcOptimizationDraft = serde_json::from_value(encoded.clone()).unwrap();
    let completed = editor
        .prepare_ac_optimization(&info.session, &draft)?
        .execute()?;
    let report = editor.finish_ac_optimization(completed)?;
    let expected = 3.0_f64.sqrt() / (std::f64::consts::TAU * 1000.0 * 1000.0);
    assert!((report.value / expected - 1.0).abs() < 1e-8);
    let mut unknown = encoded;
    unknown["applyToCircuit"] = serde_json::Value::Bool(true);
    assert!(serde_json::from_value::<AcOptimizationDraft>(unknown).is_err());
    Ok(())
}

#[test]
fn workspace_cancel_reaches_the_original_document_without_canceling_another_dialog()
-> Result<(), String> {
    let mut workspace = crate::Workspace::default();
    *workspace.active_mut() = low_pass()?;
    let first_id = workspace.snapshot().document_id;
    let (first_token, first_draft) = request(workspace.active_mut())?;
    let completed = workspace
        .active_mut()
        .prepare_ac_optimization(&first_token, &first_draft)?
        .execute()?;
    // Keep the first circuit open, then activate a different circuit/dialog.
    workspace.new_document(false);
    *workspace.active_mut() = low_pass()?;
    let (other_token, other_draft) = request(workspace.active_mut())?;
    workspace.cancel_ac_optimization(&first_token);
    assert!(
        workspace
            .active_mut()
            .prepare_ac_optimization(&other_token, &other_draft)
            .is_ok()
    );
    workspace.activate(&first_id)?;
    assert!(
        workspace
            .active_mut()
            .prepare_ac_optimization(&first_token, &first_draft)
            .is_err()
    );
    assert!(
        workspace
            .active_mut()
            .finish_ac_optimization(completed)
            .is_err()
    );
    assert!(workspace.active_mut().ac_optimization_result().is_none());
    Ok(())
}

fn current_rc() -> Result<Editor, String> {
    let mut editor = Editor::default();
    for y in [0, 16] {
        for (from, to) in [(0, 10), (10, 20)] {
            editor
                .sheet
                .draw_wire(Point::new(from, y), Point::new(to, y), WireKind::Wire);
        }
    }
    for (kind, value, x, pins) in [
        (
            "R",
            "1k",
            0,
            vec![
                Pin::new("1", Point::new(0, 0)),
                Pin::new("2", Point::new(0, 16)),
            ],
        ),
        (
            "C",
            "1u",
            10,
            vec![
                Pin::new("1", Point::new(0, 0)),
                Pin::new("2", Point::new(0, 16)),
            ],
        ),
        (
            "I",
            "1m",
            20,
            vec![
                Pin::new("1", Point::new(0, 16)),
                Pin::new("2", Point::new(0, 0)),
            ],
        ),
    ] {
        editor
            .sheet
            .place_pinned_with_value(kind, Point::new(x, 0), pins, value);
    }
    editor.sheet.place_pinned(
        "GND",
        Point::new(0, 16),
        vec![Pin::new("1", Point::new(0, 0))],
    );
    editor.set_control_object(Some(part(&editor, "R1").number()))?;
    editor.set_optimization_target(Some(part(&editor, "C1").number()))?;
    editor.sheet.mark_saved();
    Ok(editor)
}

#[test]
fn current_driven_rc_analysis_and_optimization_use_the_actual_schematic() -> Result<(), String> {
    use crate::AnalysisRequest;
    use tiara_simulation::analysis_request::{AcTransferSettings, Spacing};
    let mut editor = current_rc()?;
    let prepared = editor.prepare_analysis(AnalysisRequest::AcTransfer {
        settings: AcTransferSettings {
            start_frequency: "100".into(),
            end_frequency: "200".into(),
            points: "2".into(),
            sweep_type: Spacing::Linear,
            ..Default::default()
        },
    })?;
    let result = prepared.execute()?;
    let node = editor.optimization_target().unwrap().node.unwrap();
    let column = result
        .table
        .columns
        .iter()
        .position(|name| name == &format!("V({node})"))
        .unwrap();
    let angular_c = std::f64::consts::TAU * 100.0 * 1e-6;
    let loading = angular_c * 1000.0;
    let expected_ac = 1e-3 * 1000.0 / loading.mul_add(loading, 1.0).sqrt();
    assert!((result.table.rows[0][column] - expected_ac).abs() < 1e-10);
    editor.finish_analysis(&prepared, result)?;
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    let retained = serde_json::to_value(editor.analysis_status()).unwrap();
    let info = editor.open_ac_optimization()?;
    let draft = AcOptimizationDraft {
        frequency: "100".into(),
        magnitude: "0.5".into(),
        from: "1".into(),
        to: "10000".into(),
        ..info.draft
    };
    let completed = editor
        .prepare_ac_optimization(&info.session, &draft)?
        .execute()?;
    let report = editor.finish_ac_optimization(completed)?;
    // V = I R/sqrt(1+(omega C R)^2), solved for R at the voltage goal.
    let term = 0.5 * angular_c;
    let expected_r = 0.5 / term.mul_add(-term, 1e-3_f64.powi(2)).sqrt();
    assert!((report.value - expected_r).abs() < 1e-6);
    assert!((report.reached - 0.5).abs() < 1e-8);
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    assert_eq!(
        serde_json::to_value(editor.analysis_status()).unwrap(),
        retained
    );
    Ok(())
}
