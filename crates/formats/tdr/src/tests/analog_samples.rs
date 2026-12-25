use super::*;

fn assert_point<const N: usize>(actual: [f64; N], expected: [f64; N]) {
    assert_eq!(
        actual.map(f64::to_bits),
        expected.map(f64::to_bits),
        "decoded {actual:?}, expected {expected:?}"
    );
}

fn provider<'a, 'b>(archive: &'a Archive<'b>, id: u32) -> io::Result<&'a Object<'b>> {
    archive.objects.iter().find(|object| {
        matches!(object.kind, ObjectKind::Provider { id: candidate, signals: Signals::Analog, .. } if candidate == id)
    }).ok_or_else(|| invalid(format!("Fixture is missing analog provider {id}.")))
}

#[test]
fn decodes_transient_samples_and_shared_axis_channels() -> TestResult {
    let bytes = diagrams::transient()?;
    let archive = decode(&bytes)?;
    let trace = provider(&archive, 1)?.analog_trace(0)?;
    assert_eq!(trace.name, AnalogSignalName::Unicode("Ramp".into()));
    assert_eq!(trace.signal_id, 7);
    let AnalogSamples::Transient(points) = trace.samples else {
        panic!("transient trace expected");
    };
    assert_eq!(points.len(), 2000);
    assert_point(points[0], [0.0, -1.]);
    assert_point(points[1000], [0.5, 0.]);

    let bytes = diagrams::comparison()?;
    let archive = decode(&bytes)?;
    for (channel, name) in [(0, "Ramp"), (1, "Drive")] {
        let trace = provider(&archive, 1)?.analog_trace(channel)?;
        assert_eq!(trace.name, AnalogSignalName::Unicode(name.into()));
        let AnalogSamples::Transient(points) = trace.samples else {
            panic!("scope trace expected");
        };
        assert_eq!(points.len(), 1999);
        assert_point(points[0], [0., -1.]);
    }
    Ok(())
}

#[test]
fn reads_identical_ac_samples_for_amplitude_and_phase_views() -> TestResult {
    for (mode, view) in [(CurveView::Amplitude, 2), (CurveView::Phase, 7)] {
        let bytes = diagrams::sweep(&[mode])?;
        let archive = decode(&bytes)?;
        assert!(archive.objects.iter().any(|object| {
            object.records.first().is_some_and(|record| {
                record.tag == ANALOG_CURVE && record.payload.get(46) == Some(&view)
            })
        }));
        let AnalogSamples::FrequencySweep(samples) =
            provider(&archive, 1)?.analog_trace(0)?.samples
        else {
            panic!("frequency sweep expected");
        };
        assert_eq!(samples.len(), 61);
        assert_eq!(
            samples[0],
            FrequencySample {
                frequency_hz: 100.,
                magnitude: 1.,
                phase_radians: 0.
            }
        );
        assert_eq!(
            samples[30],
            FrequencySample {
                frequency_hz: 3100.,
                magnitude: 1. / 31.,
                phase_radians: -30. / 64.
            }
        );
    }
    Ok(())
}

#[test]
fn decodes_independent_blocks_with_unequal_sample_counts() -> TestResult {
    let bytes = diagrams::annotated()?;
    let archive = decode(&bytes)?;
    for (id, channel, name, len) in [
        (1, 0, "Ramp", 4096_u16),
        (2, 0, "Ramp", 1024),
        (1, 3, "Load", 10),
        (2, 3, "Load", 10),
    ] {
        let trace = provider(&archive, id)?.analog_trace(channel)?;
        assert_eq!(trace.name, AnalogSignalName::Unicode(name.into()));
        let AnalogSamples::Transient(points) = trace.samples else {
            panic!("transient trace expected");
        };
        assert_eq!(points.len(), usize::from(len));
        let last = f64::from(len - 1) / f64::from(len);
        assert_point(points[usize::from(len - 1)], [last, last.mul_add(2., -1.)]);
    }

    let bytes = diagrams::comparison()?;
    let archive = decode(&bytes)?;
    let provider = provider(&archive, 2)?;
    let AnalogSamples::Transient(output) = provider.analog_trace(0)?.samples else {
        panic!("oscilloscope simulation trace expected");
    };
    let AnalogSamples::Transient(generator) = provider.analog_trace(1)?.samples else {
        panic!("oscilloscope generator trace expected");
    };
    assert_eq!(output.len(), 20_000);
    assert_eq!(generator.len(), 122);
    assert_point(generator[61], [0.5, 0.]);
    Ok(())
}

#[test]
fn preserves_dc_and_characteristic_coordinates() -> TestResult {
    let bytes = diagrams::characteristic()?;
    let archive = decode(&bytes)?;
    let trace = provider(&archive, 1)?.analog_trace(10)?;
    assert_eq!(trace.name, AnalogSignalName::Unicode("Ideal".into()));
    let AnalogSamples::DcSweep(points) = trace.samples else {
        panic!("DC sweep expected");
    };
    assert_eq!(points.len(), 40);
    assert_point(points[0], [0., 0.]);
    assert_point(points[39], [39., 39. / 8.]);

    let trace = provider(&archive, 2)?.analog_trace(10)?;
    assert_eq!(trace.name, AnalogSignalName::Unicode("Measured".into()));
    let AnalogSamples::Characteristic(points) = trace.samples else {
        panic!("measured characteristic expected");
    };
    assert_eq!(points.len(), 80);
    assert_point(points[0], [0., 0., -0.25]);
    assert_point(points[79], [39.5 / 32., 39.5, 39.5 / 8. - 0.25]);
    Ok(())
}

fn legacy_signal(offset: u32, columns: u16, column: u16) -> Vec<u8> {
    let mut definition = b"\x02\x03A\xE9\0".to_vec();
    definition.extend([0; 19]);
    definition.extend(1_u16.to_le_bytes()); // Sample count in revision 0x10.
    definition.extend(7_u16.to_le_bytes()); // Signal ID.
    definition.extend([0; 3]); // Two flags and an empty auxiliary name.
    definition.extend([0; 0x66 + 0x60]);
    definition.extend(offset.to_le_bytes());
    definition.extend(columns.to_le_bytes());
    definition.extend(column.to_le_bytes());
    definition.extend([0; 3]); // Alternate column and flag.
    definition
}

fn analog_file(mode: u8, definition: &[u8], data: &[u8]) -> Vec<u8> {
    let one = 1_u32.to_le_bytes();
    file(
        1,
        &[
            (PROVIDER, &one),
            (
                PROVIDER_SIGNALS,
                &[1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, mode],
            ),
            (ANALOG_SIGNAL, definition),
            (PROVIDER_DATA, data),
        ],
    )
}

#[test]
fn rejects_truncated_blocks_unsupported_modes_and_invalid_columns() -> TestResult {
    let data: Vec<_> = [0.25_f64, 0.5]
        .into_iter()
        .flat_map(f64::to_le_bytes)
        .collect();
    let valid = legacy_signal(0, 1, 0);
    let wrong_column = legacy_signal(0, 1, 1);
    let wrong_offset = legacy_signal(u32::MAX, 1, 0);
    let mut extra_metadata = valid.clone();
    extra_metadata.push(0);
    for (mode, definition, data, message) in [
        (
            3,
            &valid[..],
            &data[..15],
            "Truncated TDR analog sample block",
        ),
        (3, &wrong_column, &data, "outside width"),
        (3, &wrong_offset, &data, "Truncated TDR analog sample block"),
        (3, &extra_metadata, &data, "size does not match"),
        (9, &valid, &data, "Unsupported TDR analog sample mode 9"),
    ] {
        let bytes = analog_file(mode, definition, data);
        let archive = decode(&bytes)?;
        assert!(matches!(
            archive.objects[0].analog_trace(0),
            Err(error) if error.to_string().contains(message)
        ));
    }
    let bytes = analog_file(3, &valid, &data);
    let archive = decode(&bytes)?;
    let provider = &archive.objects[0];
    let trace = provider.analog_trace(0)?;
    assert_eq!(trace.name, AnalogSignalName::Legacy(b"A\xE9"));
    assert_eq!(trace.samples, AnalogSamples::Transient(vec![[0.25, 0.5]]));
    assert!(matches!(
        provider.analog_trace(1),
        Err(error) if error.to_string().contains("out of range")
    ));
    Ok(())
}
