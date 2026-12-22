use super::*;
use tiara_circuit::spice_netlist::SpeakerChannel;

#[test]
fn encodes_independent_transient_channels_with_names_and_exact_samples() -> TestResult {
    let first = AnalogSamples::Transient(vec![[0.0, -0.0], [1e-6, -2.0], [9e-6, 3.0]]);
    let second = AnalogSamples::Transient(vec![[1e-9, 4.0], [6e-6, 5.0]]);
    let channels = [
        NewAnalogChannel {
            name: "V(α)",
            signal_id: 7,
            samples: &first,
        },
        NewAnalogChannel {
            name: "V(β)",
            signal_id: u16::MAX,
            samples: &second,
        },
    ];
    let provider = new_analog_provider(3, &channels)?;
    let bytes = encode_charts(&[provider.as_object()], &[])?;
    let archive = decode(&bytes)?;
    let saved = &archive.objects[0];
    for (index, channel) in channels.into_iter().enumerate() {
        let trace = saved.analog_trace(index)?;
        assert_eq!(trace.name, AnalogSignalName::Unicode(channel.name.into()));
        assert_eq!(trace.signal_id, channel.signal_id);
        assert_eq!(&trace.samples, channel.samples);
    }
    // The sample block has no row padding or interpolation between the channels.
    let data = saved
        .records
        .last()
        .ok_or_else(|| invalid("Missing analog data"))?;
    assert_eq!(data.payload.len(), (3 + 2) * 2 * size_of::<f64>());
    assert_eq!(field_at::<8>(*data, 8)?, (-0.0_f64).to_le_bytes());
    assert_eq!(field_at::<8>(*data, 3 * 2 * 8)?, 1e-9_f64.to_le_bytes());
    Ok(())
}

#[test]
fn transient_speaker_metadata_and_interleaved_rows_follow_the_native_layout() -> TestResult {
    let left = AnalogSamples::Transient(vec![[0.0, 0.125], [0.25, 0.25]]);
    let right = AnalogSamples::Transient(vec![[0.0, -0.75], [0.25, -0.25]]);
    let channels = [
        NewAnalogChannel {
            name: "Left",
            signal_id: 0,
            samples: &left,
        },
        NewAnalogChannel {
            name: "Right",
            signal_id: 1,
            samples: &right,
        },
    ];
    let modes = [Some(SpeakerChannel::Left), Some(SpeakerChannel::Right)];
    let provider = new_transient_audio_provider(1, 48_000, &channels, &modes)?;
    let bytes = encode_charts(&[provider.as_object()], &[])?;
    let archive = decode(&bytes)?;
    let object = &archive.objects[0];
    assert_eq!(u32_at(object.records[0], 4)?, 48_000);
    for (index, operation) in channels.into_iter().zip(modes).enumerate() {
        let (channel, mode) = operation;
        let signal = object.records[index + 2];
        let signal_options = 30 + channel.name.encode_utf16().count() * 2;
        assert_eq!(signal.payload[signal_options + 2], u8::try_from(index + 2)?);
        assert_eq!(&object.analog_trace(index)?.samples, channel.samples);
        let metadata = object
            .analog_trace(index)?
            .speaker_audio
            .ok_or("Missing speaker audio")?;
        assert_eq!(Some(metadata.channel), mode);
        assert_eq!(metadata.sample_rate, 48_000);
    }
    let samples = object.records[4].payload;
    let expected = [0.0_f64, 0.125, -0.75, 0.25, 0.25, -0.25]
        .into_iter()
        .flat_map(f64::to_le_bytes)
        .collect::<Vec<_>>();
    assert_eq!(samples, expected);

    let mut legacy_root = provider.as_object();
    legacy_root.records[0].revision = 0x11;
    legacy_root.records[0].payload = &legacy_root.records[0].payload[..4];
    let metadata = legacy_root
        .analog_trace(1)?
        .speaker_audio
        .ok_or("Missing legacy audio")?;
    assert_eq!(metadata.sample_rate, 44_100);
    Ok(())
}

#[test]
fn encodes_dc_characteristic_and_frequency_samples() -> TestResult {
    let dc = AnalogSamples::DcSweep(vec![[3.0, 0.003], [2.0, 0.002], [1.0, 0.001]]);
    let characteristic = AnalogSamples::Characteristic(vec![[1.0, -0.5, 0.002], [3.0, 2.0, 0.003]]);
    let frequency = AnalogSamples::FrequencySweep(vec![
        FrequencySample {
            frequency_hz: 5.0,
            magnitude: 2.0,
            phase_radians: -0.25,
        },
        FrequencySample {
            frequency_hz: 25.0,
            magnitude: 0.5,
            phase_radians: -1.5,
        },
    ]);
    let inputs = [&dc, &characteristic, &frequency];
    let mut providers = Vec::new();
    for (index, samples) in inputs.into_iter().enumerate() {
        providers.push(new_analog_provider(
            u32::try_from(index + 1)?,
            &[NewAnalogChannel {
                name: "V(out)",
                signal_id: 1,
                samples,
            }],
        )?);
    }
    let objects = providers
        .iter()
        .map(NewSampleProvider::as_object)
        .collect::<Vec<_>>();
    let bytes = encode_charts(&objects, &[])?;
    let archive = decode(&bytes)?;
    for (object, (expected, paired)) in archive
        .objects
        .iter()
        .zip(inputs.into_iter().zip([0, 1, 1]))
    {
        assert_eq!(&object.analog_trace(0)?.samples, expected);
        let definition = object.records[2];
        let kind_at = 5 + "V(out)".len() * 2 + 18;
        assert_eq!(definition.payload[kind_at], paired);
    }
    Ok(())
}

#[test]
fn rejects_invalid_provider_geometry_and_signal_ids() {
    fn refuses(channels: &[NewAnalogChannel<'_>], message: &str) {
        assert!(
            matches!(new_analog_provider(1, channels), Err(error) if error.to_string().contains(message))
        );
    }

    let values = AnalogSamples::Transient(vec![[0.0, 0.0]]);
    let dc = AnalogSamples::DcSweep(vec![[0.0, 0.0]]);
    let invalid = AnalogSamples::Transient(vec![[0.0, f64::NAN]]);
    let channel = NewAnalogChannel {
        name: "A",
        signal_id: 1,
        samples: &values,
    };
    refuses(&[], "at least one channel");
    refuses(&[channel, channel], "Duplicate TDR signal ID 1");
    refuses(
        &[
            channel,
            NewAnalogChannel {
                signal_id: 2,
                samples: &dc,
                ..channel
            },
        ],
        "cannot mix sample modes",
    );
    refuses(
        &[NewAnalogChannel {
            samples: &invalid,
            ..channel
        }],
        "invalid sample",
    );
}
