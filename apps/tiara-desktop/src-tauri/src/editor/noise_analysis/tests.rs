use super::*;
use crate::editor::Edit;
use tiara_circuit::schematic_document::{NoteKind, Pin, Point, WireKind};
use tiara_simulation::noise::NoiseDiagram;

const TITLES: [&str; 4] = [
    "Output Noise",
    "Input Noise",
    "Total Noise",
    "Signal to Noise",
];

fn divider_with_output() -> Editor {
    let mut editor = Editor::default();
    editor.example();
    editor.sheet.place_pinned(
        "Output",
        Point::new(44, 12),
        vec![Pin::new("1", Point::new(0, 0))],
    );
    editor
}

#[test]
fn noise_dialog_validates_before_accepting_and_is_bound_to_its_source() -> Result<(), String> {
    let mut editor = divider_with_output();
    let dialog = editor.open_noise_analysis()?;
    assert!((dialog.settings.signal()? - 0.001).abs() < 1e-15);
    let mut settings = dialog.settings.clone();
    settings.start_frequency = "10meg".into();
    assert!(
        editor
            .accept_noise_analysis(&dialog.session, settings)
            .is_err()
    );
    assert_eq!(editor.analysis_settings.noise, dialog.settings);
    assert!(editor.take_noise_analysis(&dialog.session).is_err());
    editor.cancel_noise_analysis(&dialog.session);
    assert!(
        editor
            .accept_noise_analysis(&dialog.session, dialog.settings)
            .is_err()
    );

    let dialog = editor.open_noise_analysis()?;
    editor.accept_noise_analysis(&dialog.session, dialog.settings)?;
    editor.new_document();
    assert!(editor.take_noise_analysis(&dialog.session).is_err());
    assert!(editor.analysis_status().pages.is_empty());
    Ok(())
}

#[test]
fn accepted_noise_publishes_all_pages_and_repeats_using_the_shared_settings() -> Result<(), String>
{
    let mut editor = divider_with_output();
    let dialog = editor.open_noise_analysis()?;
    let settings = NoiseSettings {
        start_frequency: "20".into(),
        end_frequency: "200".into(),
        points: "2".into(),
        signal_amplitude: "2".into(),
        diagrams: vec![
            NoiseDiagram::SignalToNoise,
            NoiseDiagram::Input,
            NoiseDiagram::Total,
            NoiseDiagram::Output,
        ],
    };
    editor.accept_noise_analysis(&dialog.session, settings.clone())?;
    let request = editor.take_noise_analysis(&dialog.session)?;
    assert!(editor.take_noise_analysis(&dialog.session).is_err());
    let prepared = editor.prepare_analysis(request)?;
    let pages = prepared.execute_pages()?;
    assert_eq!(
        pages
            .iter()
            .map(|page| page.title.as_str())
            .collect::<Vec<_>>(),
        TITLES
    );
    let thermal = (4.0_f64 * 1.380_649e-23 * 300.15 * 500.0).sqrt();
    assert!((pages[0].table.rows[0][1] / thermal - 1.0).abs() < 1e-10);
    assert!((pages[1].table.rows[0][1] / (thermal * 2.0) - 1.0).abs() < 1e-10);
    assert!((pages[2].table.rows[2][1] / (thermal * 180.0_f64.sqrt()) - 1.0).abs() < 1e-10);
    let status = editor
        .finish_analysis_pages(&prepared, pages)?
        .ok_or("Missing noise page")?;
    assert_eq!(status.title, "Signal to Noise");
    assert!(editor.analysis_status().repeat_noise);
    let repeated = editor.prepare_analysis(AnalysisRequest::Repeat)?;
    let pages = repeated.execute_pages()?;
    assert_eq!(pages[3].table.rows, status.table.rows);
    editor.finish_analysis_pages(&repeated, pages)?;
    assert_eq!(editor.analysis_status().pages.len(), 8);
    assert_eq!(editor.open_noise_analysis()?.settings, settings);

    let prepared = editor.prepare_analysis(AnalysisRequest::Repeat)?;
    let pages = prepared.execute_pages()?;
    editor.sheet.place_pinned("R", Point::new(99, 99), vec![]);
    assert!(editor.finish_analysis_pages(&prepared, pages).is_err());
    assert_eq!(editor.analysis_status().pages.len(), 8);
    Ok(())
}

#[test]
fn snr_table_serializes_both_limits_and_undefined_ratios_without_plotting_them()
-> Result<(), String> {
    let mut editor = divider_with_output();
    for (signal, first) in [("0", "Undefined"), ("1m", "+∞")] {
        let prepared = editor.prepare_analysis(AnalysisRequest::Noise {
            settings: NoiseSettings {
                points: "2".into(),
                signal_amplitude: signal.into(),
                diagrams: vec![NoiseDiagram::SignalToNoise],
                ..NoiseSettings::default()
            },
        })?;
        let run = prepared.execute_pages()?.remove(0);
        let json = serde_json::to_value(run).map_err(|error| error.to_string())?;
        let rows = &json["table"]["rows"];
        let points = &json["plots"][0]["curves"][0]["points"];
        assert_eq!(rows[0][1], first);
        assert!(points[0].is_null());
        if signal == "0" {
            assert_eq!(rows[1][1], "−∞");
            assert!(points[1].is_null());
        } else {
            assert!(rows[1][1].is_number());
            assert_eq!(points[1][1], rows[1][1]);
        }
    }
    Ok(())
}

#[test]
fn empty_noise_selection_leaves_the_existing_page_active() -> Result<(), String> {
    let mut editor = divider_with_output();
    let op = editor.prepare_analysis(AnalysisRequest::OperatingPoint)?;
    let previous = editor.finish_analysis(&op, op.execute()?)?;
    let batch = editor.prepare_analysis(AnalysisRequest::Noise {
        settings: NoiseSettings {
            diagrams: Vec::new(),
            ..NoiseSettings::default()
        },
    })?;
    let pages = batch.execute_pages()?;
    assert!(pages.is_empty());
    assert!(editor.finish_analysis_pages(&batch, pages)?.is_none());
    let status = editor.analysis_status();
    assert_eq!(
        status.result.ok_or("Previous result was lost")?.id,
        previous.id
    );
    assert_eq!(status.pages.len(), 1);
    Ok(())
}

#[test]
fn native_noise_dialog_runs_repeats_and_rejects_multiple_saved_inputs() -> Result<(), String> {
    let fixture = |name: &str| std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join(name);
    let mut editor = Editor::default();
    editor.open(&fixture("meters/phasors.tsc"))?;
    let dialog = editor.open_noise_analysis()?;
    let settings = NoiseSettings {
        start_frequency: "20".into(),
        end_frequency: "20k".into(),
        points: "100".into(),
        diagrams: vec![NoiseDiagram::Output, NoiseDiagram::Input],
        ..dialog.settings
    };
    editor.accept_noise_analysis(&dialog.session, settings)?;
    let request = editor.take_noise_analysis(&dialog.session)?;
    for request in [request, AnalysisRequest::Repeat] {
        let prepared = editor.prepare_analysis(request)?;
        let pages = prepared.execute_pages()?;
        assert_eq!(pages.len(), 2);
        assert_eq!(pages[0].table.rows.len(), 101);
        let expected = (4.0_f64 * 1.380_649e-23 * 300.15 * 2200.0).sqrt();
        let column = pages[1]
            .table
            .columns
            .iter()
            .position(|name| name.starts_with("VC "))
            .ok_or("Missing capacitor probe")?;
        assert!((pages[1].table.rows[0][column] / expected - 1.0).abs() < 1e-8);
        editor.finish_analysis_pages(&prepared, pages)?;
        assert!(editor.can_repeat_noise());
        assert!(!editor.snapshot().modified);
    }
    editor.open(&fixture("analog/dual-noise.tsc"))?;
    let error = editor.open_noise_analysis().unwrap_err();
    assert!(error.contains("Noise Analysis inputs"), "{error}");
    Ok(())
}

#[test]
fn inserted_output_marker_runs_through_the_tauri_noise_dialog() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.example();
    editor.edit(Edit::AnalysisMarker {
        kind: NoteKind::Output,
        at: Point::new(44, 12),
        reference: Point::new(12, 12),
    })?;
    let dialog = editor.open_noise_analysis()?;
    editor.accept_noise_analysis(&dialog.session, dialog.settings)?;
    let request = editor.take_noise_analysis(&dialog.session)?;
    let prepared = editor.prepare_analysis(request)?;
    let pages = prepared.execute_pages()?;
    let result = editor
        .finish_analysis_pages(&prepared, pages)?
        .ok_or("Missing marker result page.")?;
    assert_eq!(result.engine, "Built-in solver");
    assert_eq!(result.table.columns[1], "Out1 [V/√Hz]");
    let expected = (4.0_f64 * 1.380_649e-23 * 300.15 * 500.0).sqrt();
    assert!((result.table.rows[0][1] / expected - 1.0).abs() < 1e-10);
    Ok(())
}

#[test]
fn installed_voltmeter_placement_runs_through_the_tauri_noise_dialog() -> Result<(), String> {
    use tiara_circuit::{component_registry, symbol_library::SymbolLibrary};

    let Some(installation) = std::env::var_os("TIARA_TINA_HOME").map(std::path::PathBuf::from)
    else {
        return Ok(());
    };
    let registry =
        component_registry::Registry::read(&installation.join(component_registry::REGISTRY_FILE));
    let entry = registry
        .groups()
        .iter()
        .flat_map(|group| &group.entries)
        .find(|entry| entry.code == 5 && entry.handler == "TVoltageMeter")
        .ok_or("The installed catalogue has no stock voltmeter.")?;
    let mut editor = Editor {
        symbols: SymbolLibrary::at(Some(installation)),
        ..Editor::default()
    };
    editor.example();
    editor.place_component(entry, Point::new(72, 22))?;
    let meter = editor
        .sheet
        .document()
        .parts()
        .last()
        .ok_or("Voltmeter was not placed.")?;
    let label = meter.label.clone();
    let terminals = meter.pin_places();
    let &[(_, positive), (_, reference)] = terminals.as_slice() else {
        return Err("The installed voltmeter needs two terminals.".into());
    };
    editor
        .sheet
        .draw_wire(Point::new(44, 12), positive, WireKind::Wire);
    editor
        .sheet
        .draw_wire(Point::new(12, 12), reference, WireKind::Wire);
    let dialog = editor.open_noise_analysis()?;
    editor.accept_noise_analysis(&dialog.session, dialog.settings)?;
    let request = editor.take_noise_analysis(&dialog.session)?;
    let prepared = editor.prepare_analysis(request)?;
    let pages = prepared.execute_pages()?;
    let result = editor
        .finish_analysis_pages(&prepared, pages)?
        .ok_or("Missing voltmeter result page.")?;
    assert_eq!(result.engine, "Built-in solver");
    assert_eq!(result.table.columns[1], format!("{label} [V/√Hz]"));
    let expected = (4.0_f64 * 1.380_649e-23 * 300.15 * 500.0).sqrt();
    assert!((result.table.rows[0][1] / expected - 1.0).abs() < 1e-10);
    Ok(())
}
