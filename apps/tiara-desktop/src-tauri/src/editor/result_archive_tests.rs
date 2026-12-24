use tiara_core::diagram_axis::AxisRange;
use tiara_core::diagram_persistence::tdr::{
    AxisMode, ChartAxisFormatting, DigitalBusTransition, DigitalState, NewChartAxis,
    NewChartCoordinates, NewChartCurve, NewChartPage, NewDigitalChannel, NewDigitalSamples,
};

use super::*;
use crate::ResultPageAction;
use crate::editor::output_path_tests::TestFile;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn examples() -> PathBuf {
    Path::new(env!("TIARA_EXAMPLES")).to_path_buf()
}

#[test]
fn restores_axis_formatting_from_a_real_transient_archive() -> TestResult {
    let path = examples().join("MEAS/RLC_1_meas_transient_1.tdr");
    let runs = prepare_pages(path.clone(), std::fs::read(path)?)?;
    let archive = runs[0].archive.as_ref().ok_or("Missing saved plots")?;
    let plot = &archive.plots[0];
    let formatting = &plot.axes.x_formatting;
    assert_eq!(formatting.number_format, AxisNumberFormat::Engineering);
    assert_eq!(formatting.divisions, 4);
    assert_eq!(formatting.precision, 2);
    assert_eq!(formatting.divide_by_factor.to_bits(), 1.0_f64.to_bits());
    assert_eq!(formatting.axis_font.family, "Arial");
    assert_eq!(formatting.axis_font.size_points, 2);
    assert!(!formatting.axis_font.italic);
    assert!(formatting.number_font.italic);
    assert_eq!(
        plot.axes
            .y_formatting
            .as_ref()
            .ok_or("Missing voltage axis")?
            .divisions,
        4
    );
    let projected = serde_json::to_value(plot)?;
    assert_eq!(projected["xFormatting"]["numberFormat"], "engineering");
    assert_eq!(projected["yFormatting"]["numberFont"]["sizePoints"], 2);
    Ok(())
}

#[test]
fn opens_full_adder_with_held_transition_data_and_original_provenance() -> TestResult {
    let mut editor = Editor::default();
    let path = examples()
        .join("MEAS/Analog Digital/Digital Circuits/TC-01040100 Full adder_meas_digital_1.tdr");
    let (prepared, pages) = editor.prepare_result_archive().read(path.clone())?;
    let status = editor.finish_result_archive(&prepared, pages)?;
    let run = status.result.ok_or("Full adder has no active result")?;
    let archive = run
        .archive
        .ok_or("Full adder has no archived result data")?;
    assert_eq!(archive.path.as_deref(), Some(path.as_path()));
    assert_eq!(archive.bytes.as_ref(), std::fs::read(path)?);
    assert!(archive.native_page > 0);
    let events = archive
        .plots
        .iter()
        .filter_map(|plot| plot.digital.as_ref())
        .flatten()
        .map(|lane| lane.events.as_slice())
        .collect::<Vec<_>>();
    let expected =
        [(0.0, "0"), (0.2, "1"), (0.4, "0"), (0.6, "1")].map(|(time, value)| DigitalEvent {
            time,
            value: value.into(),
        });
    assert!(events.contains(&expected.as_slice()));
    assert!(
        events.contains(
            &[DigitalEvent {
                time: 0.0,
                value: "0".into()
            }]
            .as_slice()
        )
    );
    Ok(())
}

#[test]
fn preserves_bus_order_filter_and_exact_timestamp_states() {
    let font = || {
        project_font(ChartFont {
            family: b"Arial",
            color: 0,
            size_points: 10,
            style_flags: 0,
        })
    };
    let pen = || {
        ChartPen {
            color: 0x0012_3456,
            style: 2,
            width: 3,
        }
        .into()
    };
    let bus = || DigitalBus {
        name: "Bus".into(),
        selector: b"MSB,".to_vec(),
        members: vec!["LSB".into(), "MSB".into()],
        transitions: vec![
            DigitalBusTransition {
                time: 0.0,
                states: vec![DigitalState::Low, DigitalState::High],
            },
            DigitalBusTransition {
                time: 0.25,
                states: vec![DigitalState::Indeterminate, DigitalState::HighImpedance],
            },
            DigitalBusTransition {
                time: 0.25,
                states: vec![DigitalState::Unavailable, DigitalState::Other(5)],
            },
        ],
    };
    let lane = bus_lane("Bus".into(), Some(b"LSB,MSB,"), bus(), pen(), font());
    assert_eq!(
        lane.pen,
        DisplayPen {
            color: Some("#563412".into()),
            line_style: PenStyle::Dot,
            line_width: 3,
        }
    );
    assert_eq!(lane.members, ["MSB", "LSB"]);
    assert_eq!(
        lane.events,
        [(0.0, "10"), (0.25, "ZX"), (0.25, "\\?")].map(|(time, value)| DigitalEvent {
            time,
            value: value.into()
        })
    );
    let selected = bus_lane("Bus".into(), None, bus(), pen(), font());
    assert_eq!(selected.members, ["MSB"]);
    assert_eq!(selected.events[1].value, "Z");
    assert_eq!(
        bus_lane("Bus".into(), Some(b""), bus(), pen(), font()).members,
        ["MSB", "LSB"]
    );
}

#[test]
fn opens_newly_encoded_bus_in_the_tauri_results_workbench() -> TestResult {
    let members = ["LSB".into(), "MSB".into()];
    let transitions = [
        DigitalBusTransition {
            time: 0.0,
            states: vec![DigitalState::Low, DigitalState::High],
        },
        DigitalBusTransition {
            time: 0.25,
            states: vec![DigitalState::Indeterminate, DigitalState::HighImpedance],
        },
        DigitalBusTransition {
            time: 0.25,
            states: vec![DigitalState::Unavailable, DigitalState::Other(5)],
        },
    ];
    let provider = tdr::new_digital_provider(
        1,
        &[NewDigitalChannel {
            name: "Bus",
            signal_id: 14,
            samples: NewDigitalSamples::Bus {
                members: &members,
                selector: b"",
                transitions: &transitions,
            },
        }],
    )?;
    let bytes = tdr::encode_charts(&[provider.as_object()], &[bus_page()])?;
    let file = TestFile::new("tdr");
    std::fs::write(&file.0, bytes)?;
    let mut editor = Editor::default();
    let (prepared, pages) = editor.prepare_result_archive().read(file.0.clone())?;
    let status = editor.finish_result_archive(&prepared, pages)?;
    let run = status.result.ok_or("Missing opened digital page")?;
    let archive = run.archive.ok_or("Missing opened digital archive")?;
    let lanes = archive.plots[0]
        .digital
        .as_ref()
        .ok_or("Missing opened digital lanes")?;
    assert_eq!(lanes[0].name, "Bus output");
    assert_eq!(lanes[0].members, ["MSB"]);
    assert_eq!(
        lanes[0].events,
        [(0.0, "1"), (0.25, "Z"), (0.25, "\\")].map(|(time, value)| DigitalEvent {
            time,
            value: value.into()
        })
    );
    Ok(())
}

fn bus_page() -> NewChartPage<'static> {
    let font = ChartFont {
        family: b"Arial",
        color: 0,
        size_points: 10,
        style_flags: 0,
    };
    let time = NewChartAxis {
        caption: "Time (",
        unit_suffix: b"s)",
        mode: AxisMode::Linear,
        orientation: 0,
        current_range: AxisRange::new(0.0, 0.5),
        saved_range: AxisRange::new(0.0, 0.5),
        formatting: ChartAxisFormatting {
            divisions: 4,
            number_format: 1,
            divide_by_factor: 1.0,
            precision: 2,
            caption_font: font,
            number_font: font,
        },
    };
    let bus = NewChartAxis {
        caption: "Bus output",
        unit_suffix: b"",
        orientation: 3,
        current_range: AxisRange::new(0.0, 1.0),
        saved_range: AxisRange::new(0.0, 1.0),
        ..time
    };
    NewChartPage {
        title: b"Generated digital archive",
        coordinates: vec![NewChartCoordinates {
            mode: tdr::CoordinateMode::DigitalLanes,
            axes: vec![time, bus],
            curves: vec![NewChartCurve {
                provider_id: 1,
                signal_id: 14,
                axes: [0, 1],
                view: CurveView::Digital,
                pen: ChartPen {
                    color: 0x0012_3456,
                    style: 2,
                    width: 3,
                },
                member_selector: Some(b"MSB,"),
            }],
            grids: vec![[0, 1]],
        }],
        adjust_x: false,
        adjust_y: false,
    }
}

#[test]
fn opens_all_pages_together_and_leaves_existing_pages_after_a_refusal() -> TestResult {
    let mut editor = Editor::default();
    let path = examples()
        .join("MEAS/Digital/Digital circuits/TC-01030600 Asynchronous Counter_meas_digital_1.tdr");
    let (prepared, pages) = editor.prepare_result_archive().read(path.clone())?;
    let first = editor.finish_result_archive(&prepared, pages)?;
    assert_eq!(
        first
            .pages
            .iter()
            .map(|page| page.name.as_str())
            .collect::<Vec<_>>(),
        ["DTR result10", "DTR result13"]
    );
    let active = first.result.ok_or("Missing active page")?;
    assert_eq!(active.title, "DTR result13");
    let mut truncated = std::fs::read(&path)?;
    truncated.pop();
    assert!(prepare_pages(path.clone(), truncated).is_err());
    let (_, mut duplicate) = editor.prepare_result_archive().read(path)?;
    duplicate[1].id.clone_from(&active.id);
    assert!(editor.finish_result_archive(&prepared, duplicate).is_err());
    assert_eq!(editor.analysis_status().pages.len(), 2);
    assert_eq!(
        editor
            .analysis_status()
            .result
            .ok_or("Lost active page")?
            .id,
        active.id
    );
    let first_id = first.pages[0].id.clone();
    let changed = editor.change_result_page(ResultPageAction::Activate { id: first_id })?;
    assert_eq!(
        changed.result.ok_or("Missing first page")?.title,
        "DTR result10"
    );
    Ok(())
}

#[test]
fn projects_every_repository_result_archive_for_tauri() -> TestResult {
    let mut directories = vec![examples()];
    let mut archives = 0;
    let mut labels = 0;
    let mut errors = Vec::new();
    while let Some(directory) = directories.pop() {
        for entry in std::fs::read_dir(directory)? {
            let path = entry?.path();
            if path.is_dir() {
                directories.push(path);
            } else if path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("tdr"))
            {
                let bytes = std::fs::read(&path)?;
                let expected = tdr::decode(&bytes)?.chart_text()?.len();
                match prepare_pages(path.clone(), bytes) {
                    Err(error) => errors.push(format!("{}: {error}", path.display())),
                    Ok(runs) => {
                        let count = runs
                            .iter()
                            .filter_map(|run| run.archive.as_ref())
                            .flat_map(|archive| &archive.plots)
                            .map(|p| p.saved_text.len())
                            .sum::<usize>();
                        assert_eq!(count, expected, "{}", path.display());
                        labels += count;
                    }
                }
                archives += 1;
            }
        }
    }
    assert!(archives >= 261);
    assert!(labels >= 62);
    assert!(
        errors.is_empty(),
        "{} failures:\n{}",
        errors.len(),
        errors.join("\n")
    );
    Ok(())
}
#[test]
fn tdr_ports_preserve_native_records_and_reject_an_unrelated_page() -> TestResult {
    let source = std::fs::read(examples().join("MEAS/RLC_1_meas_transient_1.tdr"))?;
    let runs = Tdr.import(&source)?;
    let mut result = runs[0].archive.clone().ok_or("missing archived page")?;
    let mut saved = Vec::new();
    Tdr.export(&result, &mut saved)?;
    assert_eq!(saved, source);
    let pages = Tdr.to_model(&Tdr.to_record(&&result)?)?;
    assert_eq!(pages.len(), runs.len());
    assert_eq!(pages[0].title, runs[0].title);
    result.native_page = u32::MAX;
    assert!(Tdr.export(&result, &mut saved).is_err());
    assert_eq!(saved, source);
    assert!(Tdr.import(&source[..source.len() - 1]).is_err());
    Ok(())
}

#[test]
fn restores_native_text_only_on_its_own_page_and_curve() -> TestResult {
    let source = std::fs::read(
        examples().join("MEAS/Analog/12 - Breadboard/Oscilloscope - TR Analysis.tdr"),
    )?;
    let runs = Tdr.import(&source)?;
    assert_eq!(runs.len(), 2);
    let first = runs[0].archive.as_ref().ok_or("Missing first page")?;
    assert!(first.plots.iter().all(|plot| plot.saved_text.is_empty()));
    let second = runs[1].archive.as_ref().ok_or("Missing second page")?;
    let plot = second
        .plots
        .iter()
        .find(|plot| !plot.saved_text.is_empty())
        .ok_or("Missing saved text")?;
    let json = serde_json::to_value(plot)?;
    let labels = &json["savedText"];
    assert_eq!(labels[0]["body"], "Analysis");
    assert_eq!(labels[1]["body"], "Measurement");
    assert_eq!(labels[0]["dotted"], true);
    let anchor = labels[0]["anchor"].as_u64().ok_or("Missing text anchor")?;
    assert_eq!(plot.curves[usize::try_from(anchor)?].native_curve, 23);
    let mut bytes = Vec::new();
    Tdr.export(second, &mut bytes)?;
    assert_eq!(bytes, source);
    Ok(())
}

#[test]
fn maps_text_style_colorref_and_curve_positions_before_ipc() -> TestResult {
    let source = std::fs::read(examples().join("IBIS/Impedance matching of TMS320C6748.tdr"))?;
    let runs = Tdr.import(&source)?;
    let archive = runs[0].archive.as_ref().ok_or("Missing saved plots")?;
    // Curves 14 and 18 share axes 5 and 8, distinct from the first plot.
    let plot = archive
        .plots
        .iter()
        .find(|p| p.axes.y_axis == Some(8))
        .ok_or("Missing linked axes")?;
    assert_eq!(plot.axes.x_axis, 5);
    assert_eq!(plot.saved_text.len(), 2);
    assert!(
        archive
            .plots
            .iter()
            .filter(|p| p.axes.y_axis != Some(8))
            .all(|p| p.saved_text.is_empty())
    );
    let json = serde_json::to_value(plot)?;
    let label = &json["savedText"][0];
    let index = usize::try_from(label["anchor"].as_u64().ok_or("Missing text anchor")?)?;
    assert_eq!(plot.curves[index].native_curve, 18);
    assert_eq!(label["font"]["color"], "#008000");
    assert_eq!(label["font"]["sizePoints"], 12);
    assert_eq!(label["body"], "R = 100 Ohm");
    assert_eq!(label["background"], "#ffffff");
    assert_eq!(label["border"], true);
    assert_eq!(label["curvePosition"], true);
    assert!((label["position"][1].as_f64().ok_or("Missing Y")? - 2. / 3.).abs() < 1e-12);
    assert!((label["pointTo"][1].as_f64().ok_or("Missing target")? - 82. / 33.).abs() < 1e-12);
    Ok(())
}
