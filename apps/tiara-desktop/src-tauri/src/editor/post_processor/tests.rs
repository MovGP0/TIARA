use super::{Definition, Request, Response};
use crate::{AnalysisRequest, ResultPageAction, Workspace};
use tiara_simulation::analysis_request::TransientSettings;

fn source() -> Result<(Workspace, Request), String> {
    let mut workspace = Workspace::default();
    workspace.new_document(true);
    let editor = workspace.active_mut();
    let prepared = editor.prepare_analysis(AnalysisRequest::Transient {
        settings: TransientSettings::default(),
    })?;
    let run = editor.finish_analysis(&prepared, prepared.execute()?)?;
    let name = editor
        .analysis_status()
        .pages
        .pop()
        .ok_or("Missing page")?
        .name;
    let request = Request {
        id: run.id,
        name,
        sample_revision: run.sample_revision,
        plot: 0,
        selected: Vec::new(),
        definitions: vec![Definition {
            name: "Doubled".into(),
            expression: format!("2*{}(t)", run.table.columns[1]),
            x_expression: None,
        }],
        preview: false,
        edit: None,
        remove: None,
    };
    Ok((workspace, request))
}

#[test]
fn preview_and_create_keep_original_samples_and_do_not_publish_twice() -> Result<(), String> {
    let (mut workspace, mut request) = source()?;
    let editor = workspace.active_mut();
    let original = request.source(editor)?.clone();
    request.preview = true;
    let preview = request.capture(editor)?.calculate()?;
    let mut request = preview.captured.request.clone();
    let Response::Preview { points, .. } = preview.apply(editor)? else {
        return Err("Missing preview".into());
    };
    assert_eq!(request.source(editor)?.table.rows, original.table.rows);
    request.preview = false;
    let current = request.clone().capture(editor)?.calculate()?;
    let stale = request.capture(editor)?.calculate()?;
    let Response::Applied { status } = current.apply(editor)? else {
        return Err("No result".into());
    };
    let run = status.result.ok_or("Missing updated result")?;
    assert_eq!(run.id, original.id);
    assert_eq!(status.pages.len(), 1);
    assert_eq!(
        run.table.columns.last().map(String::as_str),
        Some("Doubled")
    );
    for ((before, after), sample) in original.table.rows.iter().zip(&run.table.rows).zip(points) {
        assert_eq!(&after[..before.len()], before);
        assert_eq!(sample, [before[0], before[1] * 2.0]);
        assert_eq!(after.last(), Some(&sample[1]));
    }
    assert!(stale.apply(editor).is_err());
    Ok(())
}

#[test]
fn failed_batch_stale_window_and_complex_domain_cannot_change_results() -> Result<(), String> {
    let (mut workspace, mut request) = source()?;
    let editor = workspace.active_mut();
    let source = request.source(editor)?.clone();
    let pending = request.clone().capture(editor)?.calculate()?;
    request.definitions.push(Definition {
        name: "Broken".into(),
        expression: "1/0".into(),
        x_expression: None,
    });
    assert!(request.clone().capture(editor)?.calculate().is_err());
    assert!(std::sync::Arc::ptr_eq(&source, request.source(editor)?));
    editor.change_result_page(ResultPageAction::Rename {
        name: "New name".into(),
    })?;
    assert!(pending.apply(editor).is_err());
    let mut complex = source.as_ref().clone();
    complex.domain = "frequency";
    editor.result_pages.replace(complex)?;
    request.name = "New name".into();
    assert!(
        request
            .capture(editor)
            .is_err_and(|why| why.contains("Complex"))
    );
    Ok(())
}

#[test]
fn replace_recomputes_dependents_and_delete_respects_their_bindings() -> Result<(), String> {
    let (mut workspace, mut request) = source()?;
    let editor = workspace.active_mut();
    let original = request.source(editor)?.clone();
    let width = original.table.columns.len();
    request.definitions.push(Definition {
        name: "Offset".into(),
        expression: "Doubled(t)+3".into(),
        x_expression: None,
    });
    request
        .clone()
        .capture(editor)?
        .calculate()?
        .apply(editor)?;
    request.sample_revision = editor
        .result_pages
        .current()
        .ok_or("Missing page")?
        .sample_revision
        .clone();
    request.edit = Some("Doubled".into());
    request.definitions.truncate(1);
    request.definitions[0].expression = format!("3*{}(t)", original.table.columns[1]);
    request.preview = true;
    let Response::Preview { points, .. } = request
        .clone()
        .capture(editor)?
        .calculate()?
        .apply(editor)?
    else {
        return Err("Missing preview".into());
    };
    request.preview = false;
    request
        .clone()
        .capture(editor)?
        .calculate()?
        .apply(editor)?;
    let run = editor.result_pages.current().ok_or("Missing result")?;
    assert_eq!(run.table.columns.len(), width + 2);
    for (row, [_, value]) in run.table.rows.iter().zip(points) {
        assert_eq!([row[width], row[width + 1]], [value, value + 3.0]);
    }
    request.sample_revision.clone_from(&run.sample_revision);
    request.edit = None;
    request.definitions.clear();
    request.remove = Some("Doubled".into());
    assert!(request.clone().capture(editor)?.calculate().is_err());
    assert_eq!(editor.sheet.document().saved_curves("time").len(), 2);
    request.remove = Some("Offset".into());
    request
        .clone()
        .capture(editor)?
        .calculate()?
        .apply(editor)?;
    request.sample_revision = editor
        .result_pages
        .current()
        .ok_or("Missing page")?
        .sample_revision
        .clone();
    request.remove = Some("Doubled".into());
    request.capture(editor)?.calculate()?.apply(editor)?;
    assert!(editor.sheet.document().saved_curves("time").is_empty());
    assert_eq!(
        editor
            .result_pages
            .current()
            .ok_or("Missing page")?
            .table
            .rows,
        original.table.rows
    );
    Ok(())
}

#[test]
fn xy_repeats_on_its_own_grid_and_can_be_replaced_or_deleted() -> Result<(), String> {
    let (mut workspace, mut request) = source()?;
    let editor = workspace.active_mut();
    request.definitions[0].x_expression = Some("2*t".into());
    request
        .clone()
        .capture(editor)?
        .calculate()?
        .apply(editor)?;
    let prepared = editor.prepare_analysis(AnalysisRequest::Repeat)?;
    let pages = prepared.execute_pages()?;
    assert_eq!(pages.len(), 2);
    assert!(pages[0].processing.trajectory);
    let xy = pages[0].id.clone();
    let result = editor
        .finish_analysis_pages(&prepared, pages)?
        .ok_or("Missing source")?;
    assert_eq!(result.processing.definitions.len(), 1);
    assert_eq!(result.processing.source_columns, result.table.columns.len());
    let json = serde_json::to_value(&result).map_err(|why| why.to_string())?;
    assert_eq!(
        json["postProcessor"]["definitions"][0]["xExpression"],
        "2*t"
    );
    assert!(
        json["postProcessor"]["definitions"][0]
            .get("inputs")
            .is_none()
    );
    request.id = result.id;
    request.name = result.title;
    request.sample_revision = result.sample_revision;
    request.edit = Some("Doubled".into());
    request.definitions[0].x_expression = Some("-t".into());
    request
        .clone()
        .capture(editor)?
        .calculate()?
        .apply(editor)?;
    let updated = editor.result_pages.current().ok_or("Missing trajectory")?;
    assert_eq!(updated.id, xy);
    for (point, row) in updated.table.rows.iter().zip(&result.table.rows) {
        assert_eq!(point, &[-row[0], row[1] * 2.0]);
    }
    editor.change_result_page(ResultPageAction::Activate {
        id: request.id.clone(),
    })?;
    request.sample_revision = editor
        .result_pages
        .current()
        .ok_or("Missing source")?
        .sample_revision
        .clone();
    request.remove = request.edit.take();
    request.definitions.clear();
    request.capture(editor)?.calculate()?.apply(editor)?;
    assert!(editor.result_pages.by_id(&xy).is_none());
    assert_eq!(editor.analysis_status().pages.len(), 3);
    assert!(editor.sheet.document().saved_curves("time").is_empty());
    Ok(())
}

#[test]
fn stale_document_and_changed_bindings_never_replace_raw_data() -> Result<(), String> {
    let (mut workspace, request) = source()?;
    let editor = workspace.active_mut();
    let pending = request.clone().capture(editor)?.calculate()?;
    let original = request.source(editor)?.clone();
    let saved = tiara_circuit::schematic_document::SavedCurve {
        name: "Old".into(),
        expression: "t".into(),
        x_expression: None,
        inputs: vec!["axis:old".into()],
    };
    editor.sheet.set_saved_curves("time", vec![saved])?;
    assert!(pending.apply(editor).is_err());
    assert!(request.capture(editor).is_err());
    let prepared = editor.prepare_analysis(AnalysisRequest::Repeat)?;
    let result = editor.finish_analysis(&prepared, prepared.execute()?)?;
    assert_eq!(result.processing.errors.len(), 1);
    assert!(result.processing.errors[0].contains("axis changed"));
    assert_eq!(result.table.rows, original.table.rows);
    let repair = Request {
        id: result.id,
        name: result.title,
        sample_revision: result.sample_revision,
        plot: 0,
        selected: Vec::new(),
        preview: false,
        edit: Some("Old".into()),
        remove: None,
        definitions: vec![Definition {
            name: "Repaired".into(),
            expression: "t".into(),
            x_expression: None,
        }],
    };
    repair.capture(editor)?.calculate()?.apply(editor)?;
    let repaired = editor
        .result_pages
        .current()
        .ok_or("Missing repaired diagram")?;
    assert!(repaired.processing.errors.is_empty());
    assert_eq!(
        repaired.table.columns.last().map(String::as_str),
        Some("Repaired")
    );
    assert_eq!(
        editor.sheet.document().saved_curves("time")[0].name,
        "Repaired"
    );
    Ok(())
}

#[test]
fn imported_samples_remain_independent_of_the_circuit() -> Result<(), String> {
    let (mut workspace, mut request) = source()?;
    let editor = workspace.active_mut();
    let prepared = editor.prepare_analysis(AnalysisRequest::Repeat)?;
    let mut imported = prepared.execute()?;
    imported.engine = "Common Simulation Data";
    let result = editor.finish_analysis(&prepared, imported)?;
    assert!(result.processing.absent());
    request.id = result.id;
    request.name = result.title;
    request.sample_revision = result.sample_revision;
    assert!(
        request
            .capture(editor)
            .is_err_and(|why| why.contains("Imported samples"))
    );
    assert!(editor.sheet.document().saved_curves("time").is_empty());
    Ok(())
}

#[test]
fn xy_plot_keeps_its_own_grid_and_source_page() -> Result<(), String> {
    let (mut workspace, mut request) = source()?;
    let editor = workspace.active_mut();
    let original = request.source(editor)?.clone();
    request.definitions[0].x_expression = Some(format!("{}(t)", original.table.columns[1]));
    let Response::Applied { status } = request.capture(editor)?.calculate()?.apply(editor)? else {
        return Err("Missing trajectory".into());
    };
    let run = status.result.ok_or("Missing result")?;
    assert_ne!(run.id, original.id);
    assert_eq!(status.pages.len(), 2);
    for (before, point) in original.table.rows.iter().zip(run.table.rows) {
        assert_eq!(point, [before[1], 2.0 * before[1]]);
    }
    assert_eq!(
        editor
            .result_pages
            .by_id(&original.id)
            .ok_or("Missing source")?
            .table
            .rows,
        original.table.rows
    );
    Ok(())
}
