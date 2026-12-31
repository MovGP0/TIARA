use super::*;
use crate::{AnalysisRequest, ResultPageAction};

fn transient_page(id: &str) -> AnalysisRun {
    AnalysisRun {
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
        id: id.into(),
        curve_width: 2,
        title: "Existing transient".into(),
        engine: "Fixture source",
        summary: String::new(),
        domain: "time",
        plots: None,
        table: RunTable {
            columns: vec!["time".into(), "V(in)".into(), "V(out)".into()],
            rows: (0..=128)
                .map(|index| {
                    let t = f64::from(index) / 128_000.0;
                    let value = 2.0 * (std::f64::consts::TAU * 3000.0 * t).cos();
                    vec![t, 9.0, value]
                })
                .collect(),
        },
    }
}

fn selected_curve(page_id: &str) -> SeriesSource {
    SeriesSource {
        page_id: page_id.into(),
        curve: 1,
    }
}

#[test]
fn selected_spectrum_uses_only_the_chosen_signal_and_keeps_source_and_repeat() -> Result<(), String>
{
    let mut editor = Editor::default();
    editor.example();
    let run = editor.prepare_analysis(AnalysisRequest::OperatingPoint)?;
    editor.finish_analysis(&run, run.execute()?)?;
    editor.result_pages.publish(transient_page("captured"))?;
    let original = editor
        .result_pages
        .snapshot("captured")
        .cloned()
        .ok_or("Missing source")?;
    let dialog = editor.open_spectrum(Some(selected_curve("captured")))?;
    assert_eq!(dialog.outputs, ["V(out)"]);
    assert_eq!(
        dialog.source_name.as_deref(),
        Some("Existing transient · V(out)")
    );
    assert_eq!(dialog.settings.start_time, "0");
    assert_eq!(dialog.settings.end_time, "0.001");
    let mut draft = dialog.settings;
    draft.minimum_frequency = "2k".into();
    draft.maximum_frequency = "4k".into();
    draft.samples = "128".into();
    draft.mode = SpectrumMode::Spectrum;
    draft.phase_correction = false;
    // The circuit initial condition has no effect on a captured source.
    draft.starting_point = StartingPoint::UseInitialConditions;
    let completed = editor
        .prepare_spectrum(&dialog.id, draft, DEFAULT_NUMERIC_PRECISION)?
        .execute()?;
    let status = editor.finish_spectrum(completed, 0)?;
    assert_eq!(status.pages.len(), 3);
    assert!(status.can_repeat && !status.repeat_spectrum);
    assert!(
        editor
            .result_pages
            .snapshot("captured")
            .is_some_and(|page| Arc::ptr_eq(page, &original))
    );
    let spectrum = status.result.ok_or("Missing spectrum")?;
    assert_eq!(spectrum.engine, "Fixture source");
    assert_eq!(
        spectrum.table.columns,
        ["Frequency [Hz]", "V(out) real", "V(out) imaginary"]
    );
    assert!((spectrum.table.rows[1][1] - 1.0).abs() < 1e-10);
    assert!(
        editor
            .prepare_analysis(AnalysisRequest::Repeat)?
            .execute()?
            .title
            .contains("operating point")
    );
    Ok(())
}

#[test]
fn selected_spectrum_rejects_an_unsuitable_or_replaced_curve_before_publication()
-> Result<(), String> {
    let mut editor = Editor::default();
    let mut frequency = transient_page("frequency");
    frequency.domain = "frequency";
    editor.result_pages.publish(frequency)?;
    assert!(
        editor
            .open_spectrum(Some(selected_curve("frequency")))
            .is_err()
    );
    editor.result_pages.publish(transient_page("captured"))?;
    let old = editor.open_spectrum(Some(selected_curve("captured")))?;
    editor.result_pages.replace(transient_page("captured"))?;
    assert!(
        editor
            .prepare_spectrum(&old.id, old.settings, DEFAULT_NUMERIC_PRECISION)
            .is_err()
    );
    let dialog = editor.open_spectrum(Some(selected_curve("captured")))?;
    let mut invalid = dialog.settings.clone();
    invalid.output = "V(in)".into();
    assert!(
        editor
            .prepare_spectrum(&dialog.id, invalid, DEFAULT_NUMERIC_PRECISION)
            .is_err()
    );
    let mut invalid = dialog.settings.clone();
    invalid.end_time = "2m".into();
    assert!(
        editor
            .prepare_spectrum(&dialog.id, invalid, DEFAULT_NUMERIC_PRECISION)
            .is_err()
    );
    let completed = editor
        .prepare_spectrum(&dialog.id, dialog.settings, DEFAULT_NUMERIC_PRECISION)?
        .execute()?;
    editor.change_result_page(ResultPageAction::Delete {
        id: "captured".into(),
    })?;
    assert!(editor.finish_spectrum(completed, 0).is_err());
    assert_eq!(editor.analysis_status().pages.len(), 1);
    Ok(())
}

fn settings() -> SpectrumSettings {
    SpectrumSettings {
        start_time: "0".into(),
        end_time: "1m".into(),
        samples: "128".into(),
        output: "V(2)".into(),
        mode: SpectrumMode::Spectrum,
        phase_correction: false,
        ..SpectrumSettings::default()
    }
}

#[test]
fn standalone_spectrum_runs_its_transient_publishes_both_pages_and_owns_repeat()
-> Result<(), String> {
    let mut editor = Editor::default();
    editor.example();
    let dialog = editor.open_spectrum(None)?;
    assert!(dialog.outputs.contains(&"V(2)".into()));
    let completed = editor
        .prepare_spectrum(&dialog.id, settings(), DEFAULT_NUMERIC_PRECISION)?
        .execute()?;
    assert!(editor.analysis_status().pages.is_empty());
    let result = editor.finish_spectrum(completed, 3)?;
    assert_eq!(result.pages.len(), 2);
    assert!(result.repeat_spectrum && result.can_repeat);
    let spectrum = result.result.ok_or("Missing spectrum")?;
    assert_eq!(spectrum.title, "Fourier Spectrum");
    assert_eq!(spectrum.curve_width, 3);
    assert_eq!(
        spectrum.table.columns,
        ["Frequency [Hz]", "V(2) real", "V(2) imaginary"]
    );
    assert_eq!(spectrum.table.rows.len(), 64);
    assert!((spectrum.table.rows[0][1] - 5.0).abs() < 1e-10);
    assert!(
        spectrum.table.rows[1..]
            .iter()
            .all(|row| row[1].hypot(row[2]) < 1e-10)
    );
    let source = editor
        .change_result_page(ResultPageAction::Activate {
            id: result.pages[0].id.clone(),
        })?
        .result
        .ok_or("Missing transient")?;
    assert_eq!(source.domain, "time");
    let repeat = editor.open_spectrum(None)?;
    assert_eq!(repeat.settings.samples, "128");
    assert_eq!(repeat.settings.output, "V(2)");
    assert!(editor.prepare_analysis(AnalysisRequest::Repeat).is_err());
    editor.prepare_analysis(AnalysisRequest::OperatingPoint)?;
    assert!(!editor.analysis_status().repeat_spectrum);
    Ok(())
}

#[test]
fn standalone_spectrum_rejects_bad_ranges_missing_outputs_and_expired_sources() -> Result<(), String>
{
    let mut editor = Editor::default();
    editor.example();
    let dialog = editor.open_spectrum(None)?;
    let mut invalid = settings();
    invalid.maximum_frequency = "1meg".into();
    assert!(
        editor
            .prepare_spectrum(&dialog.id, invalid, DEFAULT_NUMERIC_PRECISION)
            .err()
            .ok_or("Expected range error")?
            .contains("Nyquist")
    );
    let mut invalid = settings();
    invalid.output = "V(missing)".into();
    assert!(
        editor
            .prepare_spectrum(&dialog.id, invalid, DEFAULT_NUMERIC_PRECISION)
            .err()
            .ok_or("Expected output error")?
            .contains("available")
    );
    let cancelled = editor
        .prepare_spectrum(&dialog.id, settings(), DEFAULT_NUMERIC_PRECISION)?
        .execute()?;
    editor.cancel_spectrum(&dialog.id);
    assert!(editor.finish_spectrum(cancelled, 0).is_err());
    let dialog = editor.open_spectrum(None)?;
    let stale = editor
        .prepare_spectrum(&dialog.id, settings(), DEFAULT_NUMERIC_PRECISION)?
        .execute()?;
    editor.example();
    assert!(editor.finish_spectrum(stale, 0).is_err());
    assert!(editor.analysis_status().pages.is_empty());
    Ok(())
}

#[test]
fn spectrum_views_use_known_tone_coefficients_and_band() -> Result<(), String> {
    let mut settings = settings();
    settings.minimum_frequency = "2k".into();
    settings.maximum_frequency = "4k".into();
    settings.diagrams = vec![
        Diagram::ComplexAmplitude,
        Diagram::Phase,
        Diagram::Energy,
        Diagram::Amplitude,
    ];
    let (options, band) = settings.sampling(DEFAULT_NUMERIC_PRECISION, false)?;
    let table = Table {
        columns: vec!["time".into(), "V(2)".into()],
        rows: (0..=128)
            .map(|index| {
                let t = f64::from(index) / 128_000.0;
                let y = 2.0 * (std::f64::consts::TAU * 3000.0 * t).cos();
                vec![t, y]
            })
            .collect(),
    };
    let result = build_result(&table, &["V(2)".into()], &settings, options, band, "test")?;
    assert_eq!(result.table.rows.len(), 3);
    let row = &result.table.rows[1];
    assert!((row[0] - 3000.0).abs() < 1e-8);
    assert!((row[1] - 1.0).abs() < 1e-10);
    assert!(row[2].abs() < 1e-10);
    let plots = result.plots.ok_or("Missing test plots")?;
    for (plot, expected) in plots.iter().zip([1.0, 0.0, 4.0, 2.0]) {
        let point = plot.curves[0].points[1].ok_or("Missing peak")?;
        assert!((point[1] - expected).abs() < 1e-9, "{}", plot.title);
    }

    settings.diagrams = vec![Diagram::Amplitude, Diagram::Energy];
    settings.scale = Scale::LinearDb;
    settings.reference_voltage = "0.5".into();
    let (options, band) = settings.sampling(DEFAULT_NUMERIC_PRECISION, false)?;
    let db = build_result(&table, &["V(2)".into()], &settings, options, band, "test")?;
    for (plot, expected_ratio) in db
        .plots
        .ok_or("Missing dB plots")?
        .iter()
        .zip([8.0_f64, 4.0])
    {
        let point = plot.curves[0].points[1].ok_or("Missing dB peak")?;
        assert!(20.0_f64.mul_add(-expected_ratio.log10(), point[1]).abs() < 1e-9);
    }

    settings.scale = Scale::Logarithmic;
    let logarithmic = build_result(&table, &["V(2)".into()], &settings, options, band, "test")?;
    assert!(
        logarithmic
            .plots
            .ok_or("Missing logarithmic plots")?
            .iter()
            .all(|plot| !plot.logarithmic && plot.logarithmic_y)
    );
    Ok(())
}

#[test]
fn display_readers_use_the_low_band_branch_and_nonpositive_db_fallback() -> Result<(), String> {
    let bin = SpectrumBin {
        order: 0,
        frequency: 0.0,
        real: -2.0,
        imaginary: 0.0,
        magnitude: 2.0,
        phase_radians: std::f64::consts::PI,
    };
    let power = Diagram::Energy
        .value(bin, 1000.0, Scale::Linear, 1.0)
        .ok_or("Missing power")?;
    assert!((power - 2.0).abs() < f64::EPSILON);
    for diagram in [Diagram::Real, Diagram::Imaginary] {
        let db = diagram
            .value(bin, 1000.0, Scale::LinearDb, 1.0)
            .ok_or("Missing dB reading")?;
        assert!((db + 100.0).abs() < f64::EPSILON);
    }
    Ok(())
}

#[test]
fn spectrum_uses_native_band_tolerance_without_changing_shared_bins() -> Result<(), String> {
    let source = transient_page("band-source");
    let table = Table {
        columns: source.table.columns,
        rows: source.table.rows,
    };
    let outputs = ["V(out)".into()];
    let mut draft = settings();
    draft.minimum_frequency = "0".into();
    draft.maximum_frequency.clear();
    let (options, band) = draft.sampling(DEFAULT_NUMERIC_PRECISION, false)?;
    let full = build_result(&table, &outputs, &draft, options, band, "test")?;
    assert_eq!(full.table.rows.len(), 64);
    assert!((full.table.rows[63][0] - 63_000.0).abs() < 1e-8);

    draft.minimum_frequency = "2450".into();
    for (maximum, end) in [("4000", 5), ("4000.002", 5), ("4000.02", 6)] {
        draft.maximum_frequency = maximum.into();
        let (options, band) = draft.sampling(DEFAULT_NUMERIC_PRECISION, false)?;
        let result = build_result(&table, &outputs, &draft, options, band, "test")?;
        assert_eq!(
            result.table.rows,
            full.table.rows[2..end],
            "upper bound {maximum}"
        );
    }

    // Applying a different precision shifts the boundary without a new FFT.
    let (options, mut band) = draft.sampling(DEFAULT_NUMERIC_PRECISION, false)?;
    let transform = options.transform_table(&table, "V(out)")?;
    band.precision = 4;
    assert_eq!(provider_band(&transform.bins, band, options), 2..5);
    band.precision = 6;
    assert_eq!(provider_band(&transform.bins, band, options), 2..6);
    Ok(())
}

#[test]
fn spectrum_uses_accepted_analysis_options_precision_in_the_editor() -> Result<(), String> {
    use crate::{AnalysisOptionsAction, AnalysisOptionsState};

    let mut analysis_options = AnalysisOptionsState::default();
    let mut editor = Editor::default();
    editor.result_pages.publish(transient_page("captured"))?;
    let mut run_spectrum = |precision| -> Result<_, String> {
        let dialog = editor.open_spectrum(Some(selected_curve("captured")))?;
        let settings = SpectrumSettings {
            minimum_frequency: "2450".into(),
            maximum_frequency: "4000.02".into(),
            samples: "128".into(),
            ..dialog.settings
        };
        let completed = editor
            .prepare_spectrum(&dialog.id, settings, precision)?
            .execute()?;
        editor
            .finish_spectrum(completed, 0)?
            .result
            .ok_or_else(|| "Missing Spectrum result".into())
    };
    let default = run_spectrum(analysis_options.numeric_precision())?;
    let info = analysis_options
        .handle(AnalysisOptionsAction::Open, false)?
        .info
        .ok_or("Missing Analysis Options dialog")?;
    assert!(
        analysis_options
            .handle(
                AnalysisOptionsAction::Accept {
                    session: info.session,
                    glitch: "0%".into(),
                    precision: Some(4),
                },
                false,
            )?
            .committed
    );
    let narrowed = run_spectrum(analysis_options.numeric_precision())?;
    assert_eq!(default.table.rows.len(), 4);
    assert_eq!(narrowed.table.rows.len(), 3);
    assert_eq!(narrowed.table.rows, default.table.rows[..3]);
    Ok(())
}

#[test]
fn spectrum_phase_starts_at_the_selected_band_and_unwraps_each_output() -> Result<(), String> {
    let table = Table {
        columns: vec!["time".into(), "V(early)".into(), "V(late)".into()],
        rows: (0..=128)
            .map(|index| {
                vec![
                    f64::from(index) / 128_000.0,
                    f64::from(u8::from(index == 32)),
                    f64::from(u8::from(index == 96)),
                ]
            })
            .collect(),
    };
    let outputs = ["V(early)".into(), "V(late)".into()];
    let mut draft = SpectrumSettings {
        minimum_frequency: "0".into(),
        maximum_frequency: "6k".into(),
        diagrams: vec![Diagram::Phase],
        ..settings()
    };
    let (options, band) = draft.sampling(DEFAULT_NUMERIC_PRECISION, false)?;
    let full = build_result(&table, &outputs, &draft, options, band, "test")?;
    draft.minimum_frequency = "3k".into();
    let (options, band) = draft.sampling(DEFAULT_NUMERIC_PRECISION, false)?;
    let narrow = build_result(&table, &outputs, &draft, options, band, "test")?;
    assert_eq!(narrow.table.rows, full.table.rows[3..]);

    for (run, orders, offset) in [(full, 0..=6, 0.0), (narrow, 3..=6, 4.0)] {
        let plots = run.plots.ok_or("Missing phase plot")?;
        let curves = &plots[0].curves;
        assert_eq!(curves.len(), 2);
        for (curve, slope) in curves.iter().zip([-90.0_f64, 90.0]) {
            assert_eq!(curve.points.len(), orders.clone().count());
            for (point, order) in curve.points.iter().zip(orders.clone()) {
                let [frequency, degrees] = point.ok_or("Missing phase point")?;
                let order = f64::from(order);
                assert!(1000.0_f64.mul_add(-order, frequency).abs() < 1e-8);
                assert!(slope.mul_add(-(order - offset), degrees).abs() < 1e-8);
            }
        }
    }
    Ok(())
}

#[test]
fn spectrum_complex_amplitude_matches_the_v16_manual_pulse_example() -> Result<(), String> {
    // DesignSoft v16 manual, PDF pages 417-420: unit pulse of width 1 ns.
    // Compare the sampled complex-amplitude diagram to the continuous pulse
    // integral. The residual is the error from sampling 16 points per pulse.
    let duration = 8e-9_f64;
    let pulse_width = 1e-9_f64;
    let table = Table {
        columns: vec!["time".into(), "V(pulse)".into()],
        rows: (0..=128)
            .map(|index| {
                let time = f64::from(index) * (duration / 128.0);
                let voltage = f64::from(u8::from((16..32).contains(&index)));
                vec![time, voltage]
            })
            .collect(),
    };
    let mut draft = SpectrumSettings {
        start_time: "0".into(),
        end_time: "8n".into(),
        minimum_frequency: "0".into(),
        maximum_frequency: "250meg".into(),
        samples: "128".into(),
        window: WindowFunction::Uniform,
        phase_correction: false,
        diagrams: vec![Diagram::ComplexAmplitude],
        ..SpectrumSettings::default()
    };
    for (mode, units, scale) in [
        (
            SpectrumMode::SpectralDensity,
            "Spectral density [V/Hz]",
            1.0,
        ),
        (SpectrumMode::Spectrum, "Amplitude [V]", duration.recip()),
    ] {
        draft.mode = mode;
        let (options, band) = draft.sampling(DEFAULT_NUMERIC_PRECISION, false)?;
        let run = build_result(&table, &["V(pulse)".into()], &draft, options, band, "test")?;
        let plots = run.plots.ok_or("Missing pulse plot")?;
        let plot = &plots[0];
        assert_eq!(plot.title, "Complex Amplitude");
        assert_eq!(plot.y_label, units);
        assert_eq!(plot.curves[0].points.len(), 3);
        for (index, point) in plot.curves[0].points.iter().enumerate() {
            let [frequency, amplitude] = point.ok_or("Missing pulse coefficient")?;
            let order = f64::from(u32::try_from(index).map_err(|error| error.to_string())?);
            assert!(frequency.mul_add(duration, -order).abs() < 1e-12);
            let angle = std::f64::consts::PI * (order / duration) * pulse_width;
            let sinc = if index == 0 { 1.0 } else { angle.sin() / angle };
            let expected = pulse_width * scale * sinc.abs();
            assert!((amplitude - expected).abs() < pulse_width * scale * 5e-4);
        }
    }
    Ok(())
}

#[test]
fn all_spectrum_views_follow_an_analytic_tone_in_both_modes_and_each_scale() -> Result<(), String> {
    let table = Table {
        columns: vec!["time".into(), "V(tone)".into()],
        rows: (0..=128)
            .map(|index| {
                let time = f64::from(index) / 128_000.0;
                let (sine, cosine) = (std::f64::consts::TAU * 3000.0 * time).sin_cos();
                vec![time, (-3.0_f64).mul_add(sine, 2.0 * cosine)]
            })
            .collect(),
    };
    let diagrams = [
        Diagram::ComplexAmplitude,
        Diagram::Phase,
        Diagram::Real,
        Diagram::Imaginary,
        Diagram::Energy,
        Diagram::Amplitude,
    ];
    let mut draft = SpectrumSettings {
        minimum_frequency: "2k".into(),
        maximum_frequency: "4k".into(),
        reference_voltage: "0.25".into(),
        diagrams: diagrams.to_vec(),
        ..settings()
    };
    let phase = 1.5_f64.atan().to_degrees();
    for (mode, normalization) in [
        (SpectrumMode::Spectrum, 1.0),
        (SpectrumMode::SpectralDensity, 1e-3),
    ] {
        draft.mode = mode;
        let real = normalization;
        let imaginary = 1.5 * normalization;
        let magnitude = 1.0_f64.hypot(1.5) * normalization;
        let linear = [
            magnitude,
            phase,
            real,
            imaginary,
            (2.0 * magnitude).powi(2),
            2.0 * magnitude,
        ];
        for scale in [Scale::Linear, Scale::Logarithmic, Scale::LinearDb] {
            draft.scale = scale;
            let (options, band) = draft.sampling(DEFAULT_NUMERIC_PRECISION, false)?;
            let run = build_result(&table, &["V(tone)".into()], &draft, options, band, "test")?;
            let plots = run.plots.ok_or("Missing tone plots")?;
            assert_eq!(plots.len(), diagrams.len());
            for ((plot, diagram), expected) in plots.iter().zip(diagrams).zip(linear) {
                assert_eq!(plot.title, diagram.title());
                assert_eq!(
                    plot.logarithmic_y,
                    scale == Scale::Logarithmic && diagram != Diagram::Phase
                );
                let expected = if scale == Scale::LinearDb && diagram != Diagram::Phase {
                    20.0 * (expected / 0.25).log10()
                } else {
                    expected
                };
                let [frequency, value] = plot.curves[0].points[1].ok_or("Missing spectral peak")?;
                assert!((frequency - 3000.0).abs() < 1e-8);
                assert!(
                    (value - expected).abs() < 1e-9,
                    "{mode:?} {scale:?} {diagram:?}"
                );
            }
        }
    }
    Ok(())
}
