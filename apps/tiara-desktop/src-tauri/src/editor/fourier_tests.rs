use super::*;

#[test]
fn repeat_reopens_series_and_cannot_run_an_older_analysis() -> Result<(), String> {
    use super::super::AnalysisRequest;
    let mut editor = Editor::default();
    editor.example();
    let op = editor.prepare_analysis(AnalysisRequest::OperatingPoint)?;
    let result = op.execute()?;
    editor.finish_analysis(&op, result)?;
    let dialog = editor.open_series(None)?;
    let job = editor.prepare_series(&dialog.id, settings("V(2)"))?;
    let calculation = editor.accept_series(job.execute()?, |_| Ok(()))?;
    editor.draw_series(&dialog.id, &calculation.id, 0)?;
    let status = editor.analysis_status();
    assert!(status.can_repeat);
    assert!(
        status
            .repeat_series
            .ok_or("Missing series repeat route")?
            .source
            .is_none()
    );
    assert!(editor.prepare_analysis(AnalysisRequest::Repeat).is_err());
    editor.prepare_analysis(AnalysisRequest::OperatingPoint)?;
    assert!(editor.analysis_status().repeat_series.is_none());
    editor.new_document();
    assert!(!editor.analysis_status().can_repeat);
    Ok(())
}

fn settings(output: &str) -> SeriesSettings {
    SeriesSettings {
        start_time: "0".into(),
        base_frequency: "1meg".into(),
        harmonics: "8".into(),
        output: output.into(),
        ..SeriesSettings::default()
    }
}

#[test]
fn native_engineering_suffixes_set_the_fourier_sampling_period() -> Result<(), String> {
    let mut settings = settings("V(2)");
    settings.base_frequency = "1M".into();
    assert_eq!(
        settings.sampling(true)?.0.stop.to_bits(),
        1e-6_f64.to_bits()
    );
    assert_eq!(
        settings.sampling(false)?.0.stop.to_bits(),
        1e3_f64.to_bits()
    );
    Ok(())
}

#[test]
fn calculate_uses_real_solver_data_copies_text_and_draw_alone_publishes() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.example();
    let dialog = editor.open_series(None)?;
    assert!(dialog.outputs.contains(&"V(2)".into()));
    assert!(editor.draw_series(&dialog.id, "missing", 0).is_err());
    let job = editor.prepare_series(&dialog.id, settings("V(2)"))?;
    let mut clipboard = String::new();
    let calculation = editor.accept_series(job.execute()?, |text| {
        clipboard = text.into();
        Ok(())
    })?;
    assert!(editor.analysis_status().pages.is_empty());
    assert!(clipboard.contains("V(2)\r\nHarmonic\tAmplitude (D)\tPhase [deg]"));
    assert!((calculation.rows[0].values[0].ok_or("Missing DC")? - 5.0).abs() < 1e-10);
    assert!(calculation.thd_percent.is_none());
    let result = editor.draw_series(&dialog.id, &calculation.id, 4)?;
    assert_eq!(result.curve_width, 4);
    assert_eq!(result.plots.as_ref().ok_or("Missing plots")?.len(), 2);
    assert!((result.table.rows[0][2] - 5.0).abs() < 1e-10);
    assert_eq!(editor.analysis_status().pages.len(), 1);
    assert!(editor.draw_series(&dialog.id, &calculation.id, 4).is_err());
    Ok(())
}

#[test]
fn presentation_changes_reuse_fft_but_sampling_changes_do_not() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.example();
    let dialog = editor.open_series(None)?;
    let mut chosen = settings("V(2)");
    let job = editor.prepare_series(&dialog.id, chosen.clone())?;
    let first = editor.accept_series(job.execute()?, |_| Ok(()))?;
    chosen.format = CoefficientFormat::ComplexPhase;
    chosen.harmonics = "4".into();
    let next = editor.prepare_series(&dialog.id, chosen.clone())?;
    assert!(matches!(next.work, Work::Reuse(_)));
    assert!(editor.draw_series(&dialog.id, &first.id, 0).is_err());
    let second = editor.accept_series(next.execute()?, |_| Ok(()))?;
    assert_eq!(second.rows.len(), 5);
    assert_eq!(second.columns[0], "Amplitude (C)");
    chosen.samples = "256".into();
    assert!(matches!(
        editor.prepare_series(&dialog.id, chosen)?.work,
        Work::Circuit(_)
    ));
    editor.cancel_series(&dialog.id);
    let reopened = editor.open_series(None)?;
    assert_eq!(reopened.settings.samples, "256");
    editor.new_document();
    assert_eq!(editor.open_series(None)?.settings.samples, "256");
    Ok(())
}

#[test]
fn stale_jobs_source_changes_and_clipboard_errors_do_not_publish_or_enable_draw()
-> Result<(), String> {
    let mut editor = Editor::default();
    editor.example();
    let dialog = editor.open_series(None)?;
    let older = editor.prepare_series(&dialog.id, settings("V(2)"))?;
    let newer = editor.prepare_series(&dialog.id, settings("V(2)"))?;
    assert!(
        editor
            .accept_series(older.execute()?, |_| panic!(
                "A stale job must not copy text"
            ))
            .is_err()
    );
    assert!(
        editor
            .accept_series(newer.execute()?, |_| Err("Clipboard unavailable".into()))
            .is_err()
    );
    assert!(editor.draw_series(&dialog.id, "anything", 0).is_err());
    let job = editor.prepare_series(&dialog.id, settings("V(2)"))?;
    let completed = job.execute()?;
    let id = editor.sheet.document().parts()[1].id;
    editor.sheet.set_value(id, "2k");
    assert!(
        editor
            .accept_series(completed, |_| panic!("Changed source must not copy"))
            .is_err()
    );
    assert!(editor.analysis_status().pages.is_empty());
    let current = editor.open_series(None)?;
    editor.cancel_series(&dialog.id);
    assert!(editor.prepare_series(&current.id, settings("V(2)")).is_ok());
    Ok(())
}

#[test]
fn existing_time_curve_is_fixed_and_deleted_sources_are_refused() -> Result<(), String> {
    let mut editor = Editor::default();
    let table = RunTable {
        columns: vec!["time".into(), "V(test)".into()],
        rows: (0..=128)
            .map(|index| {
                let at = f64::from(index) / 128.0;
                vec![at, 2.0_f64.mul_add((std::f64::consts::TAU * at).cos(), 3.0)]
            })
            .collect(),
    };
    editor.result_pages.publish(AnalysisRun {
        curve_groups: Vec::new(),
        output_groups: Vec::new(),
        processing: crate::editor::post_processor::Page::default(),
        sample_revision: None,
        speaker_audio: None,
        archive: None,
        fourier_series: None,
        phasor_diagram: None,
        noise: None,
        nodal: crate::editor::analysis::NodalSamples::default(),
        id: "time-source".into(),
        curve_width: 0,
        title: "Owned time curve".into(),
        engine: "Built-in solver",
        summary: "Owned provider".into(),
        domain: "time",
        table,
        plots: None,
    })?;
    let source = SeriesSource {
        page_id: "time-source".into(),
        curve: 0,
    };
    let dialog = editor.open_series(Some(source))?;
    assert_eq!(dialog.outputs, ["V(test)"]);
    assert!(dialog.source_name.is_some());
    let mut chosen = settings("V(test)");
    chosen.base_frequency = "1".into();
    chosen.starting_point = StartingPoint::UseInitialConditions;
    let job = editor.prepare_series(&dialog.id, chosen.clone())?;
    let calculation = editor.accept_series(job.execute()?, |_| Ok(()))?;
    assert!((calculation.rows[1].values[0].ok_or("Missing fundamental")? - 2.0).abs() < 1e-10);
    chosen.output = "forged".into();
    assert!(editor.prepare_series(&dialog.id, chosen).is_err());
    editor.change_result_page(super::super::ResultPageAction::Delete {
        id: "time-source".into(),
    })?;
    assert!(editor.draw_series(&dialog.id, &calculation.id, 0).is_err());
    Ok(())
}

#[test]
fn every_native_field_is_validated_and_expired_sessions_cannot_finish() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.example();
    let dialog = editor.open_series(None)?;
    for (field, invalid) in [
        ("start", "-1"),
        ("frequency", "0"),
        ("frequency", "1/0"),
        ("samples", "129"),
        ("harmonics", "65"),
        ("harmonics", "0"),
        ("output", "absent"),
    ] {
        let mut chosen = settings("V(2)");
        match field {
            "start" => chosen.start_time = invalid.into(),
            "frequency" => chosen.base_frequency = invalid.into(),
            "samples" => chosen.samples = invalid.into(),
            "harmonics" => chosen.harmonics = invalid.into(),
            _ => chosen.output = invalid.into(),
        }
        assert!(editor.prepare_series(&dialog.id, chosen).is_err());
    }
    let pending = editor.prepare_series(&dialog.id, settings("V(2)"))?;
    editor.cancel_series(&dialog.id);
    assert!(
        editor
            .accept_series(pending.execute()?, |_| panic!(
                "Cancelled job must not copy"
            ))
            .is_err()
    );
    assert!(
        editor
            .open_series(Some(SeriesSource {
                page_id: "missing".into(),
                curve: usize::MAX
            }))
            .is_err()
    );
    Ok(())
}
