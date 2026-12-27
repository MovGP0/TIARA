use tiara_signals::noise::NoiseSample;

use super::*;

const ROWS: [[f64; 7]; 2] = [
    [20.0, 1.0, 2.0, 0.0, 4.0, 5.0, 0.0],
    [80.0, 3.0, 5.0, 17.0, 6.0, 7.0, 37.0],
];

fn row_bytes() -> Vec<u8> {
    ROWS.into_iter()
        .flatten()
        .flat_map(f64::to_le_bytes)
        .collect()
}

fn fixture() -> Vec<u8> {
    // Independent wire records from FUN_01CC3E90, FUN_01CC0F10, and FUN_01CCA3A0.
    let mut root = [0; 41];
    root[..4].copy_from_slice(&3_u32.to_le_bytes());
    root[8..16].copy_from_slice(&0.002_f64.to_le_bytes());
    let mut list = [0; 17];
    list[0] = 2;
    list[12] = 7;
    let signal = |channel: u8| {
        let mut bytes = [0; 322];
        bytes[..8].copy_from_slice(&[0, 1, 0, 0, 0, b'A' + channel, 0, 1]);
        bytes[25] = 1; // Paired sample reader shape.
        bytes[26] = 2; // Two samples per channel.
        bytes[30] = 7 + channel;
        bytes[33] = 1; // Voltage.
        bytes[35] = 1;
        bytes[309] = 2; // Two channels per row.
        bytes[313] = channel;
        bytes
    };
    let mut bytes = file(1, &[]);
    bytes.truncate(bytes.len() - 8);
    append_record(&mut bytes, PROVIDER, 0x14, &root);
    append_record(&mut bytes, PROVIDER_SIGNALS, 0x12, &list);
    append_record(&mut bytes, ANALOG_SIGNAL, 0x16, &signal(0));
    append_record(&mut bytes, ANALOG_SIGNAL, 0x16, &signal(1));
    append_record(&mut bytes, PROVIDER_DATA, 0x10, &row_bytes());
    append_record(&mut bytes, obss::END_TAG, 0, &[]);
    bytes
}

fn sample([frequency_hz, output_density, input_density, total_rms]: [f64; 4]) -> NoiseSample {
    NoiseSample {
        frequency_hz,
        output_density,
        input_density: Some(input_density),
        total_rms,
    }
}

#[test]
fn reads_independent_noise_records_and_writes_the_same_interleaved_rows() -> TestResult {
    let bytes = fixture();
    let mut archive = decode(&bytes)?;
    assert_eq!(encode(&archive)?, bytes);
    let first = [
        sample([20.0, 1.0, 2.0, 0.0]),
        sample([80.0, 3.0, 5.0, 17.0]),
    ];
    let second = [
        sample([20.0, 4.0, 5.0, 0.0]),
        sample([80.0, 6.0, 7.0, 37.0]),
    ];
    let channels = [
        NewNoiseChannel {
            name: "A",
            signal_id: 7,
            unit_code: 1,
            samples: &first,
        },
        NewNoiseChannel {
            name: "B",
            signal_id: 8,
            unit_code: 1,
            samples: &second,
        },
    ];
    let provider = new_noise_provider(3, 0.002, &channels)?;
    let written = provider.as_object();
    assert_eq!(written.records[4].payload, row_bytes());
    for (index, channel) in channels.into_iter().enumerate() {
        let original = archive.objects[0].analog_trace(index)?;
        assert_eq!(
            original.name,
            AnalogSignalName::Unicode(channel.name.into())
        );
        assert_eq!(original.signal_id, channel.signal_id);
        assert_eq!(
            original.samples,
            AnalogSamples::Noise(NoiseSamples {
                signal_amplitude: 0.002,
                unit_code: channel.unit_code,
                samples: channel.samples.to_vec(),
            })
        );
        assert_eq!(written.analog_trace(index)?, original);
        let signal = written.records[index + 2].payload;
        assert_eq!(
            &signal[301..321],
            &archive.objects[0].records[index + 2].payload[301..321]
        );
    }
    archive.objects[0].records[0].revision = 0x12;
    let AnalogSamples::Noise(legacy) = archive.objects[0].analog_trace(1)?.samples else {
        return Err("Expected Noise Analysis samples".into());
    };
    assert_eq!(legacy.signal_amplitude.to_bits(), 1.0_f64.to_bits());
    let rows = archive.objects[0].records[4].payload;
    archive.objects[0].records[4].payload = &rows[..56];
    assert!(archive.objects[0].analog_trace(0).is_err());
    Ok(())
}

#[test]
fn native_snr_display_keeps_the_mode_seven_boundary_values() {
    use tiara_signals::noise::NoiseDiagram::SignalToNoise;
    let first = sample([20.0, 1.0, 1.0, 0.0]);
    let next = sample([21.0, 1.0, 1.0, 1.0]);
    assert_eq!(noise_display_value(SignalToNoise, first, 1.0), Some(-100.0));
    assert_eq!(noise_display_value(SignalToNoise, first, 0.0), Some(-100.0));
    assert_eq!(noise_display_value(SignalToNoise, next, 0.0), Some(100.0));
    assert_eq!(noise_display_value(SignalToNoise, next, 10.0), Some(20.0));
}

#[test]
fn refuses_different_noise_grids_and_nonfinite_amplitude() {
    let first = [sample([20.0, 1.0, 2.0, 0.0])];
    let second = [sample([21.0, 4.0, 5.0, 0.0])];
    let channel = NewNoiseChannel {
        name: "A",
        signal_id: 7,
        unit_code: 1,
        samples: &first,
    };
    let other = NewNoiseChannel {
        name: "B",
        signal_id: 8,
        samples: &second,
        ..channel
    };
    assert!(new_noise_provider(3, 0.002, &[channel, other]).is_err());
    assert!(new_noise_provider(3, f64::NAN, &[channel]).is_err());
    let missing = [NoiseSample {
        input_density: None,
        ..first[0]
    }];
    assert!(
        new_noise_provider(
            3,
            0.002,
            &[NewNoiseChannel {
                samples: &missing,
                ..channel
            }]
        )
        .is_err()
    );
}
