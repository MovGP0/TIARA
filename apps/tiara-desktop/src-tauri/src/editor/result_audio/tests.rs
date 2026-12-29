use super::{AnalysisRun, Editor, SpeakerAudio, SpeakerChannel, SpeakerOutput, Workspace};
use crate::editor::{
    ResultPageAction,
    analysis::{NodalSamples, RunTable},
    editor_tests::test_file,
};
use tiara_circuit::spice_netlist::VoltageOutput;

const RATE: u32 = 44_100;

fn run() -> AnalysisRun {
    let columns = [
        "time", "V(1)", "Left 1", "Right", "Left 2", "Mono 1", "Mono 2",
    ];
    let speakers = [
        SpeakerChannel::Left,
        SpeakerChannel::Right,
        SpeakerChannel::Left,
        SpeakerChannel::Mono,
        SpeakerChannel::Mono,
    ];
    let outputs = speakers
        .iter()
        .zip(&columns[2..])
        .map(|(&channel, &name)| SpeakerOutput {
            channel,
            voltage: VoltageOutput {
                name: name.into(),
                node: "1".into(),
                reference: "0".into(),
            },
        })
        .collect::<Vec<_>>();
    let step = f64::from(RATE).recip();
    AnalysisRun {
        id: "audio".into(),
        curve_groups: Vec::new(),
        output_groups: Vec::new(),
        processing: crate::editor::post_processor::Page::default(),
        sample_revision: Some("initial".into()),
        curve_width: 1,
        title: "Native transient".into(),
        engine: "Built-in solver",
        summary: String::new(),
        domain: "time",
        table: RunTable {
            columns: columns.into_iter().map(str::to_owned).collect(),
            rows: vec![
                vec![0.0, 1.0, 0.25, -0.5, 0.5, 0.0, 0.0],
                vec![step, 1.0, 0.25, -0.5, 0.5, -1.5, 0.25],
                vec![step * 2.0, 1.0, 0.25, -0.5, 0.5, 1.5, 0.25],
            ],
        },
        plots: None,
        archive: None,
        fourier_series: None,
        noise: None,
        phasor_diagram: None,
        speaker_audio: Some(SpeakerAudio::transient(2, &outputs)),
        nodal: NodalSamples::default(),
    }
}

fn check_pcm(bytes: &[u8], channels: u16, expected: &[i16]) {
    assert_eq!(&bytes[..4], b"RIFF");
    assert_eq!(&bytes[8..12], b"WAVE");
    assert_eq!(&bytes[12..20], b"fmt \x10\0\0\0");
    assert_eq!(&bytes[20..22], &1_u16.to_le_bytes());
    assert_eq!(&bytes[22..24], &channels.to_le_bytes());
    assert_eq!(&bytes[24..28], &RATE.to_le_bytes());
    assert_eq!(
        &bytes[28..32],
        &(RATE * u32::from(channels) * 2).to_le_bytes()
    );
    assert_eq!(&bytes[32..34], &(channels * 2).to_le_bytes());
    assert_eq!(&bytes[34..36], &16_u16.to_le_bytes());
    assert_eq!(&bytes[36..40], b"data");
    assert_eq!(bytes.len(), 44 + expected.len() * 2);
    for (offset, size) in [(4, bytes.len() - 8), (40, bytes.len() - 44)] {
        let declared = u32::from_le_bytes(std::array::from_fn(|index| bytes[offset + index]));
        assert_eq!(declared as usize, size);
    }
    for (sample, bytes) in expected.iter().zip(bytes[44..].as_chunks::<2>().0) {
        assert_eq!(bytes, &sample.to_le_bytes());
    }
}

#[test]
fn native_stereo_products_and_sums_reach_the_correct_pcm_channels() -> Result<(), String> {
    use tiara_circuit::spice_netlist::Netlist;
    use tiara_simulation::dc_solver;
    // Two constant inputs and two independent controls. Reverse both
    // controls halfway through to expose channel or sign swaps.
    let step = f64::from(RATE).recip();
    let mut lines = Vec::from(
        [
            "V1 a 0 0.375",
            "V2 b 0 -0.125",
            "B1 u1 0 V=1*V(b)*V(c)",
            "B2 u2 0 V=1*V(a)*V(d)",
            "B4 u4 0 V=1*V(b)*V(d)",
            "B5 u5 0 V=1*V(a)*V(c)",
            "E3a s3 0 u1 0 1",
            "E3 left s3 u2 0 1",
            "E6a s6 0 u4 0 1",
            "E6 right s6 u5 0 1",
            "Rleft left 0 1e6",
            "Rright right 0 1e6",
        ]
        .map(str::to_owned),
    );
    for (name, node, first, second) in [("V3", "c", -1, 1), ("V4", "d", 1, -1)] {
        lines.push(format!(
            "{name} {node} 0 PWL(0 {first} {step:e} {first} {:e} {second})",
            step * 2.0
        ));
    }
    for node in ["a", "b", "c", "d", "u1", "u2", "u4", "u5"] {
        let resistance = if node.len() == 1 { 5000 } else { 100_000 };
        lines.push(format!("R{node} {node} 0 {resistance}"));
    }
    let solved = dc_solver::transient(
        &Netlist {
            lines,
            ..Netlist::default()
        },
        step,
        step * 2.0,
    )
    .map_err(|why| why.to_string())?;
    let left = solved.column("V(left)").ok_or("Missing left output")?;
    let right = solved.column("V(right)").ok_or("Missing right output")?;
    let mut result = run();
    result.table.columns.truncate(4);
    result.table.rows = solved
        .rows
        .iter()
        .enumerate()
        .map(|(i, row)| vec![row[0], 0.0, left[i], right[i]])
        .collect();
    let outputs = [SpeakerChannel::Left, SpeakerChannel::Right].map(|channel| SpeakerOutput {
        channel,
        voltage: VoltageOutput {
            name: "speaker".into(),
            node: "1".into(),
            reference: "0".into(),
        },
    });
    result.speaker_audio = Some(SpeakerAudio::transient(2, &outputs));
    let mut editor = Editor::default();
    editor.result_pages.publish(result)?;
    let bytes = editor
        .prepare_result_audio("audio", Some("initial"), 0, Some(&[3, 2]))?
        .encode()?;
    check_pcm(&bytes, 2, &[16384, -16384, -16384, 16384]);
    Ok(())
}

#[test]
fn result_audio_uses_only_pcm_grid_points_already_reached() -> Result<(), String> {
    let mut editor = Editor::default();
    let mut result = run();
    result.table.rows.truncate(2);
    result.table.rows[0][3] = 0.0;
    result.table.rows[0][4] = 0.0;
    result.table.rows[1][0] = 1.75 / f64::from(RATE);
    result.table.rows[1][3] = 0.4375;
    result.table.rows[1][4] = 0.875;
    editor.result_pages.publish(result)?;
    let bytes = editor
        .prepare_result_audio("audio", Some("initial"), 0, Some(&[3, 4]))?
        .encode()?;
    check_pcm(&bytes, 2, &[16384, 8192]);
    Ok(())
}

#[test]
fn result_audio_honors_curve_order_mono_clipping_and_stereo_silence() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.result_pages.publish(run())?;
    let encode = |selection| {
        editor
            .prepare_result_audio("audio", Some("initial"), 0, selection)?
            .encode()
    };

    check_pcm(&encode(None)?, 1, &[-32768, 32767]);
    check_pcm(&encode(Some(&[6, 5, 3]))?, 1, &[-32768, 32767]);
    check_pcm(
        &encode(Some(&[4, 3, 2]))?,
        2,
        &[16384, -16384, 16384, -16384],
    );
    check_pcm(&encode(Some(&[3]))?, 2, &[0, -16384, 0, -16384]);
    check_pcm(&encode(Some(&[4, 1]))?, 2, &[16384, 0, 16384, 0]);
    Ok(())
}

#[test]
fn result_audio_rejects_invalid_columns_and_result_replacement() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.result_pages.publish(run())?;
    for selection in [&[][..], &[1], &[0, 3], &[3, 7]] {
        assert!(
            editor
                .prepare_result_audio("audio", Some("initial"), 0, Some(selection))
                .is_err()
        );
    }
    assert!(editor.prepare_result_audio("audio", None, 0, None).is_err());

    let prepared = editor.prepare_result_audio("audio", Some("initial"), 0, None)?;
    editor.validate_result_audio(&prepared)?;
    let mut replaced = run();
    replaced.sample_revision = Some("new-samples".into());
    editor.result_pages.replace(replaced)?;
    assert!(editor.validate_result_audio(&prepared).is_err());
    let prepared = editor.prepare_result_audio("audio", Some("new-samples"), 0, None)?;
    editor.change_result_page(ResultPageAction::Delete { id: "audio".into() })?;
    assert!(editor.validate_result_audio(&prepared).is_err());
    Ok(())
}

#[test]
fn result_audio_rejects_unrepresentable_file_size_before_resampling() -> Result<(), String> {
    let mut editor = Editor::default();
    let mut huge = run();
    huge.table.rows[2][0] = 100_000.0;
    editor.result_pages.publish(huge)?;
    let prepared = editor.prepare_result_audio("audio", Some("initial"), 0, None)?;
    let error = prepared
        .encode()
        .err()
        .ok_or("Expected the RIFF size limit to be checked")?;
    assert!(error.contains("WAV size field"), "{error}");
    Ok(())
}

#[test]
fn result_wav_export_writes_selected_channels_and_preserves_a_file_on_stale_export()
-> Result<(), String> {
    let path = test_file("result-export.wav").map_err(|why| why.to_string())?;
    let mut workspace = Workspace::default();
    workspace.active_mut().result_pages.publish(run())?;

    let selected = workspace
        .active()
        .result_audio_source("audio", Some("initial"))?
        .prepare(0, Some(&[3, 4]))?;
    workspace.finish_result_audio_export(&selected, &selected.encode()?, &path)?;
    let stereo = std::fs::read(&path).map_err(|why| why.to_string())?;
    check_pcm(&stereo, 2, &[16384, -16384, 16384, -16384]);

    let fallback = workspace
        .active()
        .result_audio_source("audio", Some("initial"))?
        .prepare(0, None)?;
    workspace.finish_result_audio_export(&fallback, &fallback.encode()?, &path)?;
    let mono = std::fs::read(&path).map_err(|why| why.to_string())?;
    check_pcm(&mono, 1, &[-32768, 32767]);

    workspace
        .active_mut()
        .change_result_page(ResultPageAction::Delete { id: "audio".into() })?;
    assert!(
        workspace
            .finish_result_audio_export(&selected, &stereo, &path)
            .is_err()
    );
    assert_eq!(std::fs::read(&path).map_err(|why| why.to_string())?, mono);
    std::fs::remove_file(&path).map_err(|why| why.to_string())
}

#[test]
fn result_wav_export_checks_curve_eligibility_after_capturing_the_page() -> Result<(), String> {
    let mut editor = Editor::default();
    let mut result = run();
    result.speaker_audio = None;
    editor.result_pages.publish(result)?;
    for (selection, expected) in [
        (None, "The first curve group has no speaker audio."),
        (Some(&[1][..]), "The selected curves have no speaker audio."),
    ] {
        let source = editor.result_audio_source("audio", Some("initial"))?;
        assert_eq!(
            source.prepare(0, selection).err().as_deref(),
            Some(expected)
        );
    }
    Ok(())
}
