use super::{
    AnalysisRun, Editor, generator_transient, native_test_payload, replace_triangle_signal,
};
use std::io::Cursor;
use std::path::Path;

use tiara_circuit::obss::Container;
use tiara_formats::wav_audio::{ChannelCount, pcm_wave_header};

fn excitation_column(result: &AnalysisRun) -> Result<usize, String> {
    result
        .table
        .columns
        .iter()
        .position(|name| name.starts_with("Excitation "))
        .ok_or_else(|| "Missing WAV excitation column".into())
}

#[test]
fn native_stereo_example_routes_the_four_products_to_the_saved_speaker_channels()
-> Result<(), String> {
    use tiara_circuit::spice_netlist::{SpeakerChannel, speaker_outputs};

    let Some(directory) = std::env::var_os("TIARA_EXAMPLES")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("TIARA_TINA_HOME").map(|p| Path::new(&p).join("Examples")))
    else {
        return Ok(());
    };
    let path = directory.join("WAV file examples/Stereo Field Rotating Effect.TSC");
    let mut editor = Editor::default();
    editor.open(&path)?;
    let speakers = speaker_outputs(editor.sheet.document())?;
    let channels: Vec<_> = speakers
        .iter()
        .map(|speaker| (speaker.voltage.name.as_str(), speaker.channel))
        .collect();
    assert_eq!(
        channels,
        [
            ("SP2", SpeakerChannel::Left),
            ("SP1:", SpeakerChannel::Right)
        ]
    );
    let settings = editor.native_transient_settings()?;
    let result = super::run(&mut editor, super::AnalysisRequest::Transient { settings })?;
    assert_eq!(result.engine, "Built-in solver");
    let index = |name: &str| {
        result
            .table
            .columns
            .iter()
            .position(|label| label == name)
            .ok_or_else(|| format!("Missing {name} in {:?}", result.table.columns))
    };
    let [vg1, vg2, vg3, vg4] =
        ["VG1", "VG2", "VG3", "VG4"].map(|name| index(&format!("Excitation V({name})")));
    let (vg1, vg2, vg3, vg4) = (vg1?, vg2?, vg3?, vg4?);
    let left = index("SP2")?;
    let right = index("SP1:")?;
    let mut peak = 0.0_f64;
    for row in &result.table.rows {
        // The two products feeding each summer are read directly from the
        // four independent drives, including the initial operating point.
        let expected_left = row[vg2].mul_add(row[vg3], row[vg1] * row[vg4]);
        let expected_right = row[vg2].mul_add(row[vg4], row[vg1] * row[vg3]);
        assert!(
            (row[left] - expected_left).abs() < 1e-8,
            "SP2 at {}",
            row[0]
        );
        assert!(
            (row[right] - expected_right).abs() < 1e-8,
            "SP1 at {}",
            row[0]
        );
        peak = peak.max((expected_left - expected_right).abs());
    }
    assert!(peak > 1e-4);
    assert!(
        result
            .table
            .rows
            .last()
            .is_some_and(|row| (row[0] - 5.0).abs() < 1e-8)
    );
    Ok(())
}

#[test]
fn native_wav_generator_drives_the_shipped_speaker_load() -> Result<(), String> {
    let Some(installation) = std::env::var_os("TIARA_TINA_HOME") else {
        return Ok(());
    };
    let directory = Path::new(&installation).join("Examples/WAV file examples");
    let mut editor = Editor::default();
    let circuit = editor.open(&directory.join("Simple playback.TSC"))?;
    let speaker = circuit
        .parts
        .iter()
        .find(|part| part.label == "SP1")
        .ok_or("Missing speaker in the shipped circuit")?;
    assert_eq!(speaker.kind, "Speaker");
    assert_eq!(speaker.pins.len(), 2);
    let result = generator_transient(&mut editor, "50m")?;
    assert_eq!(result.engine, "Built-in solver");
    let column = excitation_column(&result)?;
    let output = result
        .table
        .columns
        .iter()
        .position(|name| name == "SP1")
        .ok_or("Missing speaker voltage")?;
    let current = result
        .table
        .columns
        .iter()
        .position(|name| name == "I(V1)")
        .ok_or("Missing source current with the speaker connected")?;
    let wav = std::fs::read(directory.join("jazz.wav")).map_err(|error| error.to_string())?;
    // The original file has its stereo PCM payload at byte 46. Calculate its
    // mono voltage from the two signed words without using the production reader.
    let frame = |index: usize| {
        let at = 46 + index * 4;
        let left = i16::from_le_bytes([wav[at], wav[at + 1]]);
        let right = i16::from_le_bytes([wav[at + 2], wav[at + 3]]);
        (f64::from(left) + f64::from(right)) / 65_536.0
    };
    assert!(result.table.rows.iter().any(|row| row[column].abs() > 0.0));
    let frame_numbers: Vec<_> = (0..=2206).map(f64::from).collect();
    for row in &result.table.rows {
        let phase = row[0] * 44_100.0;
        let index = frame_numbers.partition_point(|&number| number <= phase) - 1;
        let first = frame(index);
        let expected = (frame(index + 1) - first).mul_add(phase.fract(), first);
        assert!(
            (row[column] - expected).abs() < 1e-12,
            "time {}, value {}",
            row[0],
            row[column]
        );
        // The installed example drives the speaker directly with zero source
        // resistance. Its configured 1 MΩ load draws V/R at every sample.
        assert!((row[current] + expected / 1e6).abs() < 1e-14);
        assert!((row[output] - expected).abs() < 1e-12);
    }
    let metadata = serde_json::to_value(&result.speaker_audio).map_err(|why| why.to_string())?;
    assert_eq!(
        metadata,
        serde_json::json!({ "sampleRate": 44100, "curves": [{ "column": output, "channel": "mono" }] })
    );
    let prepared = editor.prepare_result_audio(
        &result.id,
        result.sample_revision.as_deref(),
        0,
        Some(&[output]),
    )?;
    let bytes = prepared.encode()?;
    editor.validate_result_audio(&prepared)?;
    assert_eq!(bytes.len(), 44 + 2205 * 2);
    for (frame_number, word) in (1..=2205).zip(bytes[44..].as_chunks::<2>().0) {
        let value = f64::from(i16::from_le_bytes([word[0], word[1]]));
        // The WAV resampler interpolates the circuit's solved samples. Its
        // uniform output times can fall between the solver's adaptive steps.
        let time = f64::from(frame_number) / 44_100.0;
        let next = result.table.rows.partition_point(|row| row[0] < time);
        let (before, after) = (&result.table.rows[next - 1], &result.table.rows[next]);
        let share = (time - before[0]) / (after[0] - before[0]);
        let expected = (after[output] - before[output]).mul_add(share, before[output]);
        assert!(f64::mul_add(expected, -32_768.0, value).abs() <= 0.500_001);
    }
    Ok(())
}

#[test]
fn native_speaker_voltage_follows_a_series_resistance_divider() -> Result<(), String> {
    let Some(installation) = std::env::var_os("TIARA_TINA_HOME") else {
        return Ok(());
    };
    let circuit = Path::new(&installation).join("Examples/WAV file examples/Simple playback.TSC");
    let (mut bytes, mut records) = native_test_payload(&circuit)?;
    let generator = Container::open(Cursor::new(&records))
        .and_then(|mut container| container.find(0x0211))
        .map_err(|why| why.to_string())?
        .ok_or("Missing voltage generator")?;
    assert_eq!(generator.sub, 0x42);
    let end = usize::try_from(generator.data_at).map_err(|why| why.to_string())?
        + generator.size as usize;
    // This revision ends with the binary64 source resistance and two pairs
    // of state/value bytes for the I/O and fault settings.
    assert_eq!(&records[end - 12..end - 4], &0.0_f64.to_le_bytes());
    records[end - 12..end - 4].copy_from_slice(&500_000.0_f64.to_le_bytes());
    bytes.extend_from_slice(&records[11..]);

    let directory = super::super::super::editor_tests::test_file("speaker-divider")
        .map_err(|why| why.to_string())?;
    let fixture = directory.join("Divider.tsc");
    let source = directory.join("jazz.wav");
    let exercise = || {
        std::fs::create_dir_all(&directory).map_err(|why| why.to_string())?;
        std::fs::write(&source, owned_wave()).map_err(|why| why.to_string())?;
        std::fs::write(&fixture, &bytes).map_err(|why| why.to_string())?;
        let mut editor = Editor::default();
        editor.open(&fixture)?;
        let result = generator_transient(&mut editor, "1.953125m")?;
        let output = result
            .table
            .columns
            .iter()
            .position(|name| name == "SP1")
            .ok_or("Missing speaker voltage")?;
        let ratio = 1e6 / (500e3 + 1e6);
        assert!(result.table.rows.iter().any(|row| row[output].abs() > 0.01));
        for row in result.table.rows {
            let frame = row[0] * 1024.0;
            let input = if frame <= 1.0 {
                -0.25 * frame
            } else {
                (frame - 1.0).mul_add(0.4375, -0.25)
            };
            assert!(f64::mul_add(input, -ratio, row[output]).abs() < 1e-12);
        }
        Ok(())
    };
    let result = exercise();
    for path in [&source, &fixture] {
        let _ = std::fs::remove_file(path);
    }
    let _ = std::fs::remove_dir(&directory);
    result
}

fn envelope(flags: u8, path: &str, data: Option<&[u8]>) -> Result<Vec<u8>, String> {
    let length = u8::try_from(path.len() + 1).map_err(|error| error.to_string())?;
    let mut signal = vec![10, flags, length];
    signal.extend_from_slice(path.as_bytes());
    signal.push(0);
    signal.extend(2.0_f64.to_le_bytes());
    if let Some(data) = data {
        signal.extend(
            u32::try_from(data.len())
                .map_err(|error| error.to_string())?
                .to_le_bytes(),
        );
        signal.extend_from_slice(data);
    }
    replace_triangle_signal(signal)
}

pub(super) fn owned_wave() -> Vec<u8> {
    let mut bytes = pcm_wave_header(6, 1024, ChannelCount::Stereo).to_vec();
    // Right: 1/2, -1, 1/4. Left: -1/2, 1/2, 1/8.
    bytes.extend(
        [-16384_i16, 16384, 16384, -32768, 4096, 8192]
            .into_iter()
            .flat_map(i16::to_le_bytes),
    );
    bytes
}

#[test]
fn native_wav_generator_repeats_embedded_right_channel_with_bias() -> Result<(), String> {
    let path = super::super::super::editor_tests::test_file("generator-wav-embedded.tsc")
        .map_err(|error| error.to_string())?;
    let exercise = || {
        let bytes = envelope(0x92, "<embedded>", Some(&owned_wave()))?;
        std::fs::write(&path, &bytes).map_err(|error| error.to_string())?;
        let mut editor = Editor::default();
        let snapshot = editor.open(&path)?;
        let part = snapshot
            .parts
            .iter()
            .find(|part| part.label == "VG1")
            .ok_or("Missing WAV generator")?;
        editor.edit(crate::Edit::Value {
            id: part.id.number(),
            value: "0.5".into(),
        })?;
        let result = generator_transient(&mut editor, "7.8125m")?;
        assert_eq!(result.engine, "Built-in solver");
        let column = excitation_column(&result)?;
        assert!(result.table.rows.iter().any(|row| row[0] * 1024.0 > 6.0));
        for row in &result.table.rows {
            let phase = (row[0] * 1024.0) % 3.0;
            let expected = if phase < 1.0 {
                phase.mul_add(-3.0, 1.5)
            } else if phase < 2.0 {
                phase.mul_add(2.5, -4.0)
            } else {
                phase.mul_add(-0.5, 2.0)
            };
            assert!(
                (row[column] - expected).abs() < 1e-11,
                "time {}, value {}",
                row[0],
                row[column]
            );
        }
        let repeated = super::run(&mut editor, super::AnalysisRequest::Repeat)?;
        assert_eq!(result.table.rows, repeated.table.rows);
        editor.save(&path)?;
        let mut reopened = Editor::default();
        reopened.open(&path)?;
        assert_eq!(
            result.table.rows,
            generator_transient(&mut reopened, "7.8125m")?.table.rows
        );
        Ok(())
    };
    let result = exercise();
    let _ = std::fs::remove_file(path);
    result
}

#[test]
fn native_wav_generator_resolves_absolute_file_and_names_a_missing_relative_file()
-> Result<(), String> {
    let circuit = super::super::super::editor_tests::test_file("generator-wav-linked.tsc")
        .map_err(|error| error.to_string())?;
    let audio = circuit.with_extension("wav");
    let exercise = || {
        let absolute = audio.canonicalize().map_err(|error| error.to_string())?;
        let display = absolute.to_str().ok_or("The test file path is not UTF-8")?;
        let bytes = envelope(0x41, display, None)?;
        std::fs::write(&circuit, bytes).map_err(|error| error.to_string())?;
        let mut editor = Editor::default();
        editor.open(&circuit)?;
        // The clipped run ends in the final fade to silence, before the
        // file duration at three frames.
        let result = generator_transient(&mut editor, "2.685546875m")?;
        let column = excitation_column(&result)?;
        for row in &result.table.rows {
            let phase = row[0] * 1024.0;
            let expected = if phase < 1.0 {
                phase.mul_add(2.0, -1.0)
            } else if phase < 2.0 {
                phase.mul_add(-0.75, 1.75)
            } else {
                phase.mul_add(-0.25, 0.75)
            };
            assert!(
                (row[column] - expected).abs() < 1e-11,
                "time {}, value {}",
                row[0],
                row[column]
            );
        }
        let bytes = envelope(0, "missing-wave-input.wav", None)?;
        std::fs::write(&circuit, bytes).map_err(|error| error.to_string())?;
        editor.open(&circuit)?;
        let error = generator_transient(&mut editor, "1m")
            .err()
            .ok_or("Missing WAV reference was accepted")?;
        assert!(
            error.contains("VG1") && error.contains("missing-wave-input.wav"),
            "{error}"
        );
        Ok(())
    };
    std::fs::write(&audio, owned_wave()).map_err(|error| error.to_string())?;
    let result = exercise();
    let _ = std::fs::remove_file(circuit);
    let _ = std::fs::remove_file(audio);
    result
}

// Four little-endian PCM widths with the same exact binary fractions.
// Use the high bytes of each signed 32-bit sample. Only 8-bit PCM is biased.
fn stereo_pcm(width: u16) -> Vec<u8> {
    let block = 2 * width;
    let length = 3 * u32::from(block);
    let mut bytes = b"RIFF".to_vec();
    bytes.extend((36 + length).to_le_bytes());
    bytes.extend(b"WAVEfmt \x10\0\0\0\x01\0\x02\0");
    bytes.extend(1024_u32.to_le_bytes());
    bytes.extend((1024 * u32::from(block)).to_le_bytes());
    bytes.extend(block.to_le_bytes());
    bytes.extend((8 * width).to_le_bytes());
    bytes.extend(b"data");
    bytes.extend(length.to_le_bytes());
    for sample in [i32::MIN, 1 << 29, 1 << 30, -(3 << 29), -(1 << 30), 1 << 30] {
        let raw = sample.to_le_bytes();
        if width == 1 {
            bytes.push(raw[3] ^ 0x80);
        } else {
            bytes.extend_from_slice(&raw[4 - usize::from(width)..]);
        }
    }
    bytes
}

#[test]
fn wav_interpolates_each_channel_and_the_mix_through_the_last_frame() -> Result<(), String> {
    let path = super::super::super::editor_tests::test_file("generator-wav-widths.tsc")
        .map_err(|why| why.to_string())?;
    let exercise = || {
        for width in 1..=4 {
            let bytes = stereo_pcm(width);
            let pad = if width == 1 { -1. } else { 0. };
            for channel in 0..=2 {
                let circuit = envelope(0x10 | channel, "<embedded>", Some(&bytes))?;
                std::fs::write(&path, circuit).map_err(|why| why.to_string())?;
                let mut editor = Editor::default();
                editor.open(&path)?;
                let result = generator_transient(&mut editor, "3.90625m")?;
                let column = excitation_column(&result)?;
                let mut checked = [false; 4];
                for row in &result.table.rows {
                    let phase = row[0] * 1024.;
                    let interpolate = |[a, b, c]: [f64; 3]| {
                        if phase < 1. {
                            (b - a).mul_add(phase, a)
                        } else if phase < 2. {
                            (c - b).mul_add(phase - 1., b)
                        } else if phase < 3. {
                            (pad - c).mul_add(phase - 2., c)
                        } else {
                            pad
                        }
                    };
                    let left = interpolate([-1., 0.5, -0.5]);
                    let right = interpolate([0.25, -0.75, 0.5]);
                    // The stored maximum level is 2. Channel zero averages
                    // the interpolated channels before applying this gain.
                    let expected = match channel {
                        1 => 2. * left,
                        2 => 2. * right,
                        _ => left + right,
                    };
                    assert!(
                        (row[column] - expected).abs() < 1e-11,
                        "width {width}, channel {channel}, frame {phase}: {} vs {expected}",
                        row[column]
                    );
                    for (n, seen) in (0..4).zip(&mut checked) {
                        *seen |= f64::from(n) < phase && phase < f64::from(n + 1);
                    }
                }
                assert!(
                    checked.into_iter().all(|seen| seen),
                    "missing interpolation interval"
                );
            }
        }
        Ok(())
    };
    let result = exercise();
    let _ = std::fs::remove_file(path);
    result
}
