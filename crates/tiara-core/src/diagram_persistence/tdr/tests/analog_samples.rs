use super::*;

fn assert_point<const N: usize>(actual: [f64; N], expected: [f64; N]) {
    assert_eq!(
        actual.map(f64::to_bits),
        expected.map(f64::to_bits),
        "decoded {actual:?}, expected {expected:?}"
    );
}

fn fixture(path: &str) -> io::Result<Vec<u8>> {
    fs::read(Path::new(env!("TIARA_EXAMPLES")).to_path_buf().join(path))
}

fn provider<'a, 'b>(archive: &'a Archive<'b>, id: u32) -> io::Result<&'a Object<'b>> {
    archive.objects.iter().find(|object| {
        matches!(object.kind, ObjectKind::Provider { id: candidate, signals: Signals::Analog, .. } if candidate == id)
    }).ok_or_else(|| invalid(format!("Fixture is missing analog provider {id}.")))
}

#[test]
fn decodes_transient_samples_and_shared_axis_channels() -> TestResult {
    let bytes = fixture("MEAS/RLC_1_meas_transient_1.tdr")?;
    let archive = decode(&bytes)?;
    let trace = provider(&archive, 1)?.analog_trace(0)?;
    assert_eq!(trace.name, AnalogSignalName::Unicode("A".into()));
    assert_eq!(trace.signal_id, 7);
    let AnalogSamples::Transient(points) = trace.samples else {
        panic!("transient trace expected");
    };
    assert_eq!(points.len(), 2000);
    assert_point(points[0], [0.0, -1.004_820_403_119_083_5]);
    assert_point(points[1000], [0.001, -1.012_788_840_977_009_4]);

    let bytes = fixture("MEAS/Analog/12 - Breadboard/Oscilloscope - TR Analysis.tdr")?;
    let archive = decode(&bytes)?;
    for (channel, name, first) in [
        (
            0,
            "A_#1",
            [8.249_999_999_999_999e-7, -0.633_901_847_759_261_7],
        ),
        (
            1,
            "B_#16",
            [8.249_999_999_999_999e-7, 0.077_097_027_329_728_01],
        ),
    ] {
        let trace = provider(&archive, 1)?.analog_trace(channel)?;
        assert_eq!(trace.name, AnalogSignalName::Unicode(name.into()));
        let AnalogSamples::Transient(points) = trace.samples else {
            panic!("scope trace expected");
        };
        assert_eq!(points.len(), 1999);
        assert_point(points[0], first);
    }
    Ok(())
}

#[test]
fn reads_identical_ac_samples_for_amplitude_and_phase_views() -> TestResult {
    for (path, view) in [
        ("MEAS/RLC_1_meas_ac_1.tdr", 2),
        ("MEAS/RLC_1_meas_ac_2.tdr", 7),
    ] {
        let bytes = fixture(path)?;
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
                frequency_hz: 1000.0,
                magnitude: 1.004_499_406_537_437_5,
                phase_radians: -0.005_434_973_899_079_987,
            }
        );
        assert_eq!(
            samples[30],
            FrequencySample {
                frequency_hz: 10_000.000_000_000_002,
                magnitude: 1.420_068_017_217_105_2,
                phase_radians: -0.252_551_821_203_820_47,
            }
        );
    }
    Ok(())
}

#[test]
fn decodes_independent_blocks_with_unequal_sample_counts() -> TestResult {
    let bytes = fixture("IBIS/Impedance matching of TMS320C6748.tdr")?;
    let archive = decode(&bytes)?;
    for (id, channel, name, len, last) in [
        (
            1,
            0,
            "D_out",
            4652,
            [3.998_886_621_645_807e-7, 3.299_999_670_000_033_4e-7],
        ),
        (
            2,
            0,
            "D_out",
            1429,
            [3.998_676_795_058_384_3e-7, 3.299_999_670_000_033_4e-7],
        ),
        (1, 3, "VG:1", 10, [4.000_000_000_000_000_3e-7, 0.0]),
        (2, 3, "VG:1", 10, [4.000_000_000_000_000_3e-7, 0.0]),
    ] {
        let trace = provider(&archive, id)?.analog_trace(channel)?;
        assert_eq!(trace.name, AnalogSignalName::Unicode(name.into()));
        let AnalogSamples::Transient(points) = trace.samples else {
            panic!("IBIS transient trace expected");
        };
        assert_eq!(points.len(), len);
        assert_point(points[len - 1], last);
    }

    let bytes = fixture("MEAS/Analog/12 - Breadboard/Oscilloscope - TR Analysis.tdr")?;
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
    assert_point(
        generator[61],
        [0.002_016_666_666_666_660_5, 0.104_528_463_267_615_03],
    );
    Ok(())
}

#[test]
fn preserves_dc_and_characteristic_coordinates() -> TestResult {
    let bytes = fixture("MEAS/Characteristic/NMOS IDS(VDS,VGS) Output Characteristics.tdr")?;
    let archive = decode(&bytes)?;
    let trace = provider(&archive, 1)?.analog_trace(10)?;
    assert_eq!(trace.name, AnalogSignalName::Unicode("ID[11]".into()));
    let AnalogSamples::DcSweep(points) = trace.samples else {
        panic!("DC sweep expected");
    };
    assert_eq!(points.len(), 40);
    assert_point(points[0], [0.0, -2.951_489_906_107_48e-13]);
    assert_point(
        points[39],
        [4.999_999_999_999_996_4, 0.033_761_920_655_394_96],
    );

    let trace = provider(&archive, 2)?.analog_trace(10)?;
    assert_eq!(trace.name, AnalogSignalName::Unicode("IDS@VGS=5V".into()));
    let AnalogSamples::Characteristic(points) = trace.samples else {
        panic!("measured characteristic expected");
    };
    assert_eq!(points.len(), 80);
    assert_point(
        points[0],
        [
            1.000_001_842_069_771,
            -0.016_708_987_485_793_223,
            -0.000_117_493_775_621_468_9,
        ],
    );
    assert_point(
        points[79],
        [
            1.000_002_023_974_345,
            4.784_227_312_424_893_5,
            0.034_884_878_115_262_835,
        ],
    );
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
