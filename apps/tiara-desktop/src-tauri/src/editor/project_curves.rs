use super::post_processor::{Request, Response};
use super::{AnalysisRequest, Edit, Editor};
use serde_json::json;
use tiara_simulation::analysis_request::{StartingPoint, TransientSettings};

type Test = Result<(), Box<dyn std::error::Error>>;

fn transient() -> AnalysisRequest {
    AnalysisRequest::Transient {
        settings: TransientSettings {
            end_display: "2m".into(),
            starting_point: StartingPoint::ZeroInitialValues,
            ..TransientSettings::default()
        },
    }
}

fn add(editor: &mut Editor, definition: &serde_json::Value) -> Test {
    let source = editor
        .result_pages
        .current()
        .ok_or("Missing source diagram")?;
    let request: Request = serde_json::from_value(json!({
        "id":source.id,"name":editor.result_pages.name(&source.id),
        "sampleRevision":source.sample_revision, "plot":0,"selected":[],
        "preview":false, "definitions":[definition]
    }))?;
    let response = request.capture(editor)?.calculate()?.apply(editor)?;
    assert!(matches!(response, Response::Applied { .. }));
    Ok(())
}

#[test]
fn project_curves_save_reopen_repeat_and_undo_both_circuit_formats() -> Test {
    for extension in ["tsm", "tsc"] {
        let path = super::output_path_tests::TestFile::new(extension);
        let mut editor = Editor::default();
        if extension == "tsm" {
            editor.example();
        } else {
            editor
                .open(&std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/rc.tsc"))?;
        }
        editor.save(&path.0)?;
        let prepared = editor.prepare_analysis(transient())?;
        let source = editor.finish_analysis(&prepared, prepared.execute()?)?;
        // The analysis itself can change the stored time range.
        editor.save(&path.0)?;
        assert!(!editor.is_modified());
        let value = format!("{}(t)", source.table.columns[1]);
        add(
            &mut editor,
            &json!({"name":"Half","expression":format!("{value}/2")}),
        )?;
        assert!(editor.is_modified());
        editor.edit(Edit::Undo {})?;
        assert!(!editor.is_modified());
        editor.edit(Edit::Redo {})?;
        assert!(editor.is_modified());
        add(
            &mut editor,
            &json!({"name":"Residual","expression":format!("{value}-Half(t)"),"xExpression":"2*t"}),
        )?;
        editor.save(&path.0)?;
        assert!(!editor.is_modified());
        let mut reopened = Editor::default();
        reopened.open(&path.0)?;
        assert_eq!(reopened.sheet.document().saved_curves("time").len(), 2);
        for request in [transient(), AnalysisRequest::Repeat] {
            let prepared = reopened.prepare_analysis(request)?;
            let pages = prepared.execute_pages()?;
            let [xy, series] = pages.as_slice() else {
                return Err("Expected trajectory and trace".into());
            };
            assert_eq!(
                series.table.columns.last().map(String::as_str),
                Some("Half")
            );
            assert_eq!(xy.table.columns, ["2*t", "Residual"]);
            assert!(!series.table.rows.is_empty());
            assert_eq!(xy.table.rows.len(), series.table.rows.len());
            for (row, point) in series.table.rows.iter().zip(&xy.table.rows) {
                let half = row[1] / 2.;
                assert_eq!(row.last().copied(), Some(half));
                assert_eq!(point, &[row[0] * 2., half]);
            }
            reopened.finish_analysis_pages(&prepared, pages)?;
            assert!(!reopened.is_modified());
        }
    }
    Ok(())
}

#[test]
fn project_filters_recompute_after_reopening_and_keep_the_original_solver_samples() -> Test {
    for extension in ["tsm", "tsc"] {
        let path = super::output_path_tests::TestFile::new(extension);
        let mut editor = Editor::default();
        if extension == "tsm" {
            editor.example();
        } else {
            editor
                .open(&std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/rc.tsc"))?;
        }
        let prepared = editor.prepare_analysis(transient())?;
        let source = editor.finish_analysis(&prepared, prepared.execute()?)?;
        let signal = format!("{}(t)", source.table.columns[1]);
        let expressions = [
            ("Mean", format!("smooth({signal},5)")),
            ("Middle", format!("median({signal},3)")),
            ("Low", format!("lowpass({signal},2500)")),
            ("High", format!("highpass({signal},2500)")),
        ];
        for (name, expression) in &expressions {
            add(&mut editor, &json!({"name":name, "expression":expression}))?;
        }
        editor.save(&path.0)?;
        let mut reopened = Editor::default();
        reopened.open(&path.0)?;
        let curves = reopened.sheet.document().saved_curves("time");
        assert_eq!(curves.len(), expressions.len());
        for (saved, (name, expression)) in curves.iter().zip(&expressions) {
            assert_eq!(saved.name, *name);
            assert_eq!(&saved.expression, expression);
        }
        let prepared = reopened.prepare_analysis(transient())?;
        let original = prepared.execute()?;
        let replay = prepared.execute_pages()?;
        let [page] = replay.as_slice() else {
            return Err("Expected one diagram with four calculated traces".into());
        };
        assert!(
            page.processing.errors.is_empty(),
            "{:?}",
            page.processing.errors
        );
        let raw = &original.table.rows;
        let width = original.table.columns.len();
        assert_eq!(page.table.rows.len(), raw.len());
        assert!(raw.len() > 5);
        for (i, row) in page.table.rows.iter().enumerate() {
            assert_eq!(row[..width], raw[i]);
            let window = &raw[i.saturating_sub(2)..raw.len().min(i + 3)];
            let count = f64::from(u32::try_from(window.len())?);
            let expected = window.iter().map(|sample| sample[1]).sum::<f64>() / count;
            let [mean, _, low, high] = row[width..] else {
                return Err("Missing filtered samples".into());
            };
            let tolerance = 1e-9 * row[1].abs().max(1.0);
            assert!((expected - mean).abs() < tolerance);
            assert!((low + high - row[1]).abs() < tolerance);
        }
    }
    Ok(())
}
