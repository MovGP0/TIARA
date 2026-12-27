use super::*;
use crate::editor::{AnalysisRequest, Edit};
use tiara_circuit::schematic_document::{Id, Pin, Point, Sheet, WireKind};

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

fn pick(editor: &mut Editor, control: &str) -> Result<(), String> {
    editor.set_optimization_target(Some(part(editor, "C1").number()))?;
    editor.set_control_object(Some(part(editor, control).number()))?;
    Ok(())
}

fn divider(control: &str) -> Result<Editor, String> {
    let mut editor = Editor::default();
    // Ground is drawn first. Drawing net IDs therefore differ from SPICE nodes.
    for y in [16, 0, 8] {
        for (from, to) in [(0, 8), (8, 20)] {
            editor
                .sheet
                .draw_wire(Point::new(from, y), Point::new(to, y), WireKind::Wire);
        }
    }
    for (kind, value, at, length) in [
        ("R", "1k", Point::new(0, 0), 8),
        ("R", "1k", Point::new(0, 8), 8),
        // This capacitor is open for DC. Main reads its value as the voltage goal.
        ("C", "2.5", Point::new(8, 8), 8),
        ("V", "10", Point::new(20, 0), 16),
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
    pick(&mut editor, control)?;
    Ok(editor)
}

fn run(editor: &mut Editor) -> Result<OptimizationReport, String> {
    let completed = editor.prepare_dc_optimization()?.execute()?;
    editor.finish_dc_optimization(completed)
}

#[test]
fn temperature_optimizer_cancellation_and_changed_target_preserve_the_last_result()
-> Result<(), String> {
    let mut editor = divider("R1")?;
    let info = editor.open_temperature_optimization()?;
    let draft = super::TemperatureOptimizationDraft {
        celsius: "127".into(),
        ppm: "1000".into(),
        volts: "2.5".into(),
        from: "1k".into(),
        to: "4k".into(),
    };
    let output = editor
        .prepare_temperature_optimization(&info.session, &draft)?
        .execute()?;
    let retained = editor.finish_temperature_optimization(output)?;
    assert!((retained.value - 3000.0 / 1.1).abs() < 1e-4);
    let next = editor.open_temperature_optimization()?;
    let pending = editor.prepare_temperature_optimization(&next.session, &draft)?;
    editor.cancel_temperature_optimization(&next.session);
    assert!(pending.execute().unwrap_err().contains("cancelled"));
    let session = editor.open_temperature_optimization()?.session;
    let pending = editor
        .prepare_temperature_optimization(&session, &draft)?
        .execute()?;
    editor.set_optimization_target(None)?;
    assert!(editor.finish_temperature_optimization(pending).is_err());
    assert_eq!(
        editor
            .temperature_optimization_result()
            .ok_or("lost result")?
            .text,
        retained.text
    );
    assert!(!editor.sheet.is_modified());
    assert!(
        divider("V1")?
            .open_temperature_optimization()
            .unwrap_err()
            .contains("resistor control")
    );
    Ok(())
}

#[test]
fn divider_search_matches_derived_resistor_and_source_values_and_preserves_state()
-> Result<(), String> {
    for control in ["R1", "R2", "V1"] {
        let mut editor = divider(control)?;
        let prepared = editor.prepare_analysis(AnalysisRequest::OperatingPoint)?;
        let result = prepared.execute()?;
        editor.finish_analysis(&prepared, result)?;
        let before = serde_json::to_value(editor.snapshot()).unwrap();
        let numeric = serde_json::to_value(editor.analysis_status()).unwrap();
        let result = run(&mut editor)?;
        let expected = match control {
            "R1" => 1000.0 * (10.0 - 2.5) / 2.5,
            "R2" => 1000.0 * 2.5 / (10.0 - 2.5),
            _ => 2.5 * (1000.0 + 1000.0) / 1000.0,
        };
        assert!(
            (result.value - expected).abs() < 1e-6,
            "{control}: {} vs {expected}",
            result.value
        );
        assert!((result.reached - 2.5).abs() < 1e-8);
        assert_eq!(result.node, "2");
        assert_eq!(result.control, control);
        assert_eq!(result.target, "C1");
        assert!((result.to / result.from - 1e6).abs() < 1e-6);
        let (r1, r2, voltage) = match control {
            "R1" => (result.value, 1000.0, 10.0),
            "R2" => (1000.0, result.value, 10.0),
            _ => (1000.0, 1000.0, result.value),
        };
        assert!((result.reached - voltage * r2 / (r1 + r2)).abs() < 1e-9);
        assert!(
            result.text.contains("Suggested") && result.text.contains("target component value")
        );
        assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
        assert_eq!(
            serde_json::to_value(editor.analysis_status()).unwrap(),
            numeric
        );
        assert!(editor.optimization_result_is_current());
    }
    Ok(())
}

#[test]
fn changed_picks_or_content_refuse_stale_completion_and_keep_the_previous_report()
-> Result<(), String> {
    let mut editor = divider("R1")?;
    let previous = run(&mut editor)?.text;
    let completed = editor.prepare_dc_optimization()?.execute()?;
    editor.set_control_object(Some(part(&editor, "R2").number()))?;
    assert!(editor.finish_dc_optimization(completed).is_err());
    assert!(!editor.optimization_result_is_current());
    pick(&mut editor, "R1")?;
    let completed = editor.prepare_dc_optimization()?.execute()?;
    editor.set_optimization_target(Some(part(&editor, "R1").number()))?;
    assert!(editor.finish_dc_optimization(completed).is_err());
    pick(&mut editor, "R1")?;
    let completed = editor.prepare_dc_optimization()?.execute()?;
    editor.edit(Edit::SelectAll {})?;
    assert!(editor.finish_dc_optimization(completed).is_ok());
    let completed = editor.prepare_dc_optimization()?.execute()?;
    editor.edit(Edit::Move { dx: 1, dy: 0 })?;
    assert!(editor.finish_dc_optimization(completed).is_err());
    assert_eq!(editor.optimization_result().unwrap().text, previous);
    editor.new_document();
    assert!(editor.optimization_result().is_none());
    Ok(())
}

#[test]
fn identical_macro_instances_cannot_share_an_optimization_completion() -> Result<(), String> {
    let body = divider("R1")?.sheet.project_document();
    let mut editor = Editor::default();
    let first = editor.sheet.place("Macro", Point::new(0, 0));
    let second = editor.sheet.place("Macro", Point::new(40, 0));
    for instance in [first, second] {
        editor.sheet.set_macro_body(instance, body.clone());
    }
    editor.sheet.select(first, false);
    editor.enter_macro_scope()?;
    pick(&mut editor, "R1")?;
    let completed = editor.prepare_dc_optimization()?.execute()?;
    editor.leave_macro_scope()?;
    editor.sheet.select(second, false);
    editor.enter_macro_scope()?;
    pick(&mut editor, "R1")?;
    assert!(editor.finish_dc_optimization(completed).is_err());
    assert!(editor.optimization_result().is_none());
    Ok(())
}

#[test]
fn reopening_an_identical_project_rejects_an_old_optimization_and_resets_picks()
-> Result<(), String> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
        "../../../.temp/optimization-reopen-{}.tsm",
        std::process::id()
    ));
    std::fs::create_dir_all(path.parent().unwrap()).map_err(|error| error.to_string())?;
    let mut editor = divider("R1")?;
    editor.save(&path)?;
    run(&mut editor)?;
    let completed = editor.prepare_dc_optimization()?.execute()?;
    editor.open(&path)?;
    assert!(editor.optimization_result().is_none());
    assert!(editor.snapshot().control_object.is_none());
    pick(&mut editor, "R1")?;
    assert!(editor.finish_dc_optimization(completed).is_err());
    std::fs::remove_file(path).map_err(|error| error.to_string())?;
    Ok(())
}

#[test]
fn missing_choices_ground_targets_and_unsupported_controls_are_refused_by_name()
-> Result<(), String> {
    let mut editor = divider("R1")?;
    editor.set_optimization_target(None)?;
    assert!(
        editor
            .prepare_dc_optimization()
            .unwrap_err()
            .contains("Select Optimization Target")
    );
    pick(&mut editor, "R1")?;
    editor.set_control_object(None)?;
    assert!(
        editor
            .prepare_dc_optimization()
            .unwrap_err()
            .contains("Select Control Object")
    );
    pick(&mut editor, "C1")?;
    assert!(
        editor
            .prepare_dc_optimization()
            .unwrap_err()
            .contains("C1 is beyond")
    );
    pick(&mut editor, "R1")?;
    editor.set_optimization_target(Some(part(&editor, "GND1").number()))?;
    assert!(
        editor
            .prepare_dc_optimization()
            .unwrap_err()
            .contains("non-ground")
    );
    editor.native_file = true;
    assert!(
        editor
            .prepare_dc_optimization()
            .unwrap_err()
            .contains("Native circuit")
    );
    Ok(())
}

#[test]
fn invalid_values_and_unreachable_goals_do_not_replace_success() -> Result<(), String> {
    let mut editor = divider("R1")?;
    let previous = run(&mut editor)?.text;
    let target = part(&editor, "C1");
    let control = part(&editor, "R1");
    for value in ["0", "-1", "1e308", "not_a_value", "1/0"] {
        editor.sheet.set_value(control, value);
        assert!(editor.prepare_dc_optimization().is_err(), "{value}");
    }
    editor.sheet.set_value(control, "1k");
    for value in ["not_a_value", "1/0"] {
        editor.sheet.set_value(target, value);
        assert!(editor.prepare_dc_optimization().unwrap_err().contains("C1"));
    }
    editor.sheet.set_value(target, "20");
    assert!(
        editor
            .prepare_dc_optimization()?
            .execute()
            .unwrap_err()
            .contains("DC Optimization")
    );
    assert_eq!(editor.optimization_result().unwrap().text, previous);
    for text in ["1e999", "1/0", "NaN"] {
        assert!(number(text, "Test value").is_err());
    }
    let mut editor = divider("R1")?;
    let mut saved = serde_json::to_value(editor.sheet.document()).unwrap();
    saved["native_classes"] = serde_json::json!([[part(&editor, "R1").number(), 0x20a]]);
    editor.sheet = Sheet::holding(serde_json::from_value(saved).unwrap());
    assert!(
        editor
            .prepare_dc_optimization()
            .unwrap_err()
            .contains("native component")
    );
    Ok(())
}

#[test]
fn duplicate_controls_follow_the_selected_resistor_in_both_optimizers() -> Result<(), String> {
    let mut editor = divider("R1")?;
    let lower = part(&editor, "R2");
    editor.sheet.set_properties(lower, "r1".into(), "1k".into());
    let upper_report = run(&mut editor)?;
    assert_eq!(upper_report.control, "R1");
    assert!((upper_report.value - 1000.0 * (10.0 - 2.5) / 2.5).abs() < 1e-4);
    editor.set_control_object(Some(lower.number()))?;
    let lower_report = run(&mut editor)?;
    assert_eq!(lower_report.control, "r1_2");
    assert!((lower_report.value - 1000.0 * 2.5 / (10.0 - 2.5)).abs() < 1e-4);
    assert_eq!(editor.open_ac_optimization()?.control, "r1_2");
    assert_eq!(
        editor.control_object().ok_or("Control cleared")?.label,
        "r1"
    );
    Ok(())
}
