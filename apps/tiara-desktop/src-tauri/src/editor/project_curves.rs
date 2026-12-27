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
