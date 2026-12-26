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
    let Response::Preview { points } = preview.apply(editor)? else {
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
