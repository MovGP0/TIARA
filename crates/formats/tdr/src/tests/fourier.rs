use tiara_signals::axis::AxisRange;

use super::*;

const FONT: ChartFont<'_> = ChartFont {
    family: b"Arial",
    color: 0,
    size_points: 10,
    style_flags: 0,
};
const AXIS: NewChartAxis<'_> = NewChartAxis {
    caption: "Amplitude",
    unit_suffix: b"",
    mode: AxisMode::Linear,
    orientation: 1,
    current_range: AxisRange::new(0.0, 100.0),
    saved_range: AxisRange::new(0.0, 100.0),
    formatting: ChartAxisFormatting {
        divisions: 5,
        number_format: 0,
        divide_by_factor: 1.0,
        precision: 3,
        caption_font: FONT,
        number_font: FONT,
    },
};

fn channel(samples: &AnalogSamples) -> NewAnalogChannel<'_> {
    NewAnalogChannel {
        name: "V",
        signal_id: 7,
        samples,
    }
}

fn page(
    id: u32,
    title: &'static str,
    caption: &'static str,
    view: CurveView,
) -> NewChartPage<'static> {
    NewChartPage {
        title: title.as_bytes(),
        coordinates: vec![NewChartCoordinates {
            mode: CoordinateMode::Continuous,
            axes: vec![
                NewChartAxis {
                    caption,
                    orientation: 0,
                    ..AXIS
                },
                AXIS,
            ],
            curves: vec![NewChartCurve {
                provider_id: id,
                signal_id: 7,
                axes: [0, 1],
                view,
                pen: ChartPen {
                    color: 0x54_32_10,
                    style: 0,
                    width: 1,
                },
                member_selector: None,
            }],
            grids: vec![[0, 1]],
        }],
        adjust_x: false,
        adjust_y: false,
    }
}

fn samples(step: f64, metadata: FourierMetadata, unit_code: u8) -> AnalogSamples {
    AnalogSamples::Fourier(FourierSamples {
        metadata,
        unit_code,
        bins: vec![
            FourierSample {
                coordinate: 0.0,
                magnitude: 0.75,
                phase_radians: -0.0,
            },
            FourierSample {
                coordinate: step,
                magnitude: 0.5,
                phase_radians: -1.25,
            },
        ],
    })
}

#[test]
fn spectrum_provider_round_trips_unwrapped_radians() -> TestResult {
    use tiara_simulation::fourier::{
        SpectrumMode, SpectrumOptions, WindowFunction, unwrap_spectrum_phase,
    };

    let mut impulse = [0.0; 128];
    impulse[32] = 1.0;
    let options = SpectrumOptions {
        start: 0.0,
        stop: 0.001,
        samples: 128,
        window: WindowFunction::Uniform,
        mode: SpectrumMode::Spectrum,
        endpoint_correction: false,
    };
    let mut transform = options.transform_samples(&impulse)?;
    let bins = &mut transform.bins[..=6];
    unwrap_spectrum_phase(bins);
    assert!((3.0_f64.mul_add(std::f64::consts::PI, bins[6].phase_radians)).abs() < 1e-10);
    let input = AnalogSamples::Fourier(FourierSamples {
        metadata: FourierMetadata {
            doubling_threshold: transform.doubling_threshold,
            reference: 0.25,
        },
        unit_code: 0,
        bins: bins
            .iter()
            .map(|bin| FourierSample {
                coordinate: bin.frequency,
                magnitude: bin.magnitude,
                phase_radians: bin.phase_radians,
            })
            .collect(),
    });
    let provider = new_fourier_provider(4, FourierSource::Spectrum, &[channel(&input)])?;
    let bytes = encode_charts(&[provider.as_object()], &[])?;
    let archive = decode(&bytes)?;
    assert_eq!(archive.objects[0].analog_trace(0)?.samples, input);
    Ok(())
}

#[test]
fn saves_harmonics_and_frequency_bins_with_their_native_curve_selectors() -> TestResult {
    let metadata = FourierMetadata {
        doubling_threshold: 20.0,
        reference: 0.25,
    };
    let series = samples(1.0, FourierMetadata::default(), 0);
    let spectrum = samples(20.0, metadata, 4);
    let inputs = [&series, &spectrum];
    let series_provider = new_fourier_provider(3, FourierSource::Series, &[channel(&series)])?;
    let spectrum_provider =
        new_fourier_provider(4, FourierSource::Spectrum, &[channel(&spectrum)])?;
    let providers = [series_provider.as_object(), spectrum_provider.as_object()];
    let pages = [
        page(
            3,
            "Fourier Series",
            "Harmonic number",
            CurveView::Fourier(FourierView::COSINE),
        ),
        page(
            4,
            "Fourier Spectrum",
            "Frequency (Hz)",
            CurveView::Fourier(FourierView::POWER_DB),
        ),
    ];
    let bytes = encode_charts(&providers, &pages)?;
    let archive = decode(&bytes)?;
    let saved_pages = archive.chart_pages()?;
    for (index, input) in inputs.into_iter().enumerate() {
        let provider = &archive.objects[index];
        let root = provider.records[0];
        assert_eq!(root.revision, 0x17);
        assert_eq!(root.payload.len(), 60);
        assert_eq!(provider.records[1].payload[12], 8);
        assert_eq!(provider.records[2].payload[25], 1); // Paired sample shape.
        assert_eq!(
            field_at::<8>(provider.records[3], 16)?,
            (-0.0_f64).to_le_bytes()
        );
        assert_eq!(&provider.analog_trace(0)?.samples, input);
        let group = &saved_pages[index].coordinates[0];
        let curve = &group.curves[0];
        assert_eq!(
            group.axes[0].caption,
            ArchiveText::Unicode(pages[index].coordinates[0].axes[0].caption.into())
        );
        assert_eq!(
            curve.source.provider_id,
            pages[index].coordinates[0].curves[0].provider_id
        );
        assert_eq!(curve.view, pages[index].coordinates[0].curves[0].view);
        assert_eq!(curve.x_axis, group.axes[0].id);
        assert_eq!(curve.y_axis, group.axes[1].id);
    }
    let spectrum_root = archive.objects[1].records[0];
    assert_eq!(
        field_at::<8>(spectrum_root, 24)?,
        metadata.doubling_threshold.to_le_bytes()
    );
    assert_eq!(
        field_at::<8>(spectrum_root, 52)?,
        metadata.reference.to_le_bytes()
    );
    let codes: Vec<_> = archive
        .objects
        .iter()
        .flat_map(|object| &object.records)
        .filter(|record| record.tag == ANALOG_CURVE)
        .map(|record| record.payload[46])
        .collect();
    assert_eq!(codes, [0x1c, 0x14]);
    Ok(())
}

#[test]
fn shared_amplitude_view_does_not_make_fourier_bins_ac_magnitudes() -> TestResult {
    let samples = samples(1.0, FourierMetadata::default(), 1);
    let provider = new_fourier_provider(3, FourierSource::Series, &[channel(&samples)])?;
    let page = page(3, "Fourier Series", "Harmonic number", CurveView::Amplitude);
    let bytes = encode_charts(&[provider.as_object()], &[page])?;
    let archive = decode(&bytes)?;
    let pages = archive.chart_pages()?;
    let group = &pages[0].coordinates[0];
    let curve = &group.curves[0];
    let edit = AxisEdit {
        mode: Some(AxisMode::Decibels),
        ..AxisEdit::default()
    };
    let target = PresentationEdit::Axis {
        id: curve.y_axis,
        edit,
    };
    assert!(encode_edited(&archive, &[target]).is_err());
    let row = ChartRow {
        curves: vec![curve.id],
        x: AxisEdit::default(),
        y: edit,
    };
    assert!(encode_layout(&archive, group.id, &[row]).is_err());
    Ok(())
}

#[test]
fn reads_writes_and_edits_the_native_stem_record() -> TestResult {
    let samples = samples(1.0, FourierMetadata::default(), 1);
    let provider = new_fourier_provider(3, FourierSource::Series, &[channel(&samples)])?;
    let mut page = page(
        3,
        "Fourier Series",
        "Harmonic number",
        CurveView::Fourier(FourierView::COSINE),
    );
    let providers = [provider.as_object()];
    let earlier_bytes = encode_charts(&providers, &[page.clone()])?;
    let mut fixture = decode(&earlier_bytes)?;
    assert_eq!(
        fixture.chart_pages()?[0].coordinates[0].mode,
        CoordinateMode::Continuous
    );
    // Independent wire layouts established by FUN_01CE6500 and FUN_01ABA0B0.
    let native_coordinates = [
        5, 0, 0, 0, 4, 0, 0, 0, // Coordinate and page IDs.
        2, 0, 0, 0, 0, 0, 0, 11, 0, 0, 0, // Mode, lane flag and layout fields.
    ];
    let native_curve = [
        8, 0, 0, 0, 4, 0, 0, 0, 5, 0, 0, 0, // Curve, page and coordinate IDs.
        0x10, 0x32, 0x54, 0, 0, 0, 0, 0, 1, 0, 0, 0, // Pen fields.
        3, 0, 0, 0, 7, 0, 0, 0, 0x1c, // Provider, signal and reader.
        6, 0, 0, 0, 7, 0, 0, 0, // Axis IDs.
    ];
    for record in fixture
        .objects
        .iter_mut()
        .flat_map(|object| &mut object.records)
    {
        match record.tag {
            COORDINATES => record.payload = &native_coordinates,
            ANALOG_CURVE => {
                record.tag = 0x040e;
                record.payload = &native_curve;
            }
            _ => {}
        }
    }
    let fixture_bytes = encode(&fixture)?;
    let read = decode(&fixture_bytes)?;
    let charts = read.chart_pages()?;
    let group = &charts[0].coordinates[0];
    assert_eq!(group.mode, CoordinateMode::HarmonicStems);
    let curve = &group.curves[0];
    assert_eq!(
        [
            curve.id,
            curve.x_axis,
            curve.y_axis,
            curve.source.provider_id
        ],
        [8, 6, 7, 3]
    );
    assert_eq!(curve.source.signal_id, 7);
    assert_eq!(curve.view, CurveView::Fourier(FourierView::COSINE));
    assert_eq!(curve.pen, page.coordinates[0].curves[0].pen);
    page.coordinates[0].mode = CoordinateMode::HarmonicStems;
    assert_eq!(encode_charts(&providers, &[page])?, fixture_bytes);
    let edited = encode_edited(
        &read,
        &[PresentationEdit::CurvePen {
            id: 8,
            edit: PenEdit {
                style: Some(2),
                width: Some(3),
                ..PenEdit::default()
            },
        }],
    )?;
    let reopened = decode(&edited)?;
    let reopened_pages = reopened.chart_pages()?;
    let group = &reopened_pages[0].coordinates[0];
    assert_eq!(group.mode, CoordinateMode::HarmonicStems);
    assert_eq!(
        group.curves[0].pen,
        ChartPen {
            color: 0x54_32_10,
            style: 2,
            width: 3
        }
    );
    assert_eq!(reopened.objects[0].records, read.objects[0].records);
    assert_eq!(reopened.objects[0].analog_trace(0)?.samples, samples);
    Ok(())
}

#[test]
fn reads_recovered_mode_eight_layout_with_legacy_provider_defaults() -> TestResult {
    // Independent wire payloads based on FUN_01CC3E90, FUN_01CC0F10 and FUN_01CC72C0.
    let mut root = [0; 41];
    root[..4].copy_from_slice(&3_u32.to_le_bytes());
    root[24..32].copy_from_slice(&12.5_f64.to_le_bytes());
    let mut list = [0; 17];
    list[0] = 1;
    list[12] = 8;
    let mut signal = [0; 322];
    signal[..8].copy_from_slice(&[0, 1, 0, 0, 0, b'V', 0, 1]);
    signal[25] = 1;
    signal[26] = 1;
    signal[30] = 7;
    signal[33] = 9;
    signal[35] = 1;
    signal[71..79].copy_from_slice(&0.25_f64.to_le_bytes()); // Native rectangular cache.
    signal[205..213].copy_from_slice(&25.0_f64.to_le_bytes()); // Its sample coordinate.
    signal[309] = 1;
    let mut row = Vec::new();
    for value in [25.0_f64, 0.125, -0.75] {
        row.extend(value.to_le_bytes());
    }
    let mut bytes = file(0, &[]);
    bytes.truncate(bytes.len() - 8);
    let count_at = bytes.len() - 4;
    bytes[count_at..].copy_from_slice(&1_u32.to_le_bytes());
    append_record(&mut bytes, PROVIDER, 0x14, &root);
    append_record(&mut bytes, PROVIDER_SIGNALS, 0x12, &list);
    append_record(&mut bytes, ANALOG_SIGNAL, 0x16, &signal);
    append_record(&mut bytes, PROVIDER_DATA, 0x10, &row);
    append_record(&mut bytes, obss::END_TAG, 0, &[]);
    let archive = decode(&bytes)?;
    assert_eq!(encode(&archive)?, bytes);
    let trace = archive.objects[0].analog_trace(0)?;
    assert_eq!(trace.name, AnalogSignalName::Unicode("V".into()));
    assert_eq!(trace.signal_id, 7);
    assert_eq!(
        trace.samples,
        AnalogSamples::Fourier(FourierSamples {
            metadata: FourierMetadata {
                doubling_threshold: 12.5,
                reference: 1.0
            },
            unit_code: 9,
            bins: vec![FourierSample {
                coordinate: 25.0,
                magnitude: 0.125,
                phase_radians: -0.75
            }],
        })
    );
    let mut malformed = archive;
    malformed.objects[0].records[0].revision = 0x17;
    assert!(malformed.objects[0].analog_trace(0).is_err());
    Ok(())
}

#[test]
fn rejects_conflicting_fourier_metadata_and_incompatible_curves() -> TestResult {
    let series = samples(1.0, FourierMetadata::default(), 0);
    let spectrum = samples(
        20.0,
        FourierMetadata {
            doubling_threshold: 20.0,
            reference: 0.25,
        },
        4,
    );
    let other = NewAnalogChannel {
        signal_id: 8,
        ..channel(&spectrum)
    };
    let conflicting = new_fourier_provider(3, FourierSource::Series, &[channel(&series), other]);
    assert!(
        matches!(conflicting, Err(error) if error.to_string().contains("share reader metadata"))
    );
    let series_provider = new_fourier_provider(3, FourierSource::Series, &[channel(&series)])?;
    let transient = AnalogSamples::Transient(vec![[0.0, 0.0]]);
    let transient_provider = new_analog_provider(4, &[channel(&transient)])?;
    let providers = [series_provider.as_object(), transient_provider.as_object()];
    for (id, view) in [
        (3, CurveView::Values),
        (4, CurveView::Fourier(FourierView::COSINE)),
    ] {
        let invalid = page(id, "Invalid", "X", view);
        assert!(
            matches!(encode_charts(&providers, &[invalid]), Err(error) if error.to_string().contains("view incompatible"))
        );
    }
    let valid = page(
        3,
        "Fourier Series",
        "Harmonic number",
        CurveView::Fourier(FourierView::PHASE),
    );
    let bytes = encode_charts(&providers, &[valid])?;
    let mut archive = decode(&bytes)?;
    let curve = archive
        .objects
        .iter_mut()
        .flat_map(|object| &mut object.records)
        .find(|record| record.tag == ANALOG_CURVE)
        .ok_or_else(|| invalid("Missing curve record."))?;
    let mut payload = curve.payload.to_vec();
    payload[46] = 1;
    curve.payload = &payload;
    assert!(
        matches!(archive.chart_pages(), Err(error) if error.to_string().contains("view incompatible"))
    );
    Ok(())
}

#[test]
fn caches_native_fourier_extrema_and_the_first_coordinate_reaching_each_bound() -> TestResult {
    // Both producers can have identical stored coordinates and polar rows. Start
    // with independent rectangular samples to determine the expected extrema.
    let bins = [
        (4.0, -3.0_f64, 4.0_f64),
        (7.0, 1.0, -1.0),
        (10.0, 2.0, 3.0),
        (13.0, 2.0, 3.0),
    ]
    .into_iter()
    .map(|(coordinate, real, imaginary)| FourierSample {
        coordinate,
        magnitude: real.hypot(imaginary),
        phase_radians: imaginary.atan2(real),
    })
    .collect();
    let samples = AnalogSamples::Fourier(FourierSamples {
        metadata: FourierMetadata::default(),
        unit_code: 1,
        bins,
    });
    for (source, values, coordinates) in [
        (
            FourierSource::Series,
            [[-6.0, 4.0], [-8.0, 2.0]],
            [[4.0_f64, 10.0], [4.0, 7.0]],
        ),
        (
            FourierSource::Spectrum,
            [[-3.0, 2.0], [-1.0, 4.0]],
            [[4.0, 10.0], [7.0, 4.0]],
        ),
    ] {
        let provider = new_fourier_provider(3, source, &[channel(&samples)])?;
        let bytes = encode_charts(&[provider.as_object()], &[])?;
        let archive = decode(&bytes)?;
        let signal = archive.objects[0].records[2];
        assert_eq!(signal.tag, ANALOG_SIGNAL);
        for (index, (values, at)) in values.into_iter().zip(coordinates).enumerate() {
            let slot = index + 2;
            let values_start = 37 + 17 * slot;
            let coordinates_start = 173 + 16 * slot;
            assert_eq!(signal.payload[values_start + 16], 0);
            for (bound, (expected, coordinate)) in values.into_iter().zip(at).enumerate() {
                let value = f64::from_le_bytes(field_at(signal, values_start + 8 * bound)?);
                assert!(
                    (value - expected).abs() < 1e-12,
                    "{source:?} slot {slot}: {value}"
                );
                assert_eq!(
                    field_at::<8>(signal, coordinates_start + 8 * bound)?,
                    coordinate.to_le_bytes()
                );
            }
        }
        assert_eq!(archive.objects[0].analog_trace(0)?.samples, samples);
    }
    Ok(())
}

#[test]
fn requires_an_explicit_fourier_source_and_finite_rectangular_bounds() {
    let samples = AnalogSamples::Fourier(FourierSamples {
        metadata: FourierMetadata::default(),
        unit_code: 1,
        bins: vec![FourierSample {
            coordinate: 0.0,
            magnitude: f64::MAX,
            phase_radians: 0.0,
        }],
    });
    let channel = [channel(&samples)];
    assert!(
        matches!(new_analog_provider(1, &channel), Err(error) if error.to_string().contains("requires a Series or Spectrum source"))
    );
    assert!(
        matches!(new_fourier_provider(1, FourierSource::Series, &channel), Err(error) if error.to_string().contains("unrepresentable rectangular bounds"))
    );
    assert!(new_fourier_provider(1, FourierSource::Spectrum, &channel).is_ok());
}
