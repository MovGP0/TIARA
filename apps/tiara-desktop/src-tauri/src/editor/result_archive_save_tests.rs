use std::fs;

use super::result_archive_tests::{diagrams, write_archive};
use super::*;
use crate::editor::output_path_tests::TestFile;
use crate::result_axis::AxisScale as PresentationScale;
use crate::{
    AxisPresentation, CurvePresentation, ResultPageAction, SeriesSettings, SeriesSource, Workspace,
};
use tiara_circuit::schematic_document::{Pin, Point};
use tiara_circuit::spice_netlist::{SpeakerChannel, SpeakerOutput, VoltageOutput};
use tiara_core::diagram_axis::AxisRange;
use tiara_core::fourier::CoefficientFormat;
use tiara_simulation::analysis_request::{
    AcDiagram, AcTransferSettings, DcTransferSettings, Spacing, SweepSettings, TransientSettings,
};
use tiara_simulation::noise::{NoiseDiagram, NoiseSettings};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[path = "result_archive_layout_tests.rs"]
mod layout;

#[test]
fn digital_timing_opens_the_saved_time_with_default_checkbox_and_help() -> TestResult {
    let mut editor = Editor::default();
    let library = crate::ComponentLibrary::at(None);
    assert_eq!(editor.digital_timing_form().end_time_text, "1m");
    editor.prepare_digital_timing(&library, "0.002", true)?;
    let form = editor.digital_timing_form();
    assert_eq!(form.end_time_text, "2m");
    assert_eq!(form.help_context(), 0x454);
    assert!(!form.ideal_components());
    assert!(form.committed().ideal_components);
    Ok(())
}

#[test]
fn digital_timing_forwards_only_the_first_error_and_vetoes_one_close() {
    use tiara_core::digital_timing_dialog::{Message, ModalResult, ValidationError};
    let editor = Editor::default();
    let mut form = editor.digital_timing_form();
    let original = form.committed();
    form.update(Message::EndTimeEditorError("First editor error".into()));
    form.update(Message::EndTimeEditorError("Second editor error".into()));
    form.update(Message::EndTimeChanged("5m".into()));
    form.update(Message::IdealComponentsToggled(true));
    form.update(Message::Accept);
    assert_eq!(
        form.first_error(),
        Some(&ValidationError::Editor("First editor error".into()))
    );
    assert_eq!(form.committed(), original);
    assert!(!form.query_close());
    assert!(form.modal_result().is_none());
    assert!(form.first_error().is_none());
    form.update(Message::Cancel);
    assert!(form.query_close());
    assert_eq!(form.modal_result(), Some(ModalResult::Cancel));
    assert_eq!(form.committed(), original);
}

#[test]
fn digital_timing_rejects_bad_end_times_before_publication() {
    let mut editor = Editor::default();
    let library = crate::ComponentLibrary::at(None);
    editor.prepare_digital_timing(&library, "3m", true).unwrap();
    let initial = editor.digital_timing_form().committed();
    assert_eq!(initial.end_time_seconds.to_bits(), 0.003_f64.to_bits());
    assert!(initial.ideal_components);
    for (time, message) in [
        ("0", "greater than zero"),
        ("-1m", "greater than zero"),
        ("invalid", "valid end time"),
        ("1e51", "valid end time"),
    ] {
        let error = editor
            .prepare_digital_timing(&library, time, false)
            .err()
            .unwrap();
        assert!(error.contains(message));
        assert_eq!(editor.digital_timing_form().committed(), initial);
    }
    editor
        .prepare_digital_timing(&library, "1u", false)
        .unwrap();
    let accepted = editor.digital_timing_form().committed();
    assert_eq!(accepted.end_time_seconds.to_bits(), 1e-6_f64.to_bits());
    assert!(!accepted.ideal_components);
    assert!(editor.analysis_status().result.is_none());
}

#[test]
fn digital_timing_half_adder_publishes_exact_independent_lanes() -> TestResult {
    let library = crate::ComponentLibrary::at(None);
    let mut workspace = Workspace::default();
    let editor = workspace.active_mut();
    *editor = crate::editor::digital::tests::fixture_editor();
    editor.open(&Path::new(env!("TIARA_TEST_FIXTURES")).join("digital/adder.tsc"))?;
    let (owner, pages) = editor
        .prepare_digital_timing(&library, "1m", false)?
        .execute()?;
    let run = editor
        .finish_result_archive(&owner, pages)?
        .result
        .ok_or("Missing timing result")?;
    let archive = run.archive.as_ref().ok_or("Missing waveform")?;
    assert!(archive.path.is_none());
    assert_eq!(archive.plots.len(), 1);
    let lanes = archive.plots[0].digital.as_ref().ok_or("Missing lanes")?;
    assert_eq!(
        lanes
            .iter()
            .map(|lane| lane.name.as_str())
            .collect::<Vec<_>>(),
        ["Input_A", "Input_B", "Sum", "Carry"]
    );
    assert_eq!(lanes[2].events.len(), 4);
    assert_eq!(lanes[3].events.len(), 3);
    assert_eq!(lanes[2].events[1].value, "1");
    assert!((lanes[2].events[1].time - (200e-6 + 42e-9)).abs() < 1e-15);
    assert!((lanes[3].events[2].time - (600e-6 + 19e-9)).abs() < 1e-15);
    let previous = shown_x(&run, 0)?;
    assert_eq!(previous.upper.to_bits(), 0.001_f64.to_bits());
    let mut range = previous.clone();
    range.lower = 0.000_1;
    range.upper = 0.000_5;
    editor.stage_result_archive_axis(&run.id, 0, ArchiveAxis::X, &previous, range.clone())?;
    let pending = editor.prepare_result_archive_save(&run.id)?;
    assert!(pending.path().is_none());
    let file = TestFile::new("tdr");
    workspace.finish_result_archive_save(&pending, &file.0)?;
    let next = workspace
        .active_mut()
        .prepare_result_archive_save(&run.id)?;
    assert_eq!(next.path(), Some(file.0.as_path()));
    let saved = open(&mut Workspace::default(), &file.0)?
        .result
        .ok_or("Missing reopened diagram")?;
    let view = shown_x(&saved, 0)?;
    assert_eq!(view.lower.to_bits(), range.lower.to_bits());
    assert_eq!(view.upper.to_bits(), range.upper.to_bits());
    let plots = saved
        .archive
        .as_ref()
        .ok_or("Missing archived timing data")?;
    let reopened = plots.plots[0]
        .digital
        .as_ref()
        .ok_or("Missing reopened digital lanes")?;
    // Narrowing the visible range must not discard the final transitions.
    assert_eq!(reopened.len(), lanes.len());
    for (before, after) in lanes.iter().zip(reopened) {
        assert_eq!(before.name, after.name);
        assert_eq!(before.events, after.events);
    }
    Ok(())
}

fn solve_computed(
    workspace: &mut Workspace,
    request: crate::AnalysisRequest,
) -> Result<AnalysisRun, String> {
    let editor = workspace.active_mut();
    let prepared = editor.prepare_analysis(request)?;
    let run = prepared
        .execute_with_fallback(|_, why| Err(format!("Unexpected simulator fallback: {why}")))?;
    editor.finish_analysis(&prepared, run)
}

fn computed_axis(title: &str, [lower, upper]: [f64; 2], logarithmic: bool) -> AxisPresentation {
    let font = AxisFont {
        family: "Arial".into(),
        size_points: 10,
        bold: true,
        italic: false,
        underline: false,
        strikeout: false,
        color: Some("#123456".into()),
    };
    AxisPresentation {
        lower,
        upper,
        title: title.into(),
        divisions: 4,
        precision: 3,
        number_format: AxisNumberFormat::General,
        divide_by_factor: 1.0,
        scale: if logarithmic {
            PresentationScale::Logarithmic
        } else {
            PresentationScale::Linear
        },
        axis_font: font.clone(),
        number_font: font,
        manual_scale: true,
    }
}

fn computed_curve(name: &str) -> CurvePresentation {
    CurvePresentation {
        title: name.into(),
        color: Some("#237403".into()),
        line_width: 2,
        line_style: PenStyle::Dash,
        visible: true,
        range_offset: None,
        selected_channels: vec![],
        bus: None,
        markers: None,
        shift: None,
    }
}

fn computed_table_plot(run: &AnalysisRun) -> crate::ComputedArchivePlot {
    let time = run.domain == "time";
    let extent = if time { [0.0, 1e-6] } else { [0.0, 4.0] };
    crate::ComputedArchivePlot {
        drawings: vec![],
        view: crate::ArchiveView::default(),
        text: vec![],
        rows: vec![],
        x: computed_axis(&run.table.columns[0], extent, false),
        y: computed_axis("Response", [-1.0, 10.0], false),
        unzoomed_x: extent,
        unzoomed_y: [-1.0, 10.0],
        curves: run.table.columns[1..]
            .iter()
            .map(|name| computed_curve(name))
            .collect(),
    }
}

fn publish_periodic_waveform(workspace: &mut Workspace) -> Result<(), String> {
    workspace.active_mut().result_pages.publish(AnalysisRun {
        id: "series-source".into(),
        curve_groups: Vec::new(),
        output_groups: Vec::new(),
        processing: crate::editor::post_processor::Page::default(),
        sample_revision: None,
        speaker_audio: None,
        fourier_series: None,
        phasor_diagram: None,
        noise: None,
        nodal: crate::editor::analysis::NodalSamples::default(),
        curve_width: 0,
        title: "Periodic waveform".into(),
        engine: "Sampled waveform",
        summary: "One period at 1 kHz".into(),
        domain: "time",
        table: RunTable {
            columns: vec!["time".into(), "V(test)".into()],
            rows: (0..=128)
                .map(|index| {
                    let period = f64::from(index) / 128.0;
                    let (sine, cosine) = (std::f64::consts::TAU * period).sin_cos();
                    let voltage = 3.0_f64.mul_add(sine, 4.0_f64.mul_add(cosine, 3.0));
                    vec![period / 1000.0, voltage]
                })
                .collect(),
        },
        plots: None,
        archive: None,
    })
}

fn compute_series(
    workspace: &mut Workspace,
    format: CoefficientFormat,
) -> Result<AnalysisRun, String> {
    let editor = workspace.active_mut();
    let dialog = editor.open_series(Some(SeriesSource {
        page_id: "series-source".into(),
        curve: 0,
    }))?;
    let request = SeriesSettings {
        base_frequency: "1k".into(),
        start_time: "0".into(),
        harmonics: "3".into(),
        output: "V(test)".into(),
        format,
        ..SeriesSettings::default()
    };
    let job = editor.prepare_series(&dialog.id, request)?;
    let calculation = editor.accept_series(job.execute()?, |_| Ok(()))?;
    editor.draw_series(&dialog.id, &calculation.id, 2)
}

fn check_series_provider(provider: &Object<'_>) -> TestResult {
    let tdr::AnalogSamples::Fourier(samples) = provider.analog_trace(0)?.samples else {
        return Err("Missing raw Fourier samples".into());
    };
    assert_eq!(
        samples
            .bins
            .iter()
            .map(|bin| bin.coordinate)
            .collect::<Vec<_>>(),
        [0.0, 1.0, 2.0, 3.0]
    );
    assert!((samples.bins[1].magnitude - 2.5).abs() < 1e-10);
    Ok(())
}

fn series_drawings(
    run: &AnalysisRun,
    settings: crate::ArchiveView,
) -> Result<Vec<crate::ComputedArchivePlot>, Box<dyn std::error::Error>> {
    let plots = run.plots.as_ref().ok_or("Missing computed Series plots")?;
    let x_label = &run
        .fourier_series
        .as_ref()
        .ok_or("Missing Series metadata")?
        .x_label;
    let mut presentation: Vec<_> = plots
        .iter()
        .map(|plot| crate::ComputedArchivePlot {
            drawings: vec![],
            view: settings,
            text: vec![],
            rows: vec![],
            x: computed_axis(x_label, [0.5, 3.0], false),
            y: computed_axis(&plot.y_label, [-60.0, 60.0], false),
            unzoomed_x: [0.0, 3.0],
            unzoomed_y: [-90.0, 90.0],
            curves: vec![computed_curve("V(test)")],
        })
        .collect();
    presentation[1].curves[0].visible = false;
    presentation[1]
        .drawings
        .push(serde_json::from_value(serde_json::json!({
            "kind":"circle","anchor":0,"points":[[1.,2.],[2.,4.]],"pixels":[[78,200],[500,100]],
            "pen":{"lineWidth":3,"lineStyle":"dash","color":"#220044"}
        }))?);
    Ok(presentation)
}

#[test]
fn computed_fourier_series_reopens_every_native_representation() -> TestResult {
    use CoefficientFormat as Format;
    use std::f64::consts::SQRT_2;
    use tdr::FourierView as View;
    let phase = (-0.75_f64).atan().to_degrees();
    let formats = [
        (
            Format::CosinePhase,
            [View::AMPLITUDE, View::PHASE],
            [5.0, phase],
        ),
        (
            Format::ComplexPhase,
            [View::COMPLEX_AMPLITUDE, View::PHASE],
            [2.5, phase],
        ),
        (Format::SineCosine, [View::COSINE, View::SINE], [4.0, 3.0]),
        (
            Format::RmsPhase,
            [View::RMS_AMPLITUDE, View::PHASE],
            [2.5 * SQRT_2, phase],
        ),
        (
            Format::EffectiveComponents,
            [View::EFFECTIVE_COSINE, View::EFFECTIVE_SINE],
            [2.0 * SQRT_2, 1.5 * SQRT_2],
        ),
    ];
    let mut workspace = Workspace::default();
    publish_periodic_waveform(&mut workspace)?;
    for (format, views, values) in formats {
        let run = compute_series(&mut workspace, format)?;
        assert!((run.table.rows[1][1] - 1000.0).abs() < 1e-10);
        let x_label = &run
            .fourier_series
            .as_ref()
            .ok_or("Missing Series metadata")?
            .x_label;
        assert!(x_label.starts_with("Base frequency") && x_label.ends_with("kHz"));
        let plots = run.plots.as_ref().ok_or("Missing computed Series plots")?;
        let settings = crate::ArchiveView {
            show_axes: true,
            show_grid: false,
            adjust: [true, false],
        };
        let presentation = series_drawings(&run, settings)?;
        let prepared =
            workspace
                .active_mut()
                .prepare_computed_archive_save(&run.id, None, presentation)?;
        let file = TestFile::new("tdr");
        workspace.finish_computed_archive_save(prepared.encode()?, &file.0)?;
        let bytes = fs::read(&file.0)?;
        let native = tdr::decode(&bytes)?;
        let pages = native.chart_pages()?;
        let groups = &pages[0].coordinates;
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].curves[0].source, groups[1].curves[0].source);
        assert_eq!(
            native.chart_figures()?[0].drawing.curve,
            Some(groups[1].curves[0].id)
        );
        check_series_provider(&native.objects[0])?;
        let archive = open(&mut Workspace::default(), &file.0)?
            .result
            .and_then(|run| run.archive)
            .ok_or("Missing reopened Fourier Series")?;
        assert_eq!(archive.plots.len(), 2);
        for (index, ((plot, view), value)) in
            archive.plots.iter().zip(views).zip(values).enumerate()
        {
            assert!(plot.harmonic_stems);
            assert_eq!(plot.saved_view, settings);
            assert_eq!(plot.saved_hidden.contains(&0), index == 1);
            assert_eq!(groups[index].mode, tdr::CoordinateMode::HarmonicStems);
            assert_eq!(groups[index].curves[0].view, CurveView::Fourier(view));
            assert_eq!(plot.title, plots[index].title);
            assert_eq!(&plot.axes.x_label, x_label);
            assert_eq!(plot.axes.x_range, Some([0.5, 3.0]));
            assert_eq!(plot.axes.y_label, plots[index].y_label);
            let curve = &plot.curves[0];
            assert_eq!(curve.pen.color.as_deref(), Some("#237403"));
            assert_eq!(curve.data.points, plots[index].curves[0].points);
            let [order, actual] = curve.data.points[1].ok_or("Missing fundamental")?;
            assert_eq!(order.to_bits(), 1.0_f64.to_bits());
            assert!(
                (actual - value).abs() < 1e-10,
                "{format:?}: {actual} instead of {value}"
            );
        }
    }
    Ok(())
}

#[test]
fn native_noise_ammeter_archive_reopens_in_amperes_per_root_hertz() -> TestResult {
    mod fixture {
        include!(concat!(env!("TIARA_TEST_FIXTURES"), "/meters/symbols.rs"));
    }
    let mut workspace = Workspace::default();
    let editor = workspace.active_mut();
    editor.symbols = fixture::symbols();
    let source = std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("meters/divider.tsc");
    editor.open(&source)?;
    let prepared = editor.prepare_analysis(crate::AnalysisRequest::Noise {
        settings: NoiseSettings {
            start_frequency: "20".into(),
            end_frequency: "200".into(),
            points: "2".into(),
            ..NoiseSettings::default()
        },
    })?;
    let pages = prepared.execute_pages()?;
    let run = editor
        .finish_analysis_pages(&prepared, pages)?
        .ok_or("Missing ammeter output")?;
    let plot = &run.plots.as_ref().ok_or("Missing ammeter plot")?[0];
    let presentation = crate::ComputedArchivePlot {
        drawings: vec![],
        view: crate::ArchiveView::default(),
        text: vec![],
        rows: vec![],
        x: computed_axis(&plot.x_label, [20.0, 200.0], true),
        y: computed_axis(&plot.y_label, [0.0, 1e-12], false),
        unzoomed_x: [20.0, 200.0],
        unzoomed_y: [0.0, 1e-12],
        curves: vec![computed_curve("I2")],
    };
    let save = editor.prepare_computed_archive_save(&run.id, None, vec![presentation])?;
    let file = TestFile::new("tdr");
    workspace.finish_computed_archive_save(save.encode()?, &file.0)?;
    let archive = open(&mut Workspace::default(), &file.0)?
        .result
        .and_then(|run| run.archive)
        .ok_or("Missing reopened ammeter plot")?;
    assert_eq!(archive.plots[0].axes.y_label, "Output noise [A/√Hz]");
    let expected = (4.0_f64 * 1.380_649e-23 * 300.15 / 30_000.0).sqrt();
    let sample = archive.plots[0].curves[0].data.points[0].ok_or("Missing ammeter sample")?;
    assert!((sample[1] / expected - 1.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn computed_noise_views_save_and_open_with_both_output_channels() -> TestResult {
    let mut workspace = Workspace::default();
    let editor = workspace.active_mut();
    editor.example();
    for point in [Point::new(44, 12), Point::new(12, 12)] {
        editor
            .sheet
            .place_pinned("Output", point, vec![Pin::new("1", Point::new(0, 0))]);
    }
    let diagrams = [
        NoiseDiagram::Output,
        NoiseDiagram::Input,
        NoiseDiagram::Total,
        NoiseDiagram::SignalToNoise,
    ];
    let prepared = editor.prepare_analysis(crate::AnalysisRequest::Noise {
        settings: NoiseSettings {
            start_frequency: "20".into(),
            end_frequency: "200".into(),
            points: "2".into(),
            signal_amplitude: "2m".into(),
            diagrams: diagrams.to_vec(),
        },
    })?;
    let pages = prepared.execute_pages()?;
    assert_eq!(pages.len(), diagrams.len());
    editor.finish_analysis_pages(&prepared, pages.clone())?;
    let output_density = (4.0_f64 * 1.380_649e-23 * 300.15 * 500.0).sqrt();
    let integrated = output_density * 180.0_f64.sqrt();
    let expected = [
        output_density,
        2.0 * output_density,
        integrated,
        20.0 * (0.002 / integrated).log10(),
    ];
    let file = TestFile::new("tdr");
    for ((run, diagram), (code, value)) in
        pages.iter().zip(diagrams).zip((0x0c..=0x0f).zip(expected))
    {
        let plot = &run.plots.as_ref().ok_or("Missing computed noise plot")?[0];
        assert_eq!(plot.curves.len(), 2);
        let names = ["Divider", "Source"];
        let limits = [0.0, 120.0];
        let presentation = crate::ComputedArchivePlot {
            drawings: vec![],
            view: crate::ArchiveView::default(),
            text: vec![],
            rows: vec![],
            x: computed_axis(&plot.x_label, [20.0, 200.0], true),
            y: AxisPresentation {
                manual_scale: false,
                ..computed_axis(&plot.y_label, limits, false)
            },
            unzoomed_x: [20.0, 200.0],
            unzoomed_y: limits,
            curves: names.into_iter().map(computed_curve).collect(),
        };
        let save = workspace.active_mut().prepare_computed_archive_save(
            &run.id,
            None,
            vec![presentation],
        )?;
        workspace.finish_computed_archive_save(save.encode()?, &file.0)?;

        check_noise_archive_layout(&fs::read(&file.0)?, diagram, code)?;
        let reopened = open(&mut Workspace::default(), &file.0)?
            .result
            .ok_or("Missing reopened Noise page")?;
        assert_eq!(reopened.title, run.title);
        let archive = reopened.archive.ok_or("Missing reopened Noise plot")?;
        let reopened = &archive.plots[0];
        assert!(reopened.axes.logarithmic);
        assert_eq!(reopened.axes.x_label, plot.x_label);
        assert_eq!(reopened.axes.y_label, plot.y_label);
        assert_eq!(reopened.axes.x_range, Some([20.0, 200.0]));
        let y_limits = if diagram == NoiseDiagram::SignalToNoise {
            [-100.0, 120.0]
        } else {
            limits
        };
        assert_eq!(reopened.axes.y_range, Some(y_limits));
        for ((saved, computed), name) in reopened.curves.iter().zip(&plot.curves).zip(names) {
            assert_eq!(saved.data.name, name);
            check_noise_display(&saved.data.points, &computed.points, diagram)?;
            assert_eq!(saved.pen.color.as_deref(), Some("#237403"));
        }
        assert!(
            (reopened.curves[0].data.points[2].ok_or("Missing divider sample")?[1] / value - 1.0)
                .abs()
                < 1e-10
        );
        let source_reference: f64 = if diagram == NoiseDiagram::SignalToNoise {
            -100.0
        } else {
            0.0
        };
        let source = reopened.curves[1].data.points[2].ok_or("Missing source sample")?;
        assert_eq!(source[1].to_bits(), source_reference.to_bits());
    }
    Ok(())
}

fn check_noise_display(
    native: &[Option<[f64; 2]>],
    physical: &[Option<[f64; 2]>],
    diagram: NoiseDiagram,
) -> TestResult {
    assert_eq!(native.len(), physical.len());
    for (saved, computed) in native.iter().zip(physical) {
        if diagram == NoiseDiagram::SignalToNoise && computed.is_none() {
            assert_eq!(
                saved.ok_or("Missing TDR limit")?[1].to_bits(),
                (-100.0_f64).to_bits()
            );
        } else {
            assert_eq!(saved, computed);
        }
    }
    Ok(())
}

fn check_noise_archive_layout(bytes: &[u8], diagram: NoiseDiagram, code: u8) -> TestResult {
    let native = tdr::decode(bytes)?;
    assert_eq!(native.objects[0].records[1].payload[12], 7);
    let published = native.chart_pages()?;
    let group = &published[0].coordinates[0];
    assert_eq!(group.curves.len(), 2);
    assert!(
        group
            .curves
            .iter()
            .all(|curve| curve.view == CurveView::Noise(diagram))
    );
    assert_eq!(
        group.axes[1].decibels,
        diagram == NoiseDiagram::SignalToNoise
    );
    assert_eq!(
        native
            .objects
            .iter()
            .filter(|object| object.records[0].tag == 0x0404)
            .map(|object| object.records[0].payload[46])
            .collect::<Vec<_>>(),
        [code, code]
    );
    Ok(())
}

#[test]
fn separated_dc_rows_keep_grid_order_native_samples_and_independent_axes() -> TestResult {
    let mut workspace = Workspace::default();
    workspace.active_mut().example();
    let run = solve_computed(
        &mut workspace,
        crate::AnalysisRequest::DcTransfer {
            settings: DcTransferSettings {
                main: SweepSettings {
                    input: "V1".into(),
                    start: "0".into(),
                    end: "4".into(),
                    points: "5".into(),
                    sweep_type: Spacing::Linear,
                },
                ..DcTransferSettings::default()
            },
        },
    )?;
    let mut plot = computed_table_plot(&run);
    plot.text.push(anchored_label(0, 1));
    let rest = (1..plot.curves.len()).collect::<Vec<_>>();
    assert!(!rest.is_empty());
    let row = |indexes: &[usize], label: &str, high: f64| {
        serde_json::json!({
            "indexes": indexes,
            "x": computed_axis("Input", [1.0, 3.0], false),
            "y": computed_axis(label, [0.0, high], false),
            "unzoomedX": [0.0, 4.0], "unzoomedY": [-1.0, high]
        })
    };
    for invalid in [vec![0], vec![], vec![plot.curves.len()]] {
        let mut bad = computed_table_plot(&run);
        bad.rows = serde_json::from_value(serde_json::json!([
            row(&[0], "First", 1.0),
            row(&invalid, "Invalid", 2.0)
        ]))?;
        assert!(
            workspace
                .active_mut()
                .prepare_computed_archive_save(&run.id, None, vec![bad])?
                .encode()
                .is_err()
        );
    }
    plot.rows = serde_json::from_value(serde_json::json!([
        row(&rest, "Top", 3.0),
        row(&[0], "Bottom", 6.0)
    ]))?;
    let prepared =
        workspace
            .active_mut()
            .prepare_computed_archive_save(&run.id, None, vec![plot])?;
    let file = TestFile::new("tdr");
    workspace.finish_computed_archive_save(prepared.encode()?, &file.0)?;
    let bytes = fs::read(&file.0)?;
    let native = tdr::decode(&bytes)?;
    let pages = native.chart_pages()?;
    let group = &pages[0].coordinates[0];
    assert_eq!(group.axes.len(), 4);
    assert_eq!(group.axes[0].saved_range, AxisRange::new(0.0, 4.0));
    assert_eq!(group.curves[0].y_axis, group.axes[3].id);
    assert_eq!(group.curves[1].y_axis, group.axes[1].id);
    let mut reader = Workspace::default();
    let reopened = open(&mut reader, &file.0)?
        .result
        .ok_or("Missing diagram")?;
    let archive = reopened.archive.ok_or("Missing archive")?;
    assert_eq!(archive.plots.len(), 1);
    let diagram = &archive.plots[0];
    assert_eq!(diagram.saved_rows[0].indexes, rest);
    assert_eq!(diagram.saved_rows[1].indexes, [0]);
    assert_eq!(diagram.saved_rows[0].axes.y_label, "Top");
    assert_eq!(diagram.saved_rows[1].axes.y_range, Some([0.0, 6.0]));
    assert_eq!(diagram.saved_rows[1].axes.x_range, Some([1.0, 3.0]));
    for (i, curve) in diagram.curves.iter().enumerate() {
        assert_eq!(curve.data.name, run.table.columns[i + 1]);
        assert_eq!(
            curve.data.points,
            run.table
                .rows
                .iter()
                .map(|sample| Some([sample[0], sample[i + 1]]))
                .collect::<Vec<_>>()
        );
    }
    assert_eq!(diagram.saved_text[0].row, 1);
    check_row_pointer(&mut reader, &reopened.id, diagram.saved_text[0].id)?;
    check_saved_row_edit(&mut reader, &reopened.id)?;
    check_layout_save(&mut reader, &reopened.id, &rest)
}

fn check_layout_save(reader: &mut Workspace, id: &str, rest: &[usize]) -> TestResult {
    let output = TestFile::new("tdr");
    let row = |indexes: &[usize], label: &str| {
        serde_json::json!({
            "indexes": indexes,
            "x": computed_axis("Input", [1.0, 3.0], false),
            "y": computed_axis(label, [0.0, 6.0], false),
            "unzoomedX": [0.0, 4.0], "unzoomedY": [-1.0, 6.0]
        })
    };
    let layout = |rows: Vec<serde_json::Value>| {
        serde_json::from_value::<Vec<ArchiveLayout>>(serde_json::json!([{"plot":0, "rows":rows}]))
    };
    let stale = reader.active_mut().prepare_result_archive_save(id)?;
    let all = (0..=rest.len()).collect::<Vec<_>>();
    reader
        .active_mut()
        .stage_result_archive_layout(id, layout(vec![row(&all, "Collected")])?)?;
    assert!(
        reader
            .finish_result_archive_save(&stale, &output.0)
            .is_err()
    );
    let save = reader.active_mut().prepare_result_archive_save(id)?;
    for bad in [vec![0], vec![], vec![rest.len() + 1]] {
        let invalid = layout(vec![row(&[0], "First"), row(&bad, "Invalid")])?;
        assert!(
            reader
                .active_mut()
                .stage_result_archive_layout(id, invalid)
                .is_err()
        );
    }
    reader.finish_result_archive_save(&save, &output.0)?;
    let mut copy = Workspace::default();
    let reopened = open(&mut copy, &output.0)?.result.ok_or("Missing page")?;
    let collected = reopened.archive.ok_or("Missing saved archive")?;
    assert!(collected.plots[0].saved_rows.is_empty());
    assert_eq!(collected.plots[0].saved_text[0].row, 0);
    let split = layout(vec![row(rest, "Top"), row(&[0], "Updated bottom")])?;
    copy.active_mut()
        .stage_result_archive_layout(&reopened.id, split)?;
    let save = copy
        .active_mut()
        .prepare_result_archive_save(&reopened.id)?;
    copy.finish_result_archive_save(&save, &output.0)?;
    let result = open(&mut Workspace::default(), &output.0)?
        .result
        .ok_or("Missing page")?;
    let split = result.archive.ok_or("Missing separated diagram")?;
    let diagram = &split.plots[0];
    assert_eq!(diagram.saved_rows[0].indexes, rest);
    assert_eq!(diagram.saved_rows[1].indexes, [0]);
    assert_eq!(diagram.saved_rows[1].axes.y_label, "Updated bottom");
    assert_eq!(diagram.saved_text[0].row, 1);
    let native = tdr::decode(&split.bytes)?;
    let labels = native.chart_text()?;
    assert_eq!(labels[0].curve, Some(diagram.curves[0].native_curve));
    assert_eq!(
        labels[0].point_to.map(f64::to_bits),
        [2f64, 3.].map(f64::to_bits)
    );
    for (before, after) in collected.plots[0].curves.iter().zip(&diagram.curves) {
        assert_eq!(before.data.points, after.data.points);
        assert_eq!(before.native_curve, after.native_curve);
    }
    Ok(())
}

fn check_saved_row_edit(reader: &mut Workspace, id: &str) -> TestResult {
    let previous = computed_axis("Bottom", [0.0, 6.0], false);
    let mut edited = previous.clone();
    edited.title = "Updated bottom".into();
    reader.active_mut().stage_result_archive_axis(
        id,
        0,
        ArchiveAxis::RowY(1),
        &previous,
        edited,
    )?;
    let draft = reader
        .active_mut()
        .analysis_status()
        .result
        .ok_or("Missing edited diagram")?
        .archive
        .ok_or("Missing draft")?;
    let edited = tdr::decode(&draft.draft)?;
    let axes = &edited.chart_pages()?[0].coordinates[0].axes;
    assert_eq!(axis_label(&axes[1]), "Top");
    assert_eq!(axis_label(&axes[3]), "Updated bottom");
    Ok(())
}

fn transfer_requests() -> [crate::AnalysisRequest; 3] {
    [
        crate::AnalysisRequest::Transient {
            settings: TransientSettings::default(),
        },
        crate::AnalysisRequest::Transient {
            settings: TransientSettings {
                draw_excitation: false,
                ..TransientSettings::default()
            },
        },
        crate::AnalysisRequest::DcTransfer {
            settings: DcTransferSettings {
                main: SweepSettings {
                    input: "V1".into(),
                    start: "0".into(),
                    end: "4".into(),
                    points: "5".into(),
                    sweep_type: Spacing::Linear,
                },
                ..DcTransferSettings::default()
            },
        },
    ]
}

#[test]
fn computed_transient_and_dc_save_round_trip_through_tauri() -> TestResult {
    let mut workspace = Workspace::default();
    let editor = workspace.active_mut();
    editor.example();
    let source = editor.sheet.part_called("V1").ok_or("Missing source")?;
    editor.sheet.set_value(source, "PWL(0 0 0.5u 10 1u 0)");
    for (index, request) in transfer_requests().into_iter().enumerate() {
        let run = solve_computed(&mut workspace, request)?;
        workspace
            .active_mut()
            .change_result_page(ResultPageAction::Rename {
                name: format!("Computed transfer {index}"),
            })?;
        let mut plot = computed_table_plot(&run);
        plot.curves[0].title = "Saved output".into();
        let markers = Markers {
            marker: 2,
            count: 11,
            size: 9,
        };
        plot.curves[0].markers = Some(markers);
        plot.curves[0].shift = Some(0.25);
        plot.text.push(free_label("ΔV"));
        let range = plot.unzoomed_x;
        let prepared =
            workspace
                .active_mut()
                .prepare_computed_archive_save(&run.id, None, vec![plot])?;
        assert!(prepared.path().is_none());
        let destination = TestFile::new("tdr");
        let result = workspace.finish_computed_archive_save(prepared.encode()?, &destination.0)?;
        let still_computed = result.result.ok_or("Missing computed page")?;
        assert_eq!(still_computed.id, run.id);
        assert!(still_computed.archive.is_none());
        assert_eq!(still_computed.table.rows, run.table.rows);
        let next_save = workspace.active_mut().prepare_computed_archive_save(
            &run.id,
            None,
            vec![computed_table_plot(&run)],
        )?;
        assert_eq!(next_save.path(), Some(destination.0.as_path()));
        let reopened = open(&mut Workspace::default(), &destination.0)?
            .result
            .ok_or("Missing reopened page")?;
        assert_eq!(reopened.title, format!("Computed transfer {index}"));
        let archive = reopened.archive.ok_or("Missing reopened archive")?;
        let plot = &archive.plots[0];
        assert_eq!(plot.axes.x_range, Some(range));
        assert_eq!(plot.curves[0].data.name, "Saved output");
        assert_eq!(plot.curves[0].markers, Some(markers));
        assert_eq!(plot.saved_text.len(), 1);
        let labels = tdr::decode(&archive.bytes)?.chart_text()?;
        assert_eq!(labels[0].lines[0].text, "ΔV");
        assert_eq!(labels[0].page, Some(archive.native_page));
        assert_eq!(
            plot.curves[0].data.points,
            run.table
                .rows
                .iter()
                .map(|row| Some([row[0], row[1]]))
                .collect::<Vec<_>>()
        );
        assert_eq!(plot.curves[0].pen.color.as_deref(), Some("#237403"));
        let excitation = plot
            .curves
            .iter()
            .find(|curve| curve.data.name == "Excitation V(V1)");
        if index == 0 {
            let curve = excitation.ok_or("Missing saved excitation")?;
            assert_eq!(curve.data.points.len(), run.table.rows.len());
            for entry in &curve.data.points {
                let point = entry.ok_or("Missing saved excitation sample")?;
                let expected = 10.0 * (1.0 - (point[0] / 0.5e-6 - 1.0).abs());
                assert!((point[1] - expected).abs() < 1e-10);
            }
        } else {
            assert!(excitation.is_none());
        }
    }
    Ok(())
}

#[test]
fn computed_speaker_result_can_play_and_export_after_reopening_tdr() -> TestResult {
    let mut workspace = Workspace::default();
    publish_periodic_waveform(&mut workspace)?;
    let mut run = workspace
        .active()
        .analysis_status()
        .result
        .ok_or("Missing source waveform")?;
    let step = 44_100.0_f64.recip();
    run.table.columns = ["time", "V(out)", "SP1", "SP2"].map(str::to_owned).to_vec();
    run.table.rows = vec![
        vec![0.0, 0.75, 0.25, -0.5],
        vec![step, 0.75, 0.25, -0.5],
        vec![step * 2.0, 0.75, 0.25, -0.5],
    ];
    let speakers = [
        ("SP1", SpeakerChannel::Left),
        ("SP2", SpeakerChannel::Right),
    ]
    .map(|(name, channel)| SpeakerOutput {
        channel,
        voltage: VoltageOutput {
            name: name.into(),
            node: "1".into(),
            reference: "0".into(),
        },
    });
    run.speaker_audio = Some(crate::editor::result_audio::SpeakerAudio::transient(
        2, &speakers,
    ));
    workspace.active_mut().result_pages.replace(run.clone())?;
    let options = computed_table_plot(&run);
    let archive = TestFile::new("tdr");
    let prepared =
        workspace
            .active()
            .prepare_computed_archive_save(&run.id, None, vec![options])?;
    workspace.finish_computed_archive_save(prepared.encode()?, &archive.0)?;

    let mut reopened_workspace = Workspace::default();
    let reopened = open(&mut reopened_workspace, &archive.0)?
        .result
        .ok_or("Missing reopened speakers")?;
    let plots = &reopened.archive.as_ref().ok_or("Missing TDR view")?.plots;
    let channels = plots[0]
        .curves
        .iter()
        .map(|curve| curve.speaker_audio.map(|audio| audio.channel))
        .collect::<Vec<_>>();
    assert_eq!(
        channels,
        [
            None,
            Some(SpeakerChannel::Left),
            Some(SpeakerChannel::Right)
        ]
    );

    let editor = reopened_workspace.active();
    let playback = editor
        .prepare_result_audio(&reopened.id, None, 0, Some(&[3]))?
        .encode()?;
    assert_eq!(&playback[24..28], &44_100_u32.to_le_bytes());
    assert_eq!(
        &playback[44..],
        &[0_i16, -16384, 0, -16384]
            .into_iter()
            .flat_map(i16::to_le_bytes)
            .collect::<Vec<_>>()
    );
    let export = editor.prepare_result_audio(&reopened.id, None, 0, None)?;
    let destination = TestFile::new("wav");
    reopened_workspace.finish_result_audio_export(&export, &export.encode()?, &destination.0)?;
    let bytes = fs::read(&destination.0)?;
    assert_eq!(&bytes[..4], b"RIFF");
    assert_eq!(&bytes[22..24], &2_u16.to_le_bytes());
    assert_eq!(
        &bytes[44..],
        &[8192_i16, -16384, 8192, -16384]
            .into_iter()
            .flat_map(i16::to_le_bytes)
            .collect::<Vec<_>>()
    );
    Ok(())
}

#[test]
fn archived_gain_switches_units_without_changing_the_shared_ac_provider() -> TestResult {
    let bytes = diagrams::sweep(&[CurveView::Amplitude, CurveView::Phase])?;
    let original = tdr::decode(&bytes)?;
    let file = write_archive(&bytes)?;
    let mut db = computed_axis("Gain (dB)", [-40., 0.], false);
    db.scale = PresentationScale::Decibels;
    let linear = computed_axis("Gain", [0., 1.], false);
    let log = computed_axis("Gain", [0.01, 1.], true);
    for (from, to) in [(&db, &linear), (&linear, &log), (&log, &db)] {
        let mut workspace = Workspace::default();
        let run = open(&mut workspace, &file.0)?
            .result
            .ok_or("Missing AC plot")?;
        let editor = workspace.active_mut();
        let x = shown_x(&run, 0)?;
        assert!(
            editor
                .stage_result_archive_axis(&run.id, 0, ArchiveAxis::X, &x, db.clone())
                .is_err()
        );
        assert!(
            editor
                .stage_result_archive_axis(&run.id, 1, ArchiveAxis::Y, &linear, db.clone())
                .is_err()
        );
        editor.stage_result_archive_axis(&run.id, 0, ArchiveAxis::Y, from, to.clone())?;
        if from.scale == PresentationScale::Decibels {
            assert!(
                editor
                    .stage_result_archive_axis(&run.id, 0, ArchiveAxis::Y, from, to.clone())
                    .is_err()
            );
        }
        let pending = editor.prepare_result_archive_save(&run.id)?;
        workspace.finish_result_archive_save(&pending, &file.0)?;
        let saved = fs::read(&file.0)?;
        let after = tdr::decode(&saved)?;
        assert_eq!(original.objects[0], after.objects[0]);
        let reopened = open(&mut Workspace::default(), &file.0)?
            .result
            .ok_or("Missing saved AC")?;
        let plots = reopened.archive.ok_or("Missing archive")?.plots;
        let magnitude = serde_json::to_value(&plots[0])?;
        let is_db = to.scale == PresentationScale::Decibels;
        assert_eq!(magnitude["decibelsY"], is_db);
        assert_eq!(
            magnitude["logarithmicY"],
            to.scale == PresentationScale::Logarithmic
        );
        assert_eq!(magnitude["yLabel"], to.title);
        assert_eq!(magnitude["yRange"], serde_json::json!([to.lower, to.upper]));
        assert_eq!(
            magnitude["curves"][0]["amplitudePoints"][9],
            serde_json::json!([1000., 0.1])
        );
        let expected = if is_db { -20. } else { 0.1 };
        let [_, value] = plots[0].curves[0].data.points[9].ok_or("Missing 1 kHz sample")?;
        assert!((value - expected).abs() < 1e-12);
        assert!(plots[1].curves[0].amplitude_points.is_none());
    }
    Ok(())
}

#[test]
fn computed_ac_shares_a_raw_provider_across_gain_and_phase() -> TestResult {
    let mut workspace = Workspace::default();
    let editor = workspace.active_mut();
    editor.example();
    editor.sheet.place_pinned_with_value(
        "C",
        Point::new(44, 20),
        vec![
            Pin::new("1", Point::new(0, 0)),
            Pin::new("2", Point::new(0, 6)),
        ],
        "1u",
    );
    let run = solve_computed(
        &mut workspace,
        crate::AnalysisRequest::AcTransfer {
            settings: AcTransferSettings {
                start_frequency: "10".into(),
                end_frequency: "1k".into(),
                points: "3".into(),
                sweep_type: Spacing::Logarithmic,
                diagrams: vec![AcDiagram::Bode],
                ..AcTransferSettings::default()
            },
        },
    )?;
    let plans = run.plots.as_ref().ok_or("Missing computed plots")?;
    let mut plots = computed_bode_plots(&run)?;
    plots[1].text.push(anchored_label(0, 0));
    let prepared = workspace
        .active_mut()
        .prepare_computed_archive_save(&run.id, None, plots)?;
    let file = TestFile::new("tdr");
    workspace.finish_computed_archive_save(prepared.encode()?, &file.0)?;
    let bytes = fs::read(&file.0)?;
    let native = tdr::decode(&bytes)?;
    let chart_pages = native.chart_pages()?;
    let groups = &chart_pages[0].coordinates;
    let [amplitude, phase] = groups.as_slice() else {
        return Err("Expected AC magnitude and phase".into());
    };
    let labels = native.chart_text()?;
    assert_eq!(labels[0].curve, Some(phase.curves[0].id));
    assert_ne!(labels[0].curve, Some(amplitude.curves[0].id));
    assert!(amplitude.axes[1].decibels);
    assert_eq!(amplitude.axes[1].saved_range, AxisRange::new(-30.0, 40.0));
    let output = amplitude
        .curves
        .iter()
        .position(
            |curve| matches!(&curve.source.name, ArchiveText::Unicode(name) if name == "V(2)"),
        )
        .ok_or("Missing RC output binding")?;
    assert_eq!(amplitude.curves[output].source, phase.curves[output].source);
    let source = &amplitude.curves[output].source;
    let tdr::AnalogSamples::FrequencySweep(samples) =
        native.objects[0].analog_trace(source.channel)?.samples
    else {
        return Err("Missing original AC sweep".into());
    };
    let (magnitude_column, phase_column) =
        ac_response::column_pairs(&run.table.columns, &run.table.rows)?
            .into_iter()
            .find(|(column, _)| run.table.columns[*column] == "V(2)")
            .ok_or("Missing RC sample columns")?;
    assert!(run.table.rows[0][phase_column].abs() > 0.1);
    assert_eq!(
        samples[0].magnitude.to_bits(),
        run.table.rows[0][magnitude_column].to_bits()
    );
    assert_eq!(
        samples[0].phase_radians.to_bits(),
        run.table.rows[0][phase_column].to_radians().to_bits()
    );
    let reopened = open(&mut Workspace::default(), &file.0)?
        .result
        .ok_or("Missing reopened AC")?;
    let reopened = reopened.archive.ok_or("Missing reopened plots")?;
    for (actual, expected) in reopened.plots.iter().zip(plans) {
        let actual = &actual.curves[output].data.points;
        let expected = &expected.curves[output].points;
        assert_eq!(actual.len(), expected.len());
        for (actual, expected) in actual.iter().zip(expected) {
            let (Some([x, y]), Some([ex, ey])) = (actual, expected) else {
                return Err("The AC archive introduced an unexpected gap".into());
            };
            assert_eq!(x.to_bits(), ex.to_bits());
            assert!((y - ey).abs() < 1e-10);
        }
    }
    Ok(())
}

#[test]
fn computed_save_refuses_stale_samples_and_preserves_a_replaced_file() -> TestResult {
    let mut workspace = Workspace::default();
    workspace.active_mut().example();
    let mut run = solve_computed(
        &mut workspace,
        crate::AnalysisRequest::Transient {
            settings: TransientSettings::default(),
        },
    )?;
    run.sample_revision = Some("changed-samples".into());
    workspace.active_mut().result_pages.replace(run.clone())?;
    let options = || vec![computed_table_plot(&run)];
    assert!(
        workspace
            .active_mut()
            .prepare_computed_archive_save(&run.id, None, options())
            .is_err()
    );
    let prepare = |workspace: &mut Workspace| {
        workspace.active_mut().prepare_computed_archive_save(
            &run.id,
            run.sample_revision.as_deref(),
            options(),
        )
    };
    let first = prepare(&mut workspace)?.encode()?;
    let stale = prepare(&mut workspace)?.encode()?;
    let file = TestFile::new("tdr");
    workspace.finish_computed_archive_save(first, &file.0)?;
    assert!(
        workspace
            .finish_computed_archive_save(stale, &file.0)
            .is_err()
    );
    fs::write(&file.0, b"external replacement")?;
    let next = prepare(&mut workspace)?.encode()?;
    assert!(
        workspace
            .finish_computed_archive_save(next, &file.0)
            .is_err()
    );
    assert_eq!(fs::read(&file.0)?, b"external replacement");
    Ok(())
}

fn open(workspace: &mut Workspace, path: &Path) -> Result<AnalysisStatus, String> {
    let editor = workspace.active_mut();
    let (prepared, pages) = editor.prepare_result_archive().read(path.into())?;
    editor.finish_result_archive(&prepared, pages)
}

fn shown_x(run: &AnalysisRun, plot: usize) -> Result<AxisPresentation, String> {
    let plot = &run.archive.as_ref().ok_or("Missing source archive")?.plots[plot];
    let [lower, upper] = plot.axes.x_range.ok_or("Missing fixture axis range")?;
    let format = &plot.axes.x_formatting;
    Ok(AxisPresentation {
        lower,
        upper,
        scale: if plot.axes.logarithmic {
            PresentationScale::Logarithmic
        } else {
            PresentationScale::Linear
        },
        divisions: format.divisions,
        precision: format.precision,
        number_format: format.number_format,
        divide_by_factor: format.divide_by_factor,
        title: plot.axes.x_label.clone(),
        axis_font: format.axis_font.clone(),
        number_font: format.number_font.clone(),
        manual_scale: true,
    })
}

fn shown_pen(run: &AnalysisRun) -> Result<CurvePresentation, String> {
    let curve = &run.archive.as_ref().ok_or("Missing source archive")?.plots[0].curves[0];
    Ok(CurvePresentation {
        title: curve.data.name.clone(),
        color: curve.pen.color.clone(),
        line_style: curve.pen.line_style,
        line_width: u8::try_from(curve.pen.line_width).map_err(|error| error.to_string())?,
        visible: true,
        range_offset: None,
        selected_channels: Vec::new(),
        bus: None,
        markers: curve.markers,
        shift: None,
    })
}

fn stage_axis_and_pen(workspace: &mut Workspace, run: &AnalysisRun) -> TestResult {
    let previous = shown_x(run, 0)?;
    let mut next = previous.clone();
    next.title = "Sweep time Δ (s)".into();
    next.divisions = 7;
    next.precision = 4;
    next.divide_by_factor = 0.001;
    next.number_font.family = "Consolas".into();
    workspace.active_mut().stage_result_archive_axis(
        &run.id,
        0,
        ArchiveAxis::X,
        &previous,
        next,
    )?;
    let previous = shown_pen(run)?;
    let mut next = previous.clone();
    next.line_style = PenStyle::Dash;
    next.line_width = 4;
    next.color = Some("#123456".into());
    workspace
        .active_mut()
        .stage_result_archive_pens(&run.id, 0, &[0], &previous, next)?;
    Ok(())
}

#[test]
fn save_as_and_save_keep_all_archive_pages_and_source_samples() -> TestResult {
    let input = TestFile::new("tdr");
    let output = TestFile::new("tdr");
    let original = diagrams::comparison()?;
    fs::write(&input.0, &original)?;
    let mut workspace = Workspace::default();
    let loaded = open(&mut workspace, &input.0)?;
    assert_eq!(loaded.pages.len(), 2);
    let run = loaded.result.ok_or("Missing active result")?;
    let first = &loaded.pages[0].id;
    let settings = crate::ArchiveView {
        show_axes: false,
        show_grid: true,
        adjust: [false, true],
    };
    workspace
        .active_mut()
        .stage_result_archive_view(&run.id, settings)?;
    stage_axis_and_pen(&mut workspace, &run)?;
    let editor = workspace.active_mut();
    editor.stage_result_archive_visibility(&run.id, 0, 0, false)?;
    assert!(
        editor
            .stage_result_archive_visibility(&run.id, 0, usize::MAX, false)
            .is_err()
    );
    workspace
        .active_mut()
        .change_result_page(ResultPageAction::Rename {
            name: "Saved transfer".into(),
        })?;
    let save_as = workspace
        .active_mut()
        .prepare_result_archive_save(&run.id)?;
    workspace.finish_result_archive_save(&save_as, &output.0)?;
    assert_eq!(fs::read(&input.0)?, original);

    let saved = fs::read(&output.0)?;
    let before = tdr::decode(&original)?;
    let after = tdr::decode(&saved)?;
    let original_pages = before.chart_pages()?;
    let saved_pages = after.chart_pages()?;
    assert_eq!(saved_pages.len(), 2);
    assert_eq!(saved_pages[0], original_pages[0]);
    assert_eq!(saved_pages[1].title, b"Saved transfer");
    assert_eq!(before.header, after.header);
    for (old, new) in before.objects.iter().zip(&after.objects) {
        if matches!(
            old.kind,
            ObjectKind::Provider { .. } | ObjectKind::Text { .. } | ObjectKind::Opaque
        ) {
            assert_eq!(new, old);
        }
    }
    let mut reopened = Workspace::default();
    let reopened_result = open(&mut reopened, &output.0)?
        .result
        .ok_or("Missing reopened result")?;
    let reopened_page = reopened_result.archive.as_ref().ok_or("Missing page")?;
    assert!(
        reopened_page
            .plots
            .iter()
            .all(|plot| plot.saved_view == settings)
    );
    assert_eq!(reopened_page.plots[0].saved_hidden, [0]);
    let reopened_axis = shown_x(&reopened_result, 0)?;
    assert_eq!(reopened_axis.title, "Sweep time Δ (s)");
    assert_eq!(reopened_axis.divisions, 7);
    assert_eq!(reopened_axis.precision, 4);
    assert_eq!(
        reopened_axis.divide_by_factor.to_bits(),
        0.001_f64.to_bits()
    );
    assert_eq!(reopened_axis.number_font.family, "Consolas");
    let reopened_pen = shown_pen(&reopened_result)?;
    assert_eq!(reopened_pen.color.as_deref(), Some("#123456"));
    assert_eq!(reopened_pen.line_style, PenStyle::Dash);
    assert_eq!(reopened_pen.line_width, 4);

    workspace
        .active_mut()
        .change_result_page(ResultPageAction::Activate { id: first.clone() })?;
    workspace
        .active_mut()
        .change_result_page(ResultPageAction::Rename {
            name: "Scope copy".into(),
        })?;
    let save = workspace.active_mut().prepare_result_archive_save(first)?;
    assert_eq!(save.path(), Some(output.0.as_path()));
    workspace.finish_result_archive_save(&save, &output.0)?;
    let updated = fs::read(&output.0)?;
    let archive = tdr::decode(&updated)?;
    let updated_pages = archive.chart_pages()?;
    assert_eq!(updated_pages[0].title, b"Scope copy");
    assert_eq!(updated_pages[1], saved_pages[1]);
    assert_eq!(fs::read(&input.0)?, original);
    Ok(())
}

#[test]
fn cancellation_stale_requests_and_write_failures_leave_the_draft_available() -> TestResult {
    let input = TestFile::new("tdr");
    let output = TestFile::new("tdr");
    let original = diagrams::transient()?;
    fs::write(&input.0, &original)?;
    let mut workspace = Workspace::default();
    let page = open(&mut workspace, &input.0)?
        .result
        .ok_or("Missing page")?
        .id;
    let cancelled = workspace.active_mut().prepare_result_archive_save(&page)?;
    workspace
        .active_mut()
        .change_result_page(ResultPageAction::Rename {
            name: "Pending result".into(),
        })?;
    assert!(
        workspace
            .finish_result_archive_save(&cancelled, &output.0)
            .is_err()
    );
    assert!(!output.0.try_exists()?);
    let pending = workspace.active_mut().prepare_result_archive_save(&page)?;
    let invalid = input.0.join("cannot-write.tdr");
    assert!(
        workspace
            .finish_result_archive_save(&pending, &invalid)
            .is_err()
    );
    assert_eq!(fs::read(&input.0)?, original);
    fs::write(&input.0, b"external replacement")?;
    assert!(
        workspace
            .finish_result_archive_save(&pending, &input.0)
            .is_err()
    );
    workspace.finish_result_archive_save(&pending, &output.0)?;
    assert_eq!(fs::read(&input.0)?, b"external replacement");
    assert_eq!(
        tdr::decode(&fs::read(&output.0)?)?.chart_pages()?[0].title,
        b"Pending result"
    );
    Ok(())
}

#[test]
fn stages_changes_from_separate_projections_on_the_same_native_axis() -> TestResult {
    let input = write_archive(&diagrams::annotated()?)?;
    let output = TestFile::new("tdr");
    let mut workspace = Workspace::default();
    let status = open(&mut workspace, &input.0)?;
    let editor = workspace.active_mut();
    let mut shared = None;
    for tab in &status.pages {
        let run = editor
            .result_pages
            .by_id(&tab.id)
            .ok_or("Missing imported page")?;
        let plots = &run.archive.as_ref().ok_or("Missing archive")?.plots;
        if let Some((first, second)) = plots.iter().enumerate().find_map(|(first, plot)| {
            plots
                .iter()
                .enumerate()
                .skip(first + 1)
                .find(|(_, other)| plot.axes.x_axis == other.axes.x_axis)
                .map(|(second, _)| (first, second))
        }) {
            shared = Some((run.clone(), first, second, plots[first].axes.x_axis));
            break;
        }
    }
    let (run, first, second, native_id) = shared.ok_or("No shared X axis in fixture")?;
    let first_original = shown_x(&run, first)?;
    let mut first_change = first_original.clone();
    first_change.title = "Shared sweep axis".into();
    editor.stage_result_archive_axis(
        &run.id,
        first,
        ArchiveAxis::X,
        &first_original,
        first_change,
    )?;
    let other_original = shown_x(&run, second)?;
    let mut other_change = other_original.clone();
    other_change.precision = 7;
    editor.stage_result_archive_axis(
        &run.id,
        second,
        ArchiveAxis::X,
        &other_original,
        other_change,
    )?;
    let prepared = editor.prepare_result_archive_save(&run.id)?;
    workspace.finish_result_archive_save(&prepared, &output.0)?;
    let saved = fs::read(&output.0)?;
    let pages = tdr::decode(&saved)?.chart_pages()?;
    let axis = pages
        .iter()
        .flat_map(|page| &page.coordinates)
        .flat_map(|group| &group.axes)
        .find(|axis| axis.id == native_id)
        .ok_or("Missing edited native axis")?;
    assert_eq!(axis_label(axis), "Shared sweep axis");
    assert_eq!(axis.formatting.precision, 7);
    Ok(())
}

#[test]
fn saves_digital_pens_and_refuses_an_alias_of_an_open_circuit() -> TestResult {
    let circuit = TestFile::new("tsm");
    let output = TestFile::new("tdr");
    let mut workspace = Workspace::default();
    workspace.active_mut().example();
    workspace.active_mut().save(&circuit.0)?;
    let alias = circuit.alias("tdr");
    let circuit_bytes = fs::read(&circuit.0)?;
    let input = write_archive(&diagrams::digital()?)?;
    let loaded = open(&mut workspace, &input.0)?
        .result
        .ok_or("Missing digital result")?;
    let archived = loaded.archive.as_ref().ok_or("Missing digital archive")?;
    let lane = &archived.plots[0]
        .digital
        .as_ref()
        .ok_or("Missing digital lanes")?[0];
    let previous = CurvePresentation {
        title: lane.name.clone(),
        color: lane.pen.color.clone(),
        line_style: lane.pen.line_style,
        line_width: u8::try_from(lane.pen.line_width)?,
        visible: true,
        range_offset: None,
        selected_channels: Vec::new(),
        bus: None,
        markers: None,
        shift: None,
    };
    let next = CurvePresentation {
        line_width: 5,
        visible: false,
        ..previous.clone()
    };
    workspace
        .active_mut()
        .stage_result_archive_pens(&loaded.id, 0, &[0], &previous, next)?;
    let prepared = workspace
        .active_mut()
        .prepare_result_archive_save(&loaded.id)?;
    let refused = workspace.finish_result_archive_save(&prepared, &alias.0);
    assert!(matches!(refused, Err(ref reason) if reason.contains("open circuit")));
    assert_eq!(fs::read(&alias.0)?, circuit_bytes);
    workspace.finish_result_archive_save(&prepared, &output.0)?;

    let mut reopened = Workspace::default();
    let run = open(&mut reopened, &output.0)?
        .result
        .ok_or("Missing reopened digital result")?;
    let result = run.archive.ok_or("Missing reopened digital archive")?;
    let saved = &result.plots[0]
        .digital
        .as_ref()
        .ok_or("Missing reopened digital lanes")?[0];
    assert_eq!(saved.pen.line_width, 5);
    assert_eq!(result.plots[0].saved_hidden, [0]);
    assert_eq!(saved.events, lane.events);
    Ok(())
}

fn free_label(body: &str) -> ArchiveLabel {
    ArchiveLabel {
        anchor: None,
        point_to: None,
        row: 0,
        position: [0.25, 0.5],
        draft: crate::ResultTextDraft {
            body: body.into(),
            format: tiara_text::equation_text::TextFormat::Plain,
            font: computed_axis("", [0., 1.], false).axis_font,
            background: Some("#123456".into()),
            border: true,
        },
    }
}

#[test]
fn text_edits_invalidate_old_save_and_belong_to_the_shared_archive() -> TestResult {
    use ArchiveTextAction::{Delete, Edit, Insert, Move};
    let input = TestFile::new("tdr");
    let output = TestFile::new("tdr");
    let original = diagrams::comparison()?;
    fs::write(&input.0, &original)?;
    let mut workspace = Workspace::default();
    let loaded = open(&mut workspace, &input.0)?;
    let first = &loaded.pages[0].id;
    let second = &loaded.pages[1].id;
    let old = workspace.active_mut().prepare_result_archive_save(second)?;
    let id = workspace.active_mut().stage_result_archive_text(
        first,
        0,
        &Insert {
            label: free_label("new"),
        },
    )?;
    assert!(
        workspace
            .finish_result_archive_save(&old, &output.0)
            .is_err()
    );
    assert!(!output.0.exists());
    let editor = workspace.active_mut();
    let remove = Delete { id };
    assert!(
        editor
            .stage_result_archive_text(second, 0, &remove)
            .is_err()
    );
    let mut secondary = free_label("wrong owner");
    secondary.row = 1;
    assert!(
        editor
            .stage_result_archive_text(first, 0, &Insert { label: secondary })
            .is_err()
    );
    editor.stage_result_archive_text(
        first,
        0,
        &Move {
            id,
            position: [0.5, 0.75],
        },
    )?;
    let mut draft = free_label("Voltage Δ\nB").draft;
    draft.font.size_points = 17;
    draft.font.italic = true;
    draft.background = None;
    draft.border = false;
    editor.stage_result_archive_text(first, 0, &Edit { id, draft })?;
    let pending = editor.prepare_result_archive_save(second)?;
    workspace.finish_result_archive_save(&pending, &output.0)?;
    assert_eq!(fs::read(&input.0)?, original);
    let bytes = fs::read(&output.0)?;
    let labels = tdr::decode(&bytes)?.chart_text()?;
    let last = labels.last().ok_or("missing label")?;
    assert_eq!(last.id, id);
    assert_eq!(last.lines[0].text, "Voltage Δ");
    assert_eq!(last.lines[1].text, "B");
    assert_eq!(
        last.position.map(f64::to_bits),
        [0.5f64, 0.75].map(f64::to_bits)
    );
    assert_eq!((last.font.size_points, last.font.style_flags), (17, 3));
    assert_eq!((last.border, last.background_mode), (0, 0));
    assert_eq!(last.background_color, 0x0056_3412);
    assert_eq!(
        &labels[..labels.len() - 1],
        tdr::decode(&original)?.chart_text()?
    );
    workspace
        .active_mut()
        .stage_result_archive_text(first, 0, &remove)?;
    let save = workspace.active_mut().prepare_result_archive_save(first)?;
    workspace.finish_result_archive_save(&save, &output.0)?;
    assert_eq!(fs::read(&output.0)?, original);
    Ok(())
}

#[test]
fn linked_text_keeps_its_anchor_and_only_the_owning_plot_can_edit_it() -> TestResult {
    let mut workspace = Workspace::default();
    let input = write_archive(&diagrams::annotated()?)?;
    let run = open(&mut workspace, &input.0)?
        .result
        .ok_or("Missing page")?;
    let plot = run
        .archive
        .as_ref()
        .ok_or("Missing archive")?
        .plots
        .iter()
        .position(|p| p.saved_text.iter().any(|label| label.id == 20))
        .ok_or("Missing linked label")?;
    let editor = workspace.active_mut();
    let action = ArchiveTextAction::Edit {
        id: 20,
        draft: free_label("Load Ω").draft,
    };
    assert!(
        editor
            .stage_result_archive_text(&run.id, plot + 1, &action)
            .is_err()
    );
    editor.stage_result_archive_text(&run.id, plot, &action)?;
    editor.stage_result_archive_text(
        &run.id,
        plot,
        &ArchiveTextAction::Move {
            id: 20,
            position: [1.5, -4.],
        },
    )?;
    let destination = TestFile::new("tdr");
    let save = editor.prepare_result_archive_save(&run.id)?;
    workspace.finish_result_archive_save(&save, &destination.0)?;
    let before = fs::read(&input.0)?;
    let after = fs::read(&destination.0)?;
    let old = tdr::decode(&before)?.chart_text()?;
    let new = tdr::decode(&after)?.chart_text()?;
    assert_eq!(new[0].curve, Some(16));
    assert_eq!(
        new[0].point_to.map(f64::to_bits),
        old[0].point_to.map(f64::to_bits)
    );
    assert_eq!(new[0].lines[0].text, "Load Ω");
    assert_eq!(new[1], old[1]);
    Ok(())
}

fn computed_bode_plots(run: &AnalysisRun) -> Result<Vec<crate::ComputedArchivePlot>, String> {
    let plans = run.plots.as_ref().ok_or("Missing computed plots")?;
    Ok(plans
        .iter()
        .map(|plot| crate::ComputedArchivePlot {
            drawings: vec![],
            view: crate::ArchiveView::default(),
            text: vec![],
            rows: vec![],
            x: computed_axis(&plot.x_label, [10.0, 1000.0], true),
            y: computed_axis(&plot.y_label, [-20.0, 30.0], false),
            unzoomed_x: [10.0, 1000.0],
            unzoomed_y: [-30.0, 40.0],
            curves: plot
                .curves
                .iter()
                .map(|curve| computed_curve(&curve.name))
                .collect(),
        })
        .collect())
}

fn anchored_label(index: usize, row: usize) -> ArchiveLabel {
    ArchiveLabel {
        anchor: Some(index),
        row,
        position: [2., 1.],
        ..free_label("Peak")
    }
}

fn check_row_pointer(workspace: &mut Workspace, page: &str, id: u32) -> TestResult {
    let editor = workspace.active_mut();
    let action = |anchor, row| {
        serde_json::from_value::<ArchiveTextAction>(serde_json::json!({
            "type":"point","id":id,"anchor":anchor,"row":row,"position":[1.25,4.0],"pointTo":[2.,3.]
        }))
    };
    for (anchor, row) in [(0, 0), (1, 0), (1, 1), (999, 1)] {
        assert!(
            editor
                .stage_result_archive_text(page, 0, &action(anchor, row)?)
                .is_err()
        );
    }
    assert_eq!(
        editor.stage_result_archive_text(page, 0, &action(0, 1)?)?,
        id
    );
    Ok(())
}

#[test]
fn inserted_anchor_can_be_reassigned_without_editing_neighbours() -> TestResult {
    let mut workspace = Workspace::default();
    let input = write_archive(&diagrams::annotated()?)?;
    let run = open(&mut workspace, &input.0)?
        .result
        .ok_or("Missing page")?;
    let plots = &run.archive.as_ref().ok_or("Missing archive")?.plots;
    let (index, plot) = plots
        .iter()
        .enumerate()
        .find(|(_, p)| p.saved_text.iter().any(|label| label.id == 20))
        .ok_or("Missing label")?;
    let from = plot
        .curves
        .iter()
        .position(|curve| curve.native_curve == 16)
        .ok_or("Missing first curve")?;
    let to = plot
        .curves
        .iter()
        .position(|curve| curve.native_curve == 12)
        .ok_or("Missing second curve")?;
    let editor = workspace.active_mut();
    let id = editor.stage_result_archive_text(
        &run.id,
        index,
        &ArchiveTextAction::Insert {
            label: anchored_label(from, 0),
        },
    )?;
    editor.stage_result_archive_text(
        &run.id,
        index,
        &ArchiveTextAction::Point {
            id,
            anchor: to,
            row: 0,
            position: [0.5, 2.],
            point_to: [1., 4.],
        },
    )?;
    let save = editor.prepare_result_archive_save(&run.id)?;
    let file = TestFile::new("tdr");
    workspace.finish_result_archive_save(&save, &file.0)?;
    let output = fs::read(&file.0)?;
    let labels = tdr::decode(&output)?.chart_text()?;
    assert_eq!(labels[2].id, id);
    assert_eq!(labels[2].curve, Some(12));
    assert_eq!(
        labels[2].point_to.map(f64::to_bits),
        [1f64, 4.].map(f64::to_bits)
    );
    assert_eq!(
        &labels[..2],
        tdr::decode(&fs::read(&input.0)?)?.chart_text()?
    );
    Ok(())
}

#[test]
fn figure_projection_resolves_native_curve_ids_and_survives_save_as() -> TestResult {
    let base = diagrams::annotated()?;
    let archive = tdr::decode(&base)?;
    let page = archive
        .chart_pages()?
        .into_iter()
        .find(|p| {
            p.coordinates
                .iter()
                .flat_map(|g| &g.curves)
                .any(|c| c.id == 16)
        })
        .ok_or("Missing load curve")?
        .id;
    let pen = ChartPen {
        color: 0x0012_3456,
        style: 1,
        width: 3,
    };
    let circle = tdr::ChartDrawing {
        geometry: tdr::ChartGeometry::Circle {
            corners: [[1., 2.], [3., 4.]],
            pixels: [[5, 6], [7, 8]],
        },
        pen,
        curve: Some(16),
    };
    let line = tdr::ChartDrawing {
        geometry: tdr::ChartGeometry::Line {
            capacity: 50,
            pixels: vec![[1, 2], [4, 5], [6, 7]],
            flags: 1,
            position_flag: 1,
            positions: vec![[0.1, 0.2], [0.3, 0.4], [0.5, 0.6]],
        },
        pen,
        curve: None,
    };
    let bytes = tdr::encode_figures(
        &archive,
        page,
        &[
            tdr::FigureEdit::Insert(&line),
            tdr::FigureEdit::Insert(&circle),
        ],
    )?;
    let source = TestFile::new("tdr");
    fs::write(&source.0, &bytes)?;
    let mut workspace = Workspace::default();
    let run = open(&mut workspace, &source.0)?
        .result
        .ok_or("Missing results")?;
    let plots = &run.archive.as_ref().ok_or("Missing archive")?.plots;
    let first = &plots[0].saved_figures[0];
    assert!(first.anchor.is_none());
    let json = serde_json::to_value(first)?;
    assert_eq!(json["kind"], "line");
    assert_eq!(json["pen"]["color"], "#563412");
    assert_eq!(json["points"][2], serde_json::json!([0.5, 0.6]));
    let (plot, figure) = plots
        .iter()
        .flat_map(|p| p.saved_figures.iter().map(move |f| (p, f)))
        .find(|(_, f)| f.anchor.is_some())
        .ok_or("Missing linked figure")?;
    let index = figure.anchor.ok_or("Missing attachment")?;
    assert_eq!(plot.curves[index].native_curve, 16);
    assert_eq!(figure.object_index, archive.objects.len() + 1);
    let json = serde_json::to_value(figure)?;
    assert_eq!(json["kind"], "circle");
    assert_eq!(json["first"], serde_json::json!([1., 2.]));
    let output = TestFile::new("tdr");
    let draft = workspace
        .active_mut()
        .prepare_result_archive_save(&run.id)?;
    workspace.finish_result_archive_save(&draft, &output.0)?;
    assert_eq!(fs::read(&output.0)?, bytes);
    Ok(())
}

fn line_action(anchor: Option<usize>) -> Result<crate::ArchiveFigureAction, serde_json::Error> {
    serde_json::from_value(serde_json::json!({"type":"insert","drawing":{
        "kind":"line","anchor":anchor,"points":[[0.1,0.2],[0.2,0.3],[0.5,0.6]],
        "pixels":[[88,80],[176,120],[440,240]],
        "pen":{"lineWidth":2,"lineStyle":"dash","color":"#123456"}
    }}))
}

#[test]
fn figure_edits_rebind_after_text_deletion_and_refuse_stale_revisions() -> TestResult {
    use crate::ArchiveFigureAction::{Delete, Move, Pen};
    let fixture = write_archive(&diagrams::comparison()?)?;
    let mut workspace = Workspace::default();
    let loaded = open(&mut workspace, &fixture.0)?;
    let first = &loaded.pages[0].id;
    let second = &loaded.pages[1].id;
    let editor = workspace.active_mut();
    let old = editor.prepare_result_archive_save(second)?;
    let label = editor.stage_result_archive_text(
        first,
        0,
        &ArchiveTextAction::Insert {
            label: free_label("Before line"),
        },
    )?;
    editor.stage_result_archive_figure(first, 0, 0, &line_action(None)?)?;
    assert!(
        editor
            .stage_result_archive_figure(first, 0, 1, &line_action(Some(999))?)
            .is_err()
    );
    editor.stage_result_archive_figure(first, 0, 1, &line_action(Some(0))?)?;
    editor.stage_result_archive_text(first, 0, &ArchiveTextAction::Delete { id: label })?;
    let delete = Delete { index: 0 };
    assert!(
        editor
            .stage_result_archive_figure(first, 0, 1, &delete)
            .is_err()
    );
    assert!(
        editor
            .stage_result_archive_figure(second, 0, 0, &delete)
            .is_err()
    );
    editor.stage_result_archive_figure(first, 0, 2, &delete)?;
    let move_line = Move {
        index: 0,
        points: vec![[1., 0.], [10., 5.], [100., 10.]],
        pixels: vec![[78, 340], [448, 185], [818, 30]],
    };
    editor.stage_result_archive_figure(first, 0, 3, &move_line)?;
    let output = TestFile::new("tdr");
    assert!(
        workspace
            .finish_result_archive_save(&old, &output.0)
            .is_err()
    );
    let saved = workspace.active_mut().prepare_result_archive_save(second)?;
    workspace.finish_result_archive_save(&saved, &output.0)?;
    let editor = workspace.active_mut();
    editor.stage_result_archive_figure(
        first,
        0,
        4,
        &Pen {
            index: 0,
            pen: crate::DrawingPen {
                line_width: 5,
                ..crate::DrawingPen::default()
            },
        },
    )?;
    let saved = editor.prepare_result_archive_save(first)?;
    workspace.finish_result_archive_save(&saved, &output.0)?;
    let bytes = fs::read(&output.0)?;
    let native = tdr::decode(&bytes)?;
    let figures = native.chart_figures()?;
    assert_eq!(figures.len(), 1);
    let drawing = &figures[0].drawing;
    assert_eq!(drawing.pen.width, 5);
    assert_eq!(
        drawing.curve,
        Some(native.chart_pages()?[0].coordinates[0].curves[0].id)
    );
    assert!(
        matches!(&drawing.geometry,tdr::ChartGeometry::Line{positions,pixels,..}
        if positions[1].map(f64::to_bits)==[10f64.to_bits(),5f64.to_bits()] && pixels[1]==[448,185])
    );
    assert_eq!(
        native.chart_pages()?,
        tdr::decode(&fs::read(&fixture.0)?)?.chart_pages()?
    );
    Ok(())
}

#[test]
fn archived_marker_updates_are_atomic_and_do_not_rewrite_data_or_other_curves() -> TestResult {
    let source = write_archive(&diagrams::comparison()?)?;
    let mut workspace = Workspace::default();
    let run = open(&mut workspace, &source.0)?
        .result
        .ok_or("Missing page")?;
    let prior = shown_pen(&run)?;
    let markers = Markers {
        marker: 6,
        count: 15,
        size: 12,
    };
    let mut next = prior.clone();
    next.markers = Some(markers);
    next.line_style = PenStyle::Dash;
    let editor = workspace.active_mut();
    let mut invalid = next.clone();
    invalid.markers.as_mut().ok_or("Missing markers")?.count = 0;
    assert!(
        editor
            .stage_result_archive_pens(&run.id, 0, &[0], &prior, invalid)
            .is_err()
    );
    editor.stage_result_archive_pens(&run.id, 0, &[0], &prior, next.clone())?;
    assert!(
        editor
            .stage_result_archive_pens(&run.id, 0, &[0], &prior, next)
            .is_err()
    );
    let saved = TestFile::new("tdr");
    let prepared = editor.prepare_result_archive_save(&run.id)?;
    workspace.finish_result_archive_save(&prepared, &saved.0)?;
    let reopened = open(&mut Workspace::default(), &saved.0)?
        .result
        .ok_or("Missing reopened page")?;
    let display = shown_pen(&reopened)?;
    assert_eq!(display.markers, Some(markers));
    assert_eq!(display.line_style, PenStyle::Dash);
    let bytes = fs::read(&source.0)?;
    let saved_bytes = fs::read(&saved.0)?;
    let before = tdr::decode(&bytes)?;
    let after = tdr::decode(&saved_bytes)?;
    let id = run.archive.ok_or("No original archive")?.plots[0].curves[0].native_curve;
    for (old, new) in before.objects.iter().zip(&after.objects) {
        if !matches!(old.kind,ObjectKind::PageItem{id:target,..} if target==id) {
            assert_eq!(old, new);
        }
    }
    Ok(())
}

#[test]
fn group_marker_edit_copies_the_first_selected_curves_settings() -> TestResult {
    let source = write_archive(&diagrams::comparison()?)?;
    let mut workspace = Workspace::default();
    let run = open(&mut workspace, &source.0)?
        .result
        .ok_or("Missing page")?;
    let prior = shown_pen(&run)?;
    let markers = Markers {
        marker: 3,
        count: 6,
        size: 8,
    };
    let next = CurvePresentation {
        markers: Some(markers),
        ..prior.clone()
    };
    let editor = workspace.active_mut();
    editor.stage_result_archive_pens(&run.id, 0, &[1], &prior, next.clone())?;
    editor.stage_result_archive_pens(&run.id, 0, &[1, 0], &next, next.clone())?;
    let saved = TestFile::new("tdr");
    let prepared = editor.prepare_result_archive_save(&run.id)?;
    workspace.finish_result_archive_save(&prepared, &saved.0)?;
    let reopened = open(&mut Workspace::default(), &saved.0)?
        .result
        .ok_or("Missing reopened page")?;
    let archive = reopened.archive.ok_or("Missing archive")?;
    let curves = &archive.plots[0].curves;
    assert_eq!(curves[0].markers, Some(markers));
    assert_eq!(curves[1].markers, Some(markers));
    Ok(())
}
