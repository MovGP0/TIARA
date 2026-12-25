//! Original, deterministic TDR inputs shared by the codec and desktop tests.
//! Samples are simple ramps, pulse trains and sweeps with known coordinates.
//! The interleaved records below also exercise layouts the writer cannot emit.

use super::{AxisRange, tdr};
use std::io;
use tdr::{
    AnalogSamples, AxisMode, ChartAxisFormatting, ChartFont, ChartPen, CoordinateMode, CurveView,
    DigitalState, DigitalTransition, FrequencySample, NewAnalogChannel, NewChartAxis,
    NewChartCoordinates, NewChartCurve, NewChartPage, NewChartText, NewDigitalChannel,
    NewDigitalSamples, NewSampleProvider, Object, ObjectKind, Record, Signals, TextAnchor,
    TextEdit,
};

const FONT: ChartFont<'static> = ChartFont {
    family: b"Arial",
    color: 0x8000,
    size_points: 12,
    style_flags: 0,
};

const TIME: NewChartAxis<'static> = NewChartAxis {
    caption: "Time (",
    unit_suffix: b"s)",
    mode: AxisMode::Linear,
    orientation: 0,
    current_range: AxisRange::new(0., 1.),
    saved_range: AxisRange::new(0., 1.),
    formatting: ChartAxisFormatting {
        divisions: 4,
        number_format: 1,
        divide_by_factor: 1.,
        precision: 2,
        caption_font: FONT,
        number_font: ChartFont {
            style_flags: 2,
            ..FONT
        },
    },
};

const VOLTAGE: NewChartAxis<'static> = NewChartAxis {
    caption: "Voltage (",
    unit_suffix: b"V)",
    orientation: 1,
    current_range: AxisRange::new(-3., 3.),
    saved_range: AxisRange::new(-3., 3.),
    ..TIME
};

const fn curve(provider_id: u32, signal_id: u16) -> NewChartCurve<'static> {
    NewChartCurve {
        provider_id,
        signal_id,
        axes: [0, 1],
        view: CurveView::Values,
        pen: ChartPen {
            color: 128,
            style: 0,
            width: 1,
        },
        member_selector: None,
    }
}

fn page(title: &'static [u8], curves: Vec<NewChartCurve<'static>>) -> NewChartPage<'static> {
    NewChartPage {
        title,
        coordinates: vec![NewChartCoordinates {
            mode: CoordinateMode::Continuous,
            axes: vec![TIME, VOLTAGE],
            curves,
            grids: vec![[0, 1]],
        }],
        adjust_x: true,
        adjust_y: true,
    }
}

fn label(body: &str, curve: Option<u32>, border: u32) -> TextEdit<'_> {
    TextEdit::Insert(NewChartText {
        body,
        position: [0.25, 0.75],
        anchor: curve.map(|curve| TextAnchor {
            curve,
            point_to: Some([0.5, 1.25]),
        }),
        font: FONT,
        background: Some(0x00ff_ffff),
        border,
    })
}

fn ramp_provider(id: u32, lengths: &[u32]) -> io::Result<NewSampleProvider> {
    let samples = lengths
        .iter()
        .map(|&len| {
            AnalogSamples::Transient(
                (0..len)
                    .map(|row| {
                        let t = f64::from(row) / f64::from(len);
                        [t, t.mul_add(2., -1.)]
                    })
                    .collect(),
            )
        })
        .collect::<Vec<_>>();
    let channels = samples
        .iter()
        .zip(["Ramp", "Drive", "Sense", "Load"])
        .zip(7..)
        .map(|((samples, name), signal_id)| NewAnalogChannel {
            name,
            signal_id,
            samples,
        })
        .collect::<Vec<_>>();
    tdr::new_analog_provider(id, &channels)
}

pub fn transient() -> io::Result<Vec<u8>> {
    let provider = ramp_provider(1, &[2000])?;
    tdr::encode_charts(
        &[provider.as_object()],
        &[page(b"Transient", vec![curve(1, 7)])],
    )
}

pub fn comparison() -> io::Result<Vec<u8>> {
    let scope = ramp_provider(1, &[1999, 1999])?;
    let dense = ramp_provider(2, &[20_000, 122])?;
    let sparse = ramp_provider(3, &[32, 16])?;
    let bytes = tdr::encode_charts(
        &[scope.as_object(), dense.as_object(), sparse.as_object()],
        &[
            page(b"Capture", vec![curve(1, 7), curve(1, 8)]),
            page(
                b"Comparison",
                vec![curve(2, 8), curve(2, 7), curve(3, 7), curve(3, 8)],
            ),
        ],
    )?;
    let archive = tdr::decode(&bytes)?;
    let page = &archive.chart_pages()?[1];
    let curves = &page.coordinates[0].curves;
    let edits = [
        label("Dense", Some(curves[1].id), 2),
        label("Sparse", Some(curves[3].id), 1),
    ];
    Ok(tdr::encode_text(&archive, page.id, &edits)?.0)
}

pub fn annotated() -> io::Result<Vec<u8>> {
    let left = ramp_provider(1, &[4096, 32, 16, 10])?;
    let right = ramp_provider(2, &[1024, 16, 32, 10])?;
    // Both traces for the last vertical axis own labels. The other plots
    // share the time axis and must never acquire those labels.
    let curves = [1, 2]
        .into_iter()
        .flat_map(|id| {
            [1, 1, 2, 3]
                .into_iter()
                .zip(7..)
                .map(move |(axis, signal)| NewChartCurve {
                    axes: [0, axis],
                    ..curve(id, signal)
                })
        })
        .collect();
    let mut chart = page(b"Loads", curves);
    let group = &mut chart.coordinates[0];
    group.axes.extend([
        NewChartAxis {
            caption: "Sense (",
            ..VOLTAGE
        },
        NewChartAxis {
            caption: "Load (",
            ..VOLTAGE
        },
    ]);
    group.grids.extend([[0, 2], [0, 3]]);
    let bytes = tdr::encode_charts(&[left.as_object(), right.as_object()], &[chart])?;
    let archive = tdr::decode(&bytes)?;
    let page = &archive.chart_pages()?[0];
    let curves = &page.coordinates[0].curves;
    let edits = [
        label("Load B", Some(curves[7].id), 1),
        label("Load A", Some(curves[3].id), 1),
    ];
    Ok(tdr::encode_text(&archive, page.id, &edits)?.0)
}

pub fn sweep(views: &[CurveView]) -> io::Result<Vec<u8>> {
    let samples = AnalogSamples::FrequencySweep(
        (0..=60)
            .map(|row| {
                let x = f64::from(row);
                FrequencySample {
                    frequency_hz: (1. + x) * 100.,
                    magnitude: 1. / (1. + x),
                    phase_radians: -x / 64.,
                }
            })
            .collect(),
    );
    let provider = tdr::new_analog_provider(
        1,
        &[NewAnalogChannel {
            name: "Gain",
            signal_id: 7,
            samples: &samples,
        }],
    )?;
    let mut chart = page(b"AC Bode", vec![]);
    let range = AxisRange::new(100., 6100.);
    let frequency = NewChartAxis {
        caption: "Frequency (",
        unit_suffix: b"Hz)",
        mode: AxisMode::Logarithmic,
        current_range: range,
        saved_range: range,
        ..TIME
    };
    chart.coordinates = views
        .iter()
        .map(|&view| {
            let vertical = if view == CurveView::Phase {
                NewChartAxis {
                    caption: "Phase [",
                    unit_suffix: b"deg]",
                    ..VOLTAGE
                }
            } else {
                NewChartAxis {
                    caption: "Gain (",
                    unit_suffix: b"dB)",
                    mode: AxisMode::Decibels,
                    ..VOLTAGE
                }
            };
            NewChartCoordinates {
                mode: CoordinateMode::Continuous,
                axes: vec![frequency, vertical],
                curves: vec![NewChartCurve {
                    view,
                    ..curve(1, 7)
                }],
                grids: vec![[0, 1]],
            }
        })
        .collect();
    tdr::encode_charts(&[provider.as_object()], &[chart])
}

pub fn characteristic() -> io::Result<Vec<u8>> {
    let dc = AnalogSamples::DcSweep((0..40).map(|i| [f64::from(i), f64::from(i) / 8.]).collect());
    let measured = AnalogSamples::Characteristic(
        (0..80)
            .map(|i| {
                let x = f64::from(i) / 2.;
                [x / 32., x, x / 8. - 0.25]
            })
            .collect(),
    );
    let provider = |id, name, samples| {
        let channels = (0..11)
            .map(|signal_id| NewAnalogChannel {
                name,
                signal_id,
                samples,
            })
            .collect::<Vec<_>>();
        tdr::new_analog_provider(id, &channels)
    };
    let reference = provider(1, "Ideal", &dc)?;
    let capture = provider(2, "Measured", &measured)?;
    let chart = page(
        b"Calibration",
        vec![
            curve(1, 10),
            NewChartCurve {
                view: CurveView::Characteristic,
                ..curve(2, 10)
            },
        ],
    );
    let bytes = tdr::encode_charts(&[reference.as_object(), capture.as_object()], &[chart])?;
    let archive = tdr::decode(&bytes)?;
    Ok(tdr::encode_text(
        &archive,
        3,
        &[label(
            "Calibration\nStep = 0.5 V\nGain = 1/8\nOffset = -0.25 V",
            None,
            0,
        )],
    )?
    .0)
}

fn clocks(id: u32, width: u16, count: u16) -> io::Result<NewSampleProvider> {
    let samples = (0..width)
        .map(|lane| {
            let n = if lane == width - 1 {
                1
            } else if lane == 0 {
                4
            } else {
                count
            };
            (0..n)
                .map(|index| DigitalTransition {
                    time: f64::from(index) / f64::from(n),
                    state: if (index + lane) % 2 == 0 {
                        DigitalState::Low
                    } else {
                        DigitalState::High
                    },
                })
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    let names = (0..width).map(|i| format!("Pin {i}")).collect::<Vec<_>>();
    let channels = samples
        .iter()
        .zip(&names)
        .zip(0..)
        .map(|((events, name), signal_id)| NewDigitalChannel {
            name,
            signal_id,
            samples: NewDigitalSamples::Scalar(events),
        })
        .collect::<Vec<_>>();
    tdr::new_digital_provider(id, &channels)
}

pub fn digital() -> io::Result<Vec<u8>> {
    let stimulus = clocks(1, 16, 4)?;
    let response = clocks(2, 16, 80)?;
    let lanes = |title: &'static [u8], id, range: std::ops::Range<u16>| {
        let mut chart = page(title, vec![]);
        let group = &mut chart.coordinates[0];
        group.mode = CoordinateMode::DigitalLanes;
        group.axes.truncate(1);
        for signal in range {
            let axis = group.axes.len();
            group.axes.push(NewChartAxis {
                caption: "Logic",
                unit_suffix: b"",
                orientation: 3,
                ..TIME
            });
            group.curves.push(NewChartCurve {
                axes: [0, axis],
                view: CurveView::Digital,
                ..curve(id, signal)
            });
        }
        chart
    };
    tdr::encode_charts(
        &[stimulus.as_object(), response.as_object()],
        &[lanes(b"Stimulus", 1, 1..8), lanes(b"Response", 2, 0..16)],
    )
}

// Each row is a timestamp followed by one value per channel. The signal
// records point into that shared block, unlike new_analog_provider's
// independent two-column blocks. Vary both the name and offset encodings.
fn signal(revision: u16, rows: u32, width: u16, column: u16) -> Vec<u8> {
    let name = format!("C{column}");
    let mut data = vec![0];
    if revision < 0x15 {
        data.push(3); // C0..C7 plus NUL
        data.extend(name.bytes());
        data.push(0);
    } else {
        data.extend(2_u32.to_le_bytes());
        data.extend(name.encode_utf16().flat_map(u16::to_le_bytes));
    }
    data.extend([0; 19]);
    data.extend(rows.to_le_bytes());
    data.extend(column.to_le_bytes());
    data.extend([0, 0]);
    if revision >= 0x14 {
        data.push(0); // No speaker assignment.
    }
    data.extend([1, 0]); // Empty auxiliary name.
    data.extend([0; 0x88 + 0x80]); // Unused extrema and coordinates.
    if revision < 0x16 {
        data.extend(0_u32.to_le_bytes());
        data.extend(width.to_le_bytes());
        data.extend(column.to_le_bytes());
        data.extend([0; 3]);
    } else {
        data.extend(0_u64.to_le_bytes());
        data.extend(u32::from(width).to_le_bytes());
        data.extend(u32::from(column).to_le_bytes());
        data.extend([0; 5]);
    }
    data
}

fn interleaved(revision: u16, width: u16, rows: u32, auxiliary: bool) -> io::Result<Vec<u8>> {
    let mut root = 1_u32.to_le_bytes().to_vec();
    root.extend(44_100_u32.to_le_bytes());
    root.extend([0; 32]);
    root.push(u8::from(auxiliary));
    let mut list = u32::from(width).to_le_bytes().to_vec();
    list.extend([0; 8]);
    list.push(3); // Transient
    let definitions = (0..width)
        .map(|column| signal(revision, rows, width, column))
        .collect::<Vec<_>>();
    let mut samples = Vec::new();
    for row in 0..rows {
        let t = f64::from(row) / f64::from(rows);
        samples.extend(t.to_le_bytes());
        for column in 0..width {
            samples.extend((t - f64::from(column) / 4.).to_le_bytes());
        }
    }
    let mut records = vec![
        Record {
            tag: 0x300,
            revision,
            payload: &root,
        },
        Record {
            tag: 0x301,
            revision: 0x10,
            payload: &list,
        },
    ];
    records.extend(definitions.iter().map(|payload| Record {
        tag: 0x302,
        revision,
        payload,
    }));
    records.push(Record {
        tag: 0x306,
        revision: 0x10,
        payload: &samples,
    });
    if auxiliary {
        records.extend([
            Record {
                tag: 0x304,
                revision: 0x10,
                payload: &[1, 0, 0, 0, 4, 0, 0, 0, 4, 0, 0, 0],
            },
            Record {
                tag: 0x305,
                revision: 0x11,
                payload: b"\x04Aux\0\x01\0\x04\0\x01\x01\x02\x03\x04",
            },
            Record {
                tag: 0x306,
                revision: 0x10,
                payload: &[10, 20, 30, 40],
            },
        ]);
    }
    let provider = Object {
        kind: ObjectKind::Provider {
            id: 1,
            signal_count: usize::from(width),
            signals: Signals::Analog,
        },
        records,
    };
    let chart = page(b"Interleaved", (0..width).map(|id| curve(1, id)).collect());
    let bytes = tdr::encode_charts(&[provider], &[chart])?;
    let archive = tdr::decode(&bytes)?;
    let page = &archive.chart_pages()?[0];
    let anchor = page.coordinates[0].curves[usize::from(width) - 1].id;
    Ok(tdr::encode_text(&archive, page.id, &[label("Last channel", Some(anchor), 1)])?.0)
}

/// Exercise both page layouts for each interleaved record combination.
/// Older pages omit the two automatic range flags.
pub fn corpus() -> io::Result<Vec<Vec<u8>>> {
    let mut archives = vec![
        transient()?,
        comparison()?,
        annotated()?,
        digital()?,
        characteristic()?,
        sweep(&[CurveView::Amplitude])?,
        sweep(&[CurveView::Phase])?,
        sweep(&[CurveView::Amplitude, CurveView::Phase])?,
    ];
    for revision in 0x13..=0x16 {
        for width in [1, 2, 4, 8] {
            for rows in [2, 3, 16, 65] {
                for auxiliary in [false, true] {
                    let bytes = interleaved(revision, width, rows, auxiliary)?;
                    let mut legacy = tdr::decode(&bytes)?;
                    let page = &mut legacy.objects[1].records[0];
                    page.revision = 0x20;
                    page.payload = &page.payload[..page.payload.len() - 2];
                    archives.push(tdr::encode(&legacy)?);
                    archives.push(bytes);
                }
            }
        }
    }
    Ok(archives)
}
