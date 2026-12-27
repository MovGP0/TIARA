use tiara_signals::axis::{AxisRange, AxisScale};

use super::*;

mod grid;

const FREQUENCY: NewChartAxis<'_> = NewChartAxis {
    caption: "Frequency (",
    unit_suffix: b"Hz)",
    mode: AxisMode::Logarithmic,
    orientation: 0,
    current_range: AxisRange::new(100.0, 100_000.0),
    saved_range: AxisRange::new(10.0, 1_000_000.0),
    formatting: ChartAxisFormatting {
        divisions: 3,
        number_format: 1,
        divide_by_factor: 1_000.0,
        precision: 2,
        caption_font: ChartFont {
            family: b"Arial",
            color: 0x0080_0000,
            size_points: 11,
            style_flags: 1,
        },
        number_font: ChartFont {
            family: b"Cambria",
            color: 0x0000_0080,
            size_points: 9,
            style_flags: 2,
        },
    },
};

const GAIN: NewChartAxis<'_> = NewChartAxis {
    caption: "Gain Δ (",
    unit_suffix: b"dB)",
    mode: AxisMode::Decibels,
    orientation: 1,
    current_range: AxisRange::new(-30.0, 20.0),
    saved_range: AxisRange::new(-50.0, 30.0),
    ..FREQUENCY
};

const PHASE: NewChartAxis<'_> = NewChartAxis {
    caption: "Phase (",
    unit_suffix: b"deg)",
    mode: AxisMode::Linear,
    current_range: AxisRange::new(-180.0, 180.0),
    saved_range: AxisRange::new(-180.0, 180.0),
    ..GAIN
};

const PEN: ChartPen = ChartPen {
    color: 0x0030_6090,
    style: 2,
    width: 3,
};

fn curve(source: &CurveSource<'_>, view: CurveView) -> NewChartCurve<'static> {
    NewChartCurve {
        provider_id: source.provider_id,
        signal_id: source.signal_id,
        axes: [0, 1],
        view,
        pen: PEN,
        member_selector: None,
    }
}

fn provider(archive: Archive<'_>, id: u32) -> io::Result<Object<'_>> {
    archive
        .objects
        .into_iter()
        .find(|object| {
            matches!(
                object.kind,
                ObjectKind::Provider { id: candidate, .. } if candidate == id
            )
        })
        .ok_or_else(|| invalid("Missing fixture provider."))
}

#[test]
fn layout_edits_preserve_native_curve_order_opaque_records_and_other_pages() -> TestResult {
    let ac = diagrams::sweep(&[CurveView::Amplitude, CurveView::Phase])?;
    let archive = decode(&ac)?;
    let original = archive.chart_pages()?;
    let source = &original[0].coordinates[0].curves[0].source;
    let page = NewChartPage {
        title: b"Measured",
        coordinates: vec![NewChartCoordinates {
            mode: CoordinateMode::Continuous,
            axes: vec![FREQUENCY, GAIN],
            curves: vec![curve(source, CurveView::Amplitude); 3],
            grids: vec![[0, 1]],
        }],
        adjust_x: false,
        adjust_y: false,
    };
    let input = encode_charts(
        &[provider(archive, source.provider_id)?],
        &[page.clone(), page],
    )?;
    let mut before = decode(&input)?;
    before.objects.push(Object {
        kind: ObjectKind::Opaque,
        records: vec![Record {
            tag: 0x0488,
            revision: 0x28,
            payload: b"unknown",
        }],
    });
    let pages = before.chart_pages()?;
    let group = &pages[0].coordinates[0];
    let ids = group
        .curves
        .iter()
        .map(|curve| curve.id)
        .collect::<Vec<_>>();
    let row = |curves| ChartRow {
        curves,
        x: AxisEdit::default(),
        y: AxisEdit::default(),
    };
    let split = encode_layout(
        &before,
        group.id,
        &[row(vec![ids[1]]), row(vec![ids[0], ids[2]])],
    )?;
    let saved = decode(&split)?;
    let projected = saved.chart_pages()?;
    assert_eq!(projected[1], pages[1]);
    assert_eq!(saved.objects[0], before.objects[0]);
    assert_eq!(saved.objects.last(), before.objects.last());
    let edited = &projected[0].coordinates[0];
    assert_eq!(edited.axes.len(), 4);
    for (old, new) in group.curves.iter().zip(&edited.curves) {
        assert_eq!(
            (old.id, &old.source, old.pen, old.view),
            (new.id, &new.source, new.pen, new.view)
        );
    }
    assert_eq!(edited.curves[0].x_axis, edited.curves[2].x_axis);
    assert_ne!(edited.curves[0].y_axis, edited.curves[1].y_axis);
    assert_eq!(edited.axes[0].id, edited.curves[1].x_axis);
    let collected = encode_layout(&saved, group.id, &[row(ids.clone())])?;
    let merged = decode(&collected)?;
    let rebuilt = merged.chart_pages()?;
    assert_eq!(rebuilt[0].coordinates[0].axes.len(), 2);
    assert_eq!(rebuilt[1], pages[1]);
    assert_eq!(merged.objects.len(), before.objects.len());
    for bad in [
        vec![],
        vec![ids[0]],
        vec![ids[0], ids[1], ids[0]],
        vec![pages[1].coordinates[0].curves[0].id],
    ] {
        assert!(encode_layout(&before, group.id, &[row(bad)]).is_err());
    }
    Ok(())
}

fn ac_pair(other: CurveView) -> io::Result<Vec<u8>> {
    let ac = diagrams::sweep(&[CurveView::Amplitude])?;
    let archive = decode(&ac)?;
    let pages = archive.chart_pages()?;
    let source = &pages[0].coordinates[0].curves[0].source;
    let page = NewChartPage {
        title: b"AC",
        coordinates: vec![NewChartCoordinates {
            mode: CoordinateMode::Continuous,
            axes: vec![FREQUENCY, GAIN, PHASE],
            curves: vec![
                curve(source, CurveView::Amplitude),
                NewChartCurve {
                    axes: [0, 2],
                    ..curve(source, other)
                },
            ],
            grids: vec![[0, 1], [0, 2]],
        }],
        adjust_x: false,
        adjust_y: false,
    };
    encode_charts(&[provider(archive, source.provider_id)?], &[page])
}

fn ac_row(curves: Vec<u32>, mode: Option<AxisMode>) -> ChartRow<'static> {
    let range = mode.map(|mode| match mode {
        AxisMode::Decibels => AxisRange::new(-40.0, 0.0),
        AxisMode::Linear | AxisMode::Logarithmic => AxisRange::new(0.01, 1.0),
    });
    ChartRow {
        curves,
        x: AxisEdit::default(),
        y: AxisEdit {
            mode,
            current_range: range,
            saved_range: range,
            ..AxisEdit::default()
        },
    }
}

#[test]
fn explicit_ac_amplitude_mode_allows_mixed_axes_to_merge_and_split() -> TestResult {
    let bytes = ac_pair(CurveView::Amplitude)?;
    let original = decode(&bytes)?;
    let pages = original.chart_pages()?;
    let group = &pages[0].coordinates[0];
    let first = group.curves[0].id;
    let second = group.curves[1].id;
    let implicit = ac_row(vec![first, second], None);
    assert!(encode_layout(&original, group.id, &[implicit]).is_err());
    for mode in [AxisMode::Linear, AxisMode::Logarithmic, AxisMode::Decibels] {
        let row = ac_row(vec![second, first], Some(mode));
        let merged = encode_layout(&original, group.id, &[row])?;
        let archive = decode(&merged)?;
        let combined = archive.chart_pages()?;
        let result = &combined[0].coordinates[0];
        assert_eq!(result.axes.len(), 2);
        assert_eq!(result.axes[1].mode(), mode);
        assert_eq!(result.curves[0].y_axis, result.curves[1].y_axis);
        assert_eq!(archive.objects[0], original.objects[0]);
        let rows = [
            ac_row(vec![first], Some(AxisMode::Decibels)),
            ac_row(vec![second], Some(AxisMode::Logarithmic)),
        ];
        let split = encode_layout(&archive, group.id, &rows)?;
        let saved = decode(&split)?;
        assert_eq!(saved.objects[0], original.objects[0]);
        let charts = saved.chart_pages()?;
        let axes = &charts[0].coordinates[0].axes;
        assert_eq!(axes[1].mode(), AxisMode::Decibels);
        assert_eq!(axes[3].mode(), AxisMode::Logarithmic);
    }
    Ok(())
}

#[test]
fn layout_cannot_reinterpret_phase_as_amplitude_or_frequency_as_db() -> TestResult {
    let bytes = ac_pair(CurveView::Phase)?;
    let original = decode(&bytes)?;
    let pages = original.chart_pages()?;
    let group = &pages[0].coordinates[0];
    let ids = group
        .curves
        .iter()
        .map(|curve| curve.id)
        .collect::<Vec<_>>();
    for mode in [AxisMode::Linear, AxisMode::Logarithmic, AxisMode::Decibels] {
        let row = ac_row(ids.clone(), Some(mode));
        assert!(encode_layout(&original, group.id, &[row]).is_err());
    }
    let mut x = ac_row(vec![ids[0]], None);
    x.x.mode = Some(AxisMode::Decibels);
    assert!(encode_layout(&original, group.id, &[x, ac_row(vec![ids[1]], None)]).is_err());
    Ok(())
}

#[test]
fn creates_bound_analog_and_digital_charts_in_one_archive() -> TestResult {
    let ac = diagrams::sweep(&[CurveView::Amplitude, CurveView::Phase])?;
    let digital = diagrams::digital()?;
    let ac_archive = decode(&ac)?;
    let digital_archive = decode(&digital)?;
    let ac_pages = ac_archive.chart_pages()?;
    let digital_pages = digital_archive.chart_pages()?;
    let ac_source = &ac_pages[0].coordinates[0].curves[0].source;
    let digital_source = &digital_pages[1].coordinates[0].curves[0].source;
    let ac_group = |vertical, view| NewChartCoordinates {
        mode: CoordinateMode::Continuous,
        axes: vec![FREQUENCY, vertical],
        curves: vec![curve(ac_source, view)],
        grids: vec![[0, 1]],
    };
    let pages = [
        NewChartPage {
            title: b"New AC",
            coordinates: vec![
                ac_group(GAIN, CurveView::Amplitude),
                ac_group(PHASE, CurveView::Phase),
            ],
            adjust_x: false,
            adjust_y: true,
        },
        NewChartPage {
            title: b"Counter",
            coordinates: vec![NewChartCoordinates {
                mode: CoordinateMode::DigitalLanes,
                axes: digital_axes(),
                curves: vec![curve(digital_source, CurveView::Digital)],
                grids: vec![[0, 1]],
            }],
            adjust_x: false,
            adjust_y: true,
        },
    ];
    let providers = [
        provider(ac_archive, ac_source.provider_id)?,
        provider(digital_archive, digital_source.provider_id)?,
    ];
    let bytes = encode_charts(&providers, &pages)?;
    let saved = decode(&bytes)?;
    assert_eq!(saved.container_revision, 0);
    assert_eq!(saved.objects[..2], providers);
    assert_eq!(
        saved.objects[0].analog_trace(ac_source.channel)?,
        providers[0].analog_trace(ac_source.channel)?
    );
    assert_eq!(
        saved.objects[1].digital_transitions(digital_source.channel)?,
        providers[1].digital_transitions(digital_source.channel)?
    );
    let ids = saved
        .objects
        .iter()
        .filter_map(|object| object.kind.id())
        .collect::<BTreeSet<_>>();
    assert_eq!(ids, (1..=u32::try_from(saved.objects.len())?).collect());

    let charts = saved.chart_pages()?;
    let [bode, counter] = charts.as_slice() else {
        panic!("expected two generated pages")
    };
    assert_eq!(bode.title, b"New AC");
    assert_eq!(counter.title, b"Counter");
    let [gain, phase] = bode.coordinates.as_slice() else {
        panic!("expected two Bode groups")
    };
    assert_eq!(gain.curves[0].source, *ac_source);
    assert_eq!(gain.curves[0].view, CurveView::Amplitude);
    assert_eq!(phase.curves[0].view, CurveView::Phase);
    assert_eq!(gain.curves[0].pen, PEN);
    assert_eq!(gain.axes[0].scale, AxisScale::Logarithmic);
    assert_eq!(gain.axes[0].current_range, FREQUENCY.current_range);
    assert_eq!(gain.axes[0].saved_range, FREQUENCY.saved_range);
    assert_eq!(gain.axes[0].formatting, FREQUENCY.formatting);
    assert_eq!(
        gain.axes[1].caption,
        ArchiveText::Unicode(GAIN.caption.into())
    );
    assert_eq!(gain.axes[1].unit_suffix, GAIN.unit_suffix);
    assert!(gain.axes[1].decibels);
    let lane = &counter.coordinates[0];
    assert_eq!(lane.curves[0].source, *digital_source);
    assert_eq!(lane.curves[0].view, CurveView::Digital);
    assert_eq!(lane.curves[0].member_selector, Some(b"".as_slice()));
    assert_eq!(lane.axes[1].orientation, 3);
    assert_grid_bindings(&saved, [gain, phase, lane]);
    Ok(())
}

pub(super) fn digital_axes() -> Vec<NewChartAxis<'static>> {
    vec![
        NewChartAxis {
            caption: "Time (",
            unit_suffix: b"s)",
            mode: AxisMode::Linear,
            current_range: AxisRange::new(0.0, 2.0),
            saved_range: AxisRange::new(0.0, 2.0),
            ..FREQUENCY
        },
        NewChartAxis {
            caption: "Latch",
            unit_suffix: b"",
            orientation: 3,
            current_range: AxisRange::new(0.0, 1.0),
            saved_range: AxisRange::new(0.0, 1.0),
            ..PHASE
        },
    ]
}

fn assert_grid_bindings(saved: &Archive<'_>, groups: [&ChartCoordinates<'_>; 3]) {
    let grids = saved
        .objects
        .iter()
        .filter_map(|object| match object.kind {
            ObjectKind::Grid {
                coordinates, axes, ..
            } => Some((coordinates, axes)),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(grids.len(), 3);
    for (group, grid) in groups.into_iter().zip(grids) {
        let axes = [group.axes[0].id, group.axes[1].id];
        assert_eq!([group.curves[0].x_axis, group.curves[0].y_axis], axes);
        assert_eq!(grid, (group.id, axes));
    }
}

#[test]
fn rejects_invalid_chart_fields_and_bindings() {
    let mut page = NewChartPage {
        title: b"Missing provider",
        coordinates: vec![NewChartCoordinates {
            mode: CoordinateMode::Continuous,
            axes: vec![FREQUENCY, GAIN],
            curves: vec![NewChartCurve {
                provider_id: 7,
                signal_id: u16::MAX,
                axes: [0, 1],
                view: CurveView::Amplitude,
                pen: PEN,
                member_selector: None,
            }],
            grids: vec![],
        }],
        adjust_x: false,
        adjust_y: false,
    };
    let errors_with = |page, message| {
        assert!(
            matches!(encode_charts(&[], &[page]), Err(error) if error.to_string().contains(message))
        );
    };
    errors_with(page.clone(), "missing signal -1 in provider 7");
    page.coordinates[0].curves[0].axes = [0, 2];
    errors_with(page.clone(), "Missing TDR axis at index 2");
    page.coordinates[0].axes[0].saved_range.minimum = 0.0;
    errors_with(page.clone(), "axis range is invalid");
    let title = [b'x'; 255];
    let long_title = NewChartPage {
        title: &title,
        ..page.clone()
    };
    errors_with(long_title, "legacy text is limited");
}

#[test]
fn rejects_a_native_curve_view_incompatible_with_its_samples() -> TestResult {
    let samples = AnalogSamples::Transient(vec![[0.0, 0.0], [1.0, 1.0]]);
    let provider = new_analog_provider(
        7,
        &[NewAnalogChannel {
            name: "V(out)",
            signal_id: 3,
            samples: &samples,
        }],
    )?;
    let page = NewChartPage {
        title: b"Transient",
        coordinates: vec![NewChartCoordinates {
            mode: CoordinateMode::Continuous,
            axes: digital_axes(),
            curves: vec![NewChartCurve {
                provider_id: 7,
                signal_id: 3,
                axes: [0, 1],
                view: CurveView::Phase,
                pen: PEN,
                member_selector: None,
            }],
            grids: vec![],
        }],
        adjust_x: false,
        adjust_y: false,
    };
    let providers = [provider.as_object()];
    assert!(
        matches!(encode_charts(&providers, &[page]), Err(error) if error.to_string().contains("view incompatible with its sample mode"))
    );
    Ok(())
}
