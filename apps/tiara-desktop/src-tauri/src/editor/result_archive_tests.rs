use tiara_core::diagram_axis::AxisRange;
use tiara_core::diagram_persistence::tdr::{
    AxisMode, ChartAxisFormatting, DigitalBusTransition, DigitalState, NewChartAxis,
    NewChartCoordinates, NewChartCurve, NewChartPage, NewDigitalChannel, NewDigitalSamples,
};

use super::*;
use crate::ResultPageAction;
use crate::editor::output_path_tests::TestFile;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[path = "../../../../../tests/fixtures/diagrams.rs"]
pub(in crate::editor) mod diagrams;

pub(super) fn write_archive(bytes: &[u8]) -> std::io::Result<TestFile> {
    let file = TestFile::new("tdr");
    std::fs::write(&file.0, bytes)?;
    Ok(file)
}

#[test]
fn archive_colors_distinguish_rgb_and_system_palette_indices() {
    assert_eq!(display_color(0x0033_2211).as_deref(), Some("#112233"));
    assert_eq!(colorref(0x00ff_ffff), Some(0x00ff_ffff));
    assert_eq!(colorref(0x0100_0000), None);
    assert_eq!(colorref(0x8000_001f), None);
    for value in [0x8000_0000, 0x8000_001e] {
        assert_eq!(colorref(value).is_some(), cfg!(windows));
    }
}

#[test]
fn shared_sweep_keeps_one_coordinate_id_and_all_native_axis_pairs() -> TestResult {
    let bytes = diagrams::annotated()?;
    let source = tdr::decode(&bytes)?;
    let pages = source.chart_pages()?;
    let group = &pages[0].coordinates[0];
    let runs = prepare_pages(PathBuf::from("bindings.tdr"), bytes.clone())?;
    let archive = runs[0].archive.as_ref().ok_or("Missing saved plots")?;
    assert_eq!(archive.plots.len(), 3);
    let pairs: Vec<_> = group.axes[1..]
        .iter()
        .map(|axis| [group.axes[0].id, axis.id])
        .collect();
    assert_eq!(archive.plots[0].grid_axes, pairs);
    for (index, plot) in archive.plots.iter().enumerate() {
        let view = serde_json::to_value(plot)?;
        assert_eq!(view["nativeGroup"], group.id);
        if index == 0 {
            assert_eq!(view["gridAxes"], serde_json::to_value(&pairs)?);
        }
        assert_eq!(view["xAxis"], group.axes[0].id);
        assert_eq!(view["yAxis"], group.axes[index + 1].id);
        assert_eq!(view["xSuffix"], "s)");
        assert_eq!(view["ySuffix"], "V)");
        assert_eq!(view["xRange"], serde_json::json!([0.0, 1.0]));
        assert_eq!(view["yRange"], serde_json::json!([-3.0, 3.0]));
        assert!(plot.saved_rows.is_empty());
        for curve in &plot.curves {
            let original = &group.curves[curve.native_order];
            assert_eq!(original.x_axis, plot.axes.x_axis);
            assert_eq!(Some(original.y_axis), plot.axes.y_axis);
        }
    }
    Ok(())
}

#[test]
fn coordinate_systems_retain_saved_order_and_frequency_limits() -> TestResult {
    let bytes = diagrams::sweep(&[CurveView::Amplitude, CurveView::Phase])?;
    let source = tdr::decode(&bytes)?;
    let pages = source.chart_pages()?;
    let runs = prepare_pages(PathBuf::from("response.tdr"), bytes.clone())?;
    let plots = &runs[0].archive.as_ref().ok_or("Missing saved plots")?.plots;
    assert_eq!(plots.len(), 2);
    assert_ne!(plots[0].coordinate_id, plots[1].coordinate_id);
    for (index, plot) in plots.iter().enumerate() {
        let group = &pages[0].coordinates[index];
        assert_eq!(plot.coordinate_id, group.id);
        assert_eq!(plot.axes.x_axis, group.axes[0].id);
        assert!(plot.axes.logarithmic);
        assert_eq!(
            plot.axes.x_range.map(|r| r.map(f64::to_bits)),
            Some([100_f64, 6100.0].map(f64::to_bits))
        );
    }
    Ok(())
}

#[test]
fn restores_axis_formatting_from_a_transient_archive() -> TestResult {
    let runs = prepare_pages(PathBuf::from("ramp.tdr"), diagrams::transient()?)?;
    let archive = runs[0].archive.as_ref().ok_or("Missing saved plots")?;
    let plot = &archive.plots[0];
    let formatting = &plot.axes.x_formatting;
    assert_eq!(formatting.number_format, AxisNumberFormat::Engineering);
    assert_eq!(formatting.divisions, 4);
    assert_eq!(formatting.precision, 2);
    assert_eq!(formatting.divide_by_factor.to_bits(), 1.0_f64.to_bits());
    assert_eq!(formatting.axis_font.family, "Arial");
    assert_eq!(formatting.axis_font.size_points, 12);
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
    assert_eq!(projected["yFormatting"]["numberFont"]["sizePoints"], 12);
    Ok(())
}

#[test]
fn opens_clock_with_held_transition_data_and_original_provenance() -> TestResult {
    let mut editor = Editor::default();
    let file = write_archive(&diagrams::digital()?)?;
    let path = file.0.clone();
    let (prepared, pages) = editor.prepare_result_archive().read(path.clone())?;
    let status = editor.finish_result_archive(&prepared, pages)?;
    let run = status.result.ok_or("Clock has no active result")?;
    let archive = run.archive.ok_or("Clock has no archived result data")?;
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
        [(0.0, "0"), (0.25, "1"), (0.5, "0"), (0.75, "1")].map(|(time, value)| DigitalEvent {
            time,
            value: value.into(),
        });
    assert!(events.contains(&expected.as_slice()));
    assert!(
        events.contains(
            &[DigitalEvent {
                time: 0.0,
                value: "1".into()
            }]
            .as_slice()
        )
    );
    Ok(())
}

#[test]
fn preserves_bus_order_filter_and_exact_timestamp_states() {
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
    let (members, events) = bus_events(Some(b"LSB,MSB,"), bus());
    assert_eq!(members, ["MSB", "LSB"]);
    assert_eq!(
        events,
        [(0.0, "10"), (0.25, "ZX"), (0.25, "\\?")].map(|(time, value)| DigitalEvent {
            time,
            value: value.into()
        })
    );
    let (members, events) = bus_events(None, bus());
    assert_eq!(members, ["MSB"]);
    assert_eq!(events[1].value, "Z");
    assert_eq!(bus_events(Some(b""), bus()).0, ["MSB", "LSB"]);
}

fn bus_archive(page: NewChartPage<'_>) -> std::io::Result<Vec<u8>> {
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
    tdr::encode_charts(&[provider.as_object()], &[page])
}

#[test]
fn opens_newly_encoded_bus_in_the_tauri_results_workbench() -> TestResult {
    let bytes = bus_archive(bus_page())?;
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
    assert_eq!(
        lanes[0].pen,
        DisplayPen {
            color: Some("#563412".into()),
            line_style: PenStyle::Dot,
            line_width: 3,
        }
    );
    assert_eq!(lanes[0].members, ["MSB", "LSB"]);
    assert_eq!(
        lanes[0]
            .bus
            .as_ref()
            .map(|options| options.checked.as_slice()),
        Some([true, false].as_slice())
    );
    assert_eq!(
        lanes[0].events,
        [(0.0, "10"), (0.25, "ZX"), (0.25, "\\?")].map(|(time, value)| DigitalEvent {
            time,
            value: value.into()
        })
    );
    Ok(())
}

fn lane_presentation(lane: &DigitalLane) -> serde_json::Result<crate::AxisPresentation> {
    let fields = serde_json::to_value(lane)?;
    let mut previous = fields["yFormatting"].clone();
    previous["lower"] = 0.into();
    previous["upper"] = 1.into();
    previous["scale"] = "linear".into();
    previous["manualScale"] = true.into();
    previous["title"] = format!("{}{}", lane.caption, lane.unit_suffix).into();
    serde_json::from_value(previous)
}

#[test]
fn digital_lane_axis_saves_only_its_native_axis_and_keeps_raw_bus_states() -> TestResult {
    let mut page = bus_page();
    let group = &mut page.coordinates[0];
    group.axes[1].unit_suffix = b" [bit]";
    group.axes[1].saved_range = AxisRange::new(-1.0, 2.0);
    group.axes.push(group.axes[1]);
    group.curves.push(NewChartCurve {
        axes: [0, 2],
        member_selector: Some(b"LSB,"),
        ..group.curves[0]
    });
    let bytes = bus_archive(page)?;
    let source = write_archive(&bytes)?;
    let mut workspace = crate::Workspace::default();
    let editor = workspace.active_mut();
    let (owner, pages) = editor.prepare_result_archive().read(source.0.clone())?;
    let run = editor
        .finish_result_archive(&owner, pages)?
        .result
        .ok_or("Missing page")?;
    let plot = &run.archive.as_ref().ok_or("Missing archive")?.plots[0];
    let lanes = plot.digital.as_ref().ok_or("Missing lanes")?;
    assert_eq!(lanes[0].name, lanes[1].name);
    assert_ne!(lanes[0].y_axis, lanes[1].y_axis);
    let lane = &lanes[1];
    let fields = serde_json::to_value(lane)?;
    assert_eq!(fields["unitSuffix"], " [bit]");
    assert_eq!(fields["captionFont"], fields["yFormatting"]["axisFont"]);
    let axis = serde_json::from_value(serde_json::json!({"lane": fields["yAxis"]}))?;
    let previous = lane_presentation(lane)?;
    let mut next = previous.clone();
    next.title = "Data Δ [bit]".into();
    next.axis_font.bold = true;
    next.axis_font.size_points = 16;
    next.number_font.italic = true;
    next.number_font.color = Some("#123456".into());
    let mut invalid = next.clone();
    invalid.upper = 5.0;
    assert!(
        editor
            .stage_result_archive_axis(&run.id, 0, axis, &previous, invalid)
            .is_err()
    );
    let time = ArchiveAxis::Lane(plot.axes.x_axis);
    assert!(
        editor
            .stage_result_archive_axis(&run.id, 0, time, &previous, next.clone())
            .is_err()
    );
    editor.stage_result_archive_axis(&run.id, 0, axis, &previous, next.clone())?;
    assert!(
        editor
            .stage_result_archive_axis(&run.id, 0, axis, &previous, previous.clone())
            .is_err()
    );
    let prepared = editor.prepare_result_archive_save(&run.id)?;
    let output = TestFile::new("tdr");
    workspace.finish_result_archive_save(&prepared, &output.0)?;

    let saved = std::fs::read(&output.0)?;
    let before = tdr::decode(&bytes)?;
    let after = tdr::decode(&saved)?;
    assert_eq!(before.objects.len(), after.objects.len());
    for (old, new) in before.objects.iter().zip(&after.objects) {
        if !matches!(old.kind, ObjectKind::PageItem { id, .. } if id == lane.y_axis) {
            assert_eq!(old, new);
        }
    }
    let mut reader = Editor::default();
    let (owner, pages) = reader.prepare_result_archive().read(output.0.clone())?;
    let result = reader
        .finish_result_archive(&owner, pages)?
        .result
        .ok_or("Missing page")?;
    let archive = result.archive.ok_or("Missing archive")?;
    let reopened = archive.plots[0].digital.as_ref().ok_or("Missing lanes")?;
    assert_eq!(lane_presentation(&reopened[1])?, next);
    assert_eq!(reopened[1].caption, "Data Δ");
    assert_eq!(reopened[1].unit_suffix, " [bit]");
    assert_eq!(reopened[1].events, lane.events);
    assert_eq!(reopened[1].members, lane.members);
    assert_eq!(reopened[1].source_name, lane.source_name);
    assert_eq!(reopened[0].name, lanes[0].name);
    Ok(())
}

#[test]
fn digital_lane_axis_keeps_empty_caption_distinct_from_the_source_name() -> TestResult {
    let mut page = bus_page();
    page.coordinates[0].axes[1].unit_suffix = b" [bit]";
    let file = write_archive(&bus_archive(page)?)?;
    let mut workspace = crate::Workspace::default();
    let editor = workspace.active_mut();
    let (owner, pages) = editor.prepare_result_archive().read(file.0.clone())?;
    let run = editor
        .finish_result_archive(&owner, pages)?
        .result
        .ok_or("Missing page")?;
    let plot = &run.archive.as_ref().ok_or("Missing archive")?.plots[0];
    let lane = &plot.digital.as_ref().ok_or("Missing lanes")?[0];
    let axis = ArchiveAxis::Lane(lane.y_axis);
    let initial = lane_presentation(lane)?;
    let mut cleared = initial.clone();
    cleared.title.clear();
    editor.stage_result_archive_axis(&run.id, 0, axis, &initial, cleared.clone())?;
    let mut edited = cleared.clone();
    edited.number_font.underline = true;
    editor.stage_result_archive_axis(&run.id, 0, axis, &cleared, edited.clone())?;
    let prepared = editor.prepare_result_archive_save(&run.id)?;
    let result = workspace
        .finish_result_archive_save(&prepared, &file.0)?
        .result
        .ok_or("Missing saved page")?;
    let saved = result.archive.ok_or("Missing saved archive")?;
    let reopened = &saved.plots[0].digital.as_ref().ok_or("Missing lanes")?[0];
    assert!(reopened.caption.is_empty());
    assert!(reopened.unit_suffix.is_empty());
    assert_eq!(reopened.name, "Bus");
    assert_eq!(lane_presentation(reopened)?, edited);
    Ok(())
}

#[test]
fn digital_lane_axis_rejects_an_ambiguous_shared_axis() -> TestResult {
    let mut page = bus_page();
    let group = &mut page.coordinates[0];
    group.curves.push(NewChartCurve {
        member_selector: Some(b"LSB,"),
        ..group.curves[0]
    });
    let file = write_archive(&bus_archive(page)?)?;
    let mut editor = Editor::default();
    let (owner, pages) = editor.prepare_result_archive().read(file.0.clone())?;
    let run = editor
        .finish_result_archive(&owner, pages)?
        .result
        .ok_or("Missing page")?;
    let plot = &run.archive.as_ref().ok_or("Missing archive")?.plots[0];
    let lanes = plot.digital.as_ref().ok_or("Missing lanes")?;
    assert!(lanes.iter().all(|lane| lane.shared_axis));
    let axis = ArchiveAxis::Lane(lanes[0].y_axis);
    let previous = lane_presentation(&lanes[0])?;
    let mut next = previous.clone();
    next.title = "Ambiguous".into();
    assert!(
        editor
            .stage_result_archive_axis(&run.id, 0, axis, &previous, next)
            .is_err()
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
    let file = write_archive(&diagrams::digital()?)?;
    let path = file.0.clone();
    let (prepared, pages) = editor.prepare_result_archive().read(path.clone())?;
    let first = editor.finish_result_archive(&prepared, pages)?;
    assert_eq!(
        first
            .pages
            .iter()
            .map(|page| page.name.as_str())
            .collect::<Vec<_>>(),
        ["Stimulus", "Response"]
    );
    let active = first.result.ok_or("Missing active page")?;
    assert_eq!(active.title, "Response");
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
        "Stimulus"
    );
    Ok(())
}

#[test]
fn projects_all_native_layouts_and_labels_for_tauri() -> TestResult {
    let archives = diagrams::corpus()?;
    assert_eq!(archives.len(), 8 + 4 * 4 * 4 * 2 * 2);
    let mut labels = 0;
    for (index, bytes) in archives.into_iter().enumerate() {
        let expected = tdr::decode(&bytes)?.chart_text()?.len();
        let runs = prepare_pages(PathBuf::from(format!("chart-{index}.tdr")), bytes)?;
        let count = runs
            .iter()
            .filter_map(|run| run.archive.as_ref())
            .flat_map(|archive| &archive.plots)
            .map(|p| p.saved_text.len())
            .sum::<usize>();
        assert_eq!(count, expected, "chart {index}");
        labels += count;
    }
    assert_eq!(labels, 2 + 2 + 1 + 256);
    Ok(())
}

#[test]
fn tdr_ports_preserve_native_records_and_reject_an_unrelated_page() -> TestResult {
    let source = diagrams::transient()?;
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
    let source = diagrams::comparison()?;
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
    assert_eq!(labels[0]["body"], "Dense");
    assert_eq!(labels[1]["body"], "Sparse");
    assert_eq!(labels[0]["dotted"], true);
    let anchor = labels[0]["anchor"].as_u64().ok_or("Missing text anchor")?;
    assert_eq!(plot.curves[usize::try_from(anchor)?].native_curve, 16);
    let mut bytes = Vec::new();
    Tdr.export(second, &mut bytes)?;
    assert_eq!(bytes, source);
    Ok(())
}

#[test]
fn maps_text_style_colorref_and_curve_positions_before_ipc() -> TestResult {
    let source = diagrams::annotated()?;
    let runs = Tdr.import(&source)?;
    let archive = runs[0].archive.as_ref().ok_or("Missing saved plots")?;
    // Curves 12 and 16 share axes 5 and 8, distinct from the first plot.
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
    assert_eq!(plot.curves[index].native_curve, 16);
    assert_eq!(label["font"]["color"], "#008000");
    assert_eq!(label["font"]["sizePoints"], 12);
    assert_eq!(label["body"], "Load B");
    assert_eq!(label["background"], "#ffffff");
    assert_eq!(label["border"], true);
    assert_eq!(label["curvePosition"], true);
    assert!((label["position"][1].as_f64().ok_or("Missing Y")? - 0.75).abs() < 1e-12);
    assert!((label["pointTo"][1].as_f64().ok_or("Missing target")? - 1.25).abs() < 1e-12);
    Ok(())
}

#[test]
fn bus_settings_stay_on_the_first_selected_lane_and_preserve_every_transition() -> TestResult {
    let mut page = bus_page();
    let group = &mut page.coordinates[0];
    group.axes.push(group.axes[1]);
    group.curves.push(NewChartCurve {
        axes: [0, 2],
        member_selector: Some(b"LSB,"),
        ..group.curves[0]
    });
    let bytes = bus_archive(page)?;
    let source = write_archive(&bytes)?;
    let mut workspace = crate::Workspace::default();
    let editor = workspace.active_mut();
    let (owner, pages) = editor.prepare_result_archive().read(source.0.clone())?;
    let run = editor
        .finish_result_archive(&owner, pages)?
        .result
        .ok_or("Missing page")?;
    let archive = run.archive.as_ref().ok_or("Missing archive")?;
    let lanes = archive.plots[0].digital.as_ref().ok_or("Missing lanes")?;
    let lane = &lanes[1];
    let previous: crate::CurvePresentation = serde_json::from_value(serde_json::json!({
        "title": lane.name, "color": lane.pen.color, "lineStyle":lane.pen.line_style,
        "lineWidth":lane.pen.line_width, "visible":true, "selectedChannels":[], "bus":lane.bus
    }))?;
    let mut next = previous.clone();
    next.bus = Some(BusDisplay {
        numbers: 3,
        checked: vec![true, true],
    });
    let mut invalid = next.clone();
    invalid.line_width = 5;
    invalid.visible = false;
    invalid.bus = Some(BusDisplay {
        numbers: 1,
        checked: vec![false],
    });
    assert!(
        editor
            .stage_result_archive_pens(&run.id, 0, &[1], &previous, invalid)
            .is_err()
    );
    editor.stage_result_archive_pens(&run.id, 0, &[1, 0], &previous, next.clone())?;
    assert!(
        editor
            .stage_result_archive_pens(&run.id, 0, &[1], &previous, next.clone())
            .is_err()
    );
    let mut filtered = next.clone();
    filtered.bus = Some(BusDisplay {
        numbers: 2,
        checked: vec![true, false],
    });
    editor.stage_result_archive_pens(&run.id, 0, &[1], &next, filtered.clone())?;
    let output = TestFile::new("tdr");
    let prepared = editor.prepare_result_archive_save(&run.id)?;
    workspace.finish_result_archive_save(&prepared, &output.0)?;
    let saved = std::fs::read(&output.0)?;
    let reopened = prepare_pages(output.0.clone(), saved.clone())?;
    let plot = &reopened[0]
        .archive
        .as_ref()
        .ok_or("Missing reopened page")?
        .plots[0];
    assert!(plot.saved_hidden.is_empty());
    let after = plot.digital.as_ref().ok_or("Missing reopened buses")?;
    assert_eq!(after[0].bus, lanes[0].bus);
    assert_eq!(after[1].bus, filtered.bus);
    assert_eq!(after[1].events, lane.events);
    assert_eq!(after[1].pen, lane.pen);
    let original = tdr::decode(&bytes)?;
    let changed = tdr::decode(&saved)?;
    for (old, new) in original.objects.iter().zip(&changed.objects) {
        if matches!(old.kind, ObjectKind::Provider { .. }) {
            assert_eq!(old, new);
        }
    }
    Ok(())
}
