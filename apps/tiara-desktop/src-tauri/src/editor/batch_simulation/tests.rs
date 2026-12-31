use super::*;

mod regulator;
mod resistive;

#[test]
fn native_engineering_suffixes_validate_all_batch_frames_before_launch() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.open(&std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/rlc.tsc"))?;
    let dialog = editor.open_batch_simulation()?;
    let mut fields = dialog.settings;
    fields.included = Included {
        ac_transfer: true,
        transient: false,
        dc_transfer: false,
        noise: false,
    };
    fields.ac_transfer.start_frequency = "10k".into();
    fields.ac_transfer.end_frequency = "1M".into();
    fields.noise.start_frequency = "1m".into();
    fields.noise.end_frequency = "1M".into();
    fields.dc_transfer.main.start = "1m".into();
    fields.dc_transfer.main.end = "1M".into();
    fields.transient.start_display = "1m".into();
    fields.transient.end_display = "1M / 1e6".into();
    let issues = editor.accept_batch_simulation(&dialog.session, fields)?;
    assert!(issues.is_empty(), "{issues:?}");
    let batch = editor.take_batch_simulation(&dialog.session)?;
    assert_eq!(batch.requests.len(), 1);
    let (_, request) = batch.requests.into_iter().next().unwrap();
    editor.prepare_batch_analysis(request)?;
    Ok(())
}

#[test]
fn dc_dialog_and_batch_share_targets_fallback_and_bound_global_samples() -> Result<(), String> {
    use tiara_circuit::global_parameters::{GlobalParameterRow, GlobalParameters};
    let mut editor = Editor::default();
    editor.example();
    editor.sheet.set_global_parameters(GlobalParameters {
        rows: vec![GlobalParameterRow::new("Load", "1k", true)],
        ..GlobalParameters::default()
    });
    let id = editor
        .sheet
        .document()
        .parts()
        .iter()
        .find(|part| part.label == "R2")
        .unwrap()
        .id;
    editor.sheet.set_value(id, "Load");
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    editor.analysis_settings.dc_transfer.main.input = "removed".into();
    editor.analysis_settings.dc_transfer.nested.input = "PARAM Load".into();
    let dialog = editor.open_batch_simulation()?;
    assert_eq!(dialog.sources, ["V1", "R1", "R2", "PARAM Load"]);
    assert_eq!(dialog.sources, editor.analysis_status().sources);
    let mut draft = dialog.settings;
    assert_eq!(draft.dc_transfer.main.input, "V1");
    assert_eq!(draft.dc_transfer.nested.input, "PARAM Load");
    draft.included.dc_transfer = true;
    draft.dc_transfer.main.points = "3".into();
    draft.dc_transfer.nested.start = "1k".into();
    draft.dc_transfer.nested.end = "3k".into();
    draft.dc_transfer.nested.points = "2".into();
    assert!(
        editor
            .accept_batch_simulation(&dialog.session, draft.clone())?
            .is_empty()
    );
    let batch = editor.take_batch_simulation(&dialog.session)?;
    let (_, request) = batch.requests.into_iter().next().unwrap();
    let result = editor.prepare_captured_analysis(request)?.execute()?;
    for load in [1000.0, 3000.0] {
        let label = format!("V(2) [PARAM Load={load}]");
        let voltage = result
            .table
            .columns
            .iter()
            .position(|key| key == &label)
            .unwrap();
        for row in &result.table.rows {
            assert!((row[voltage] - row[0] * load / (1000.0 + load)).abs() < 1e-9);
        }
    }
    let mut settings = draft.dc_transfer;
    std::mem::swap(&mut settings.main, &mut settings.nested);
    let result = editor
        .prepare_analysis(AnalysisRequest::DcTransfer { settings })?
        .execute()?;
    assert_eq!(result.table.columns[0], "PARAM Load");
    let voltage = result
        .table
        .columns
        .iter()
        .position(|key| key == "V(2) [V1=5]")
        .unwrap();
    for row in &result.table.rows {
        assert!((row[voltage] - 5.0 * row[0] / (1000.0 + row[0])).abs() < 1e-9);
    }
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    Ok(())
}

#[test]
fn excluded_frames_still_validate_and_cross_field_errors_allow_other_commits() -> Result<(), String>
{
    let mut editor = Editor::default();
    editor.example();
    let original = editor.analysis_settings.clone();
    let dialog = editor.open_batch_simulation()?;
    let mut draft = dialog.settings;
    draft.transient.end_display = "2m".into();
    draft.ac_transfer.start_frequency = "2meg".into();
    draft.ac_transfer.loop_gain_only = true;
    draft.dc_transfer.nested.end = draft.dc_transfer.nested.start.clone();
    draft.included.transient = true;
    draft.noise.signal_amplitude = "0.5".into();

    let issues = editor.accept_batch_simulation(&dialog.session, draft)?;
    let frames: Vec<_> = issues.iter().map(|issue| issue.analysis).collect();
    assert_eq!(
        frames,
        [BatchAnalysis::AcTransfer, BatchAnalysis::DcTransfer]
    );
    assert_eq!(editor.analysis_settings.transient.end_display, "2m");
    assert_eq!(
        editor.analysis_settings.ac_transfer.start_frequency,
        original.ac_transfer.start_frequency
    );
    assert!(editor.analysis_settings.ac_transfer.loop_gain_only);
    assert_eq!(editor.analysis_settings.dc_transfer, original.dc_transfer);
    assert_eq!(editor.analysis_settings.noise.signal_amplitude, "0.5");
    assert!(editor.batch_simulation.included.transient);
    assert!(editor.take_batch_simulation(&dialog.session).is_err());
    Ok(())
}

#[test]
fn numeric_parser_stops_later_collectors_and_leaves_includes_unchanged() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.example();
    let dialog = editor.open_batch_simulation()?;
    let mut draft = dialog.settings;
    draft.transient.end_display = "2m".into();
    draft.ac_transfer.start_frequency = "20".into();
    draft.ac_transfer.loop_gain_only = true;
    draft.dc_transfer.main.points = "bad count".into();
    draft.noise.signal_amplitude = "2".into();
    draft.included.transient = true;
    let issues = editor.accept_batch_simulation(&dialog.session, draft)?;
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].analysis, BatchAnalysis::DcTransfer);
    assert!(issues[0].message.contains("Main sweep Number of points"));
    assert_eq!(editor.analysis_settings.transient.end_display, "2m");
    // The AC collector returned, but its range copy occurs after the Noise collector.
    assert_eq!(editor.analysis_settings.ac_transfer.start_frequency, "10");
    assert!(editor.analysis_settings.ac_transfer.loop_gain_only);
    assert!((editor.analysis_settings.noise.signal()? - 0.001).abs() < 1e-15);
    assert_eq!(editor.batch_simulation.included, Included::default());
    editor.cancel_batch_simulation(&dialog.session);
    assert!(editor.take_batch_simulation(&dialog.session).is_err());
    Ok(())
}

#[test]
fn invalid_ceiling_keeps_the_batch_editable_and_the_previous_timing_intact() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.example();
    let dialog = editor.open_batch_simulation()?;
    let old = editor.analysis_settings.transient.clone();
    let mut draft = dialog.settings;
    draft.included.transient = true;
    draft.transient.max_step = Some("0".into());
    let issues = editor.accept_batch_simulation(&dialog.session, draft.clone())?;
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].analysis, BatchAnalysis::Transient);
    assert!(issues[0].message.contains("Maximum time step"));
    assert_eq!(editor.analysis_settings.transient, old);
    draft.transient.max_step = Some("500p".into());
    assert!(
        editor
            .accept_batch_simulation(&dialog.session, draft)?
            .is_empty()
    );
    assert_eq!(
        editor.analysis_settings.transient.max_step.as_deref(),
        Some("500p")
    );
    Ok(())
}

#[test]
fn integration_default_is_captured_at_batch_acceptance() -> Result<(), String> {
    use tiara_circuit::schematic_file::{TransientIntegration, TransientIntegrationMethod};
    let mut editor = Editor::default();
    editor.example();
    let gear = TransientIntegration {
        method: TransientIntegrationMethod::Gear,
        order: 3,
    };
    editor.default_integration = Some(gear);
    let dialog = editor.open_batch_simulation()?;
    let mut draft = dialog.settings;
    draft.included.transient = true;
    assert!(
        editor
            .accept_batch_simulation(&dialog.session, draft)?
            .is_empty()
    );
    editor.default_integration = None;
    let batch = editor.take_batch_simulation(&dialog.session)?;
    let (_, request) = batch.requests.into_iter().next().unwrap();
    assert!(
        matches!(&request, AnalysisRequest::Transient { settings } if settings.integration == Some(gear))
    );
    editor.prepare_captured_analysis(request)?;
    assert_eq!(editor.analysis_settings.transient.integration, None);
    Ok(())
}

#[test]
fn acceptance_freezes_settings_in_order_and_is_consumed_once() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.example();
    let dialog = editor.open_batch_simulation()?;
    let mut draft = dialog.settings;
    assert!(dialog.sources.contains(&draft.dc_transfer.main.input));
    assert!(dialog.sources.contains(&draft.dc_transfer.nested.input));
    draft.included = Included {
        transient: true,
        ac_transfer: true,
        dc_transfer: true,
        noise: true,
    };
    draft.transient.end_display = "2m".into();
    draft.transient.max_step = Some("1u".into());
    draft.noise.signal_amplitude = "4".into();
    assert!(
        editor
            .accept_batch_simulation(&dialog.session, draft.clone())?
            .is_empty()
    );
    editor.analysis_settings.transient.end_display = "3m".into();
    editor.analysis_settings.noise.signal_amplitude = "5".into();
    let batch = editor.take_batch_simulation(&dialog.session)?;
    assert_eq!(
        batch
            .requests
            .iter()
            .map(|(kind, _)| *kind)
            .collect::<Vec<_>>(),
        [
            BatchAnalysis::Transient,
            BatchAnalysis::AcTransfer,
            BatchAnalysis::DcTransfer,
            BatchAnalysis::Noise
        ]
    );
    assert!(matches!(&batch.requests[0].1,
        AnalysisRequest::Transient { settings } if settings.end_display == "2m" && settings.max_step.as_deref() == Some("1u")));
    assert!(matches!(&batch.requests[3].1,
        AnalysisRequest::Noise { settings } if settings.signal_amplitude == "4"));
    assert!(editor.take_batch_simulation(&dialog.session).is_err());
    editor.new_document();
    assert!(batch.validate_source(&editor).is_err());
    assert!(
        editor
            .accept_batch_simulation(&dialog.session, draft)
            .is_err()
    );
    Ok(())
}

#[test]
fn cancelling_before_ok_never_collects_defaults_or_launches() -> Result<(), String> {
    let mut editor = Editor::default();
    let dialog = editor.open_batch_simulation()?;
    assert!(editor.take_batch_simulation(&dialog.session).is_err());
    editor.cancel_batch_simulation(&dialog.session);
    assert!(
        editor
            .accept_batch_simulation(&dialog.session, dialog.settings)
            .is_err()
    );
    let reopened = editor.open_batch_simulation()?;
    assert_eq!(reopened.settings.included, Included::default());
    assert!(
        editor
            .accept_batch_simulation(&reopened.session, reopened.settings)?
            .is_empty()
    );
    let batch = editor.take_batch_simulation(&reopened.session)?;
    assert!(batch.requests.is_empty());
    Ok(())
}

#[test]
fn accepted_ac_dc_and_noise_run_after_a_transient_preflight_failure() -> Result<(), String> {
    use tiara_circuit::schematic_document::{Pin, Point};
    use tiara_simulation::noise::NoiseDiagram;

    let mut editor = Editor::default();
    editor.example();
    editor.sheet.place_pinned(
        "Output",
        Point::new(44, 12),
        vec![Pin::new("1", Point::new(0, 0))],
    );
    let dialog = editor.open_batch_simulation()?;
    let mut draft = dialog.settings;
    draft.included.transient = true;
    draft.included.ac_transfer = true;
    draft.included.dc_transfer = true;
    draft.included.noise = true;
    draft.transient.use_switch_model = true;
    draft.dc_transfer.main.points = "3".into();
    draft.noise.diagrams = vec![NoiseDiagram::Input, NoiseDiagram::Output];
    assert!(
        editor
            .accept_batch_simulation(&dialog.session, draft)?
            .is_empty()
    );
    let mut batch = editor.take_batch_simulation(&dialog.session)?;
    let mut errors = Vec::new();
    let mut titles = Vec::new();
    for (analysis, request) in std::mem::take(&mut batch.requests) {
        batch.validate_source(&editor)?;
        match editor.prepare_analysis(request) {
            Ok(prepared) => {
                let pages = prepared.execute_pages()?;
                titles.extend(pages.iter().map(|page| page.title.clone()));
                editor.finish_analysis_pages(&prepared, pages)?;
            }
            Err(message) => errors.push(BatchIssue { analysis, message }),
        }
    }
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].analysis, BatchAnalysis::Transient);
    assert!(errors[0].message.to_lowercase().contains("switch"));
    assert_eq!(
        titles,
        [
            "AC Transfer Characteristic",
            "DC Transfer Characteristic",
            "Output Noise",
            "Input Noise"
        ]
    );
    assert_eq!(editor.analysis_status().pages.len(), 4);
    assert!(editor.analysis_status().repeat_noise);
    Ok(())
}
