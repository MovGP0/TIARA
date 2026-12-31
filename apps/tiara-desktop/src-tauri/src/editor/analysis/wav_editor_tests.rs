use std::fs;
use std::path::Path;

use super::{Editor, generator_excitation_column, generator_transient, native_example};
use crate::Edit;
use tiara_circuit::schematic_document::Id;
use tiara_circuit::schematic_file::{GeneratorSignal, GeneratorSignalKind};

fn draft(path: String, channel: &str, embed: bool) -> GeneratorSignal {
    GeneratorSignal {
        kind: GeneratorSignalKind::Wav,
        values: vec![
            path,
            "2".into(),
            channel.into(),
            "0".into(),
            "1".into(),
            u8::from(embed).to_string(),
        ],
    }
}

#[test]
fn native_wav_path_conversion_is_session_bound_and_preserves_the_source() -> Result<(), String> {
    let mut editor = Editor::default();
    let circuit = native_example("analog/filter.tsc");
    let id = editor
        .open(&circuit)?
        .parts
        .iter()
        .find(|part| part.label == "Vin")
        .ok_or("Missing Vin")?
        .id;
    let before = editor.edit(Edit::Select {
        id: Some(id.number()),
    })?;
    let pending = editor.component_properties(id.number())?;
    let session = &pending.session;
    let source = native_example("audio/stéréo.wav");
    let full = source.to_str().ok_or("Invalid fixture path")?;
    let relative = editor.convert_wav_path(session, full, false)?;
    assert_eq!(Path::new(&relative), Path::new("../audio/stéréo.wav"));
    let linked = editor.convert_wav_path(session, r"..\audio\stéréo.wav", true)?;
    assert!(Path::new(&linked).is_absolute());
    assert_eq!(editor.convert_wav_path(session, &linked, false)?, relative);
    assert_eq!(
        editor.convert_wav_path(session, &relative, false)?,
        relative
    );
    assert_eq!(editor.convert_wav_path(session, full, true)?, full);

    #[cfg(windows)]
    {
        editor.path = Some(r"C:\Schematics\filter.tsc".into());
        assert_eq!(
            editor.convert_wav_path(session, r"c:\schematics\Drive.WAV", false)?,
            "Drive.WAV"
        );
        assert!(
            editor
                .convert_wav_path(session, r"D:\drive.wav", false)
                .is_err()
        );
        assert!(
            editor
                .convert_wav_path(session, r"D:drive.wav", true)
                .is_err()
        );
    }

    for base in [None, Some("filter.tsc".into())] {
        editor.path = base;
        for absolute in [false, true] {
            for unchanged in ["", "<embedded>"] {
                assert_eq!(
                    editor.convert_wav_path(session, unchanged, absolute)?,
                    unchanged
                );
            }
            let path = if absolute { &relative } else { full };
            let error = editor
                .convert_wav_path(session, path, absolute)
                .unwrap_err();
            assert!(error.contains("circuit directory"), "{error}");
        }
    }

    editor.path = Some(circuit);
    editor.cancel_component_properties(session);
    assert!(editor.convert_wav_path(session, "", true).is_err());
    let after = editor.snapshot();
    assert_eq!(after.parts, before.parts);
    assert_eq!(after.can_undo, before.can_undo);
    assert_eq!(after.modified, before.modified);
    Ok(())
}

#[test]
fn native_wav_editor_authors_a_link_then_embeds_and_reopens_without_the_file() -> Result<(), String>
{
    let directory = super::super::super::editor_tests::test_file("wav-editor")
        .map_err(|why| why.to_string())?;
    let circuit = directory.join("editable.tsc");
    let source = directory.join("stéréo.wav");
    let malformed = directory.join("bad.wav");
    let exercise = || {
        fs::create_dir_all(&directory).map_err(|why| why.to_string())?;
        fs::copy(native_example("analog/filter.tsc"), &circuit).map_err(|why| why.to_string())?;
        fs::write(&source, super::wav_tests::owned_wave()).map_err(|why| why.to_string())?;
        fs::write(&malformed, b"wrong format").map_err(|why| why.to_string())?;
        let mut editor = Editor::default();
        let snapshot = editor.open(&circuit)?;
        let id = snapshot
            .parts
            .iter()
            .find(|part| part.label == "Vin")
            .ok_or("Missing Vin")?
            .id;
        let before = editor.edit(Edit::Select {
            id: Some(id.number()),
        })?;
        let pending = editor.component_properties(id.number())?;
        let linked = check_wav_draft(&editor, &pending.session, &source, &malformed)?;
        editor.cancel_component_properties(&pending.session);
        let error = editor
            .read_wav_audio(&pending.session, "stéréo.wav", false)
            .unwrap_err();
        assert!(error.contains("session is no longer active"), "{error}");
        assert_eq!(editor.snapshot().parts, before.parts);
        assert_eq!(editor.snapshot().can_undo, before.can_undo);

        let session = editor.component_properties(id.number())?.session;
        let invalid = draft("missing.wav".into(), "0", true);
        let error = editor
            .apply_component_properties_with_signal(
                &session,
                "Do not change".into(),
                "0.5".into(),
                Some(&invalid),
            )
            .unwrap_err();
        assert!(
            error.contains("Vin") && error.contains("missing.wav"),
            "{error}"
        );
        assert_eq!(editor.snapshot().parts, before.parts);
        assert_eq!(editor.snapshot().can_undo, before.can_undo);
        let accepted = editor.apply_component_properties_with_signal(
            &session,
            "Vin".into(),
            "0.5".into(),
            Some(&linked),
        )?;
        assert_eq!(editor.edit(Edit::Undo {})?.parts, before.parts);
        assert_eq!(editor.edit(Edit::Redo {})?.parts, accepted.parts);
        editor.save(&circuit)?;
        check_reopened_wave(&circuit, &source, id, linked)
    };
    let result = exercise();
    for path in [&circuit, &source, &malformed] {
        let _ = fs::remove_file(path);
    }
    let _ = fs::remove_dir(&directory);
    result
}

fn check_wav_draft(
    editor: &Editor,
    session: &str,
    source: &Path,
    malformed: &Path,
) -> Result<GeneratorSignal, String> {
    let invalid = editor.load_wav_file(session, malformed, false).unwrap_err();
    assert!(invalid.contains("bad.wav") && invalid.contains("RIFF/WAVE"));
    let invalid = editor
        .read_wav_audio(session, "bad.wav", false)
        .unwrap_err();
    assert!(invalid.contains("RIFF/WAVE"), "{invalid}");
    let chosen = editor.load_wav_file(session, source, false)?;
    assert!(!chosen.absolute);
    assert_eq!(chosen.path, "stéréo.wav");
    let absolute = editor.convert_wav_path(session, &chosen.path, true)?;
    assert_eq!(
        Path::new(&absolute)
            .canonicalize()
            .map_err(|why| why.to_string())?,
        source.canonicalize().map_err(|why| why.to_string())?
    );
    assert_eq!(
        editor.convert_wav_path(session, &absolute, false)?,
        chosen.path
    );
    let original_audio = super::wav_tests::owned_wave();
    assert_eq!(
        editor.read_wav_audio(session, &chosen.path, false)?,
        original_audio
    );
    assert_eq!(
        editor.read_wav_audio(session, &absolute, true)?,
        original_audio
    );
    let mut absolute_signal = draft(absolute, "2", false);
    absolute_signal.values[3] = "1".into();
    let right = editor.preview_component_signal(session, "0.5", &absolute_signal)?;
    assert_eq!(right.wav_channels, Some(2));
    for (channel, level) in [("0", 0.5), ("1", -0.5), ("2", 1.5)] {
        let preview = editor.preview_component_signal(
            session,
            "0.5",
            &draft(chosen.path.clone(), channel, false),
        )?;
        assert_eq!(
            preview.points[0].map(f64::to_bits),
            [0.0, level].map(f64::to_bits)
        );
        assert_eq!(preview.wav_channels, Some(2));
        if channel == "2" {
            assert_eq!(preview.points, right.points);
            assert_eq!(
                &preview.points[preview.points.len() - 2..],
                &[[3.0 / 1024.0, 0.5], [3.0 / 1024.0, 1.5]]
            );
        }
    }
    let error = editor
        .preview_component_signal(session, "0.5", &draft("missing.wav".into(), "0", true))
        .unwrap_err();
    assert!(error.contains("missing.wav"), "{error}");
    Ok(draft(chosen.path, "2", false))
}

fn check_reopened_wave(
    circuit: &Path,
    source: &Path,
    id: Id,
    mut linked: GeneratorSignal,
) -> Result<(), String> {
    let mut editor = Editor::default();
    editor.open(circuit)?;
    editor.edit(Edit::Select {
        id: Some(id.number()),
    })?;
    let pending = editor.component_properties(id.number())?;
    assert_eq!(pending.generator_signal, Some(linked.clone()));
    let expected = generator_transient(&mut editor, "6m")?;
    let column = generator_excitation_column(&expected)?;
    assert!(
        expected
            .table
            .rows
            .iter()
            .any(|row| row[0] > 4e-3 && row[column] < 0.0)
    );

    let pending = editor.component_properties(id.number())?;
    let absolute = editor.load_wav_file(&pending.session, source, true)?;
    assert!(absolute.absolute);
    linked.values[0] = absolute.path;
    linked.values[3] = "1".into();
    editor.apply_component_properties_with_signal(
        &pending.session,
        "Vin".into(),
        "0.5".into(),
        Some(&linked),
    )?;
    editor.save(circuit)?;
    editor.open(circuit)?;
    editor.edit(Edit::Select {
        id: Some(id.number()),
    })?;
    let pending = editor.component_properties(id.number())?;
    assert_eq!(pending.generator_signal, Some(linked.clone()));
    linked.values[5] = "1".into();
    editor.apply_component_properties_with_signal(
        &pending.session,
        "Vin".into(),
        "0.5".into(),
        Some(&linked),
    )?;
    editor.save(circuit)?;
    fs::remove_file(source).map_err(|why| why.to_string())?;
    editor.open(circuit)?;
    editor.edit(Edit::Select {
        id: Some(id.number()),
    })?;
    let pending = editor.component_properties(id.number())?;
    linked.values[0] = "<embedded>".into();
    assert_eq!(pending.generator_signal, Some(linked.clone()));
    assert_eq!(
        editor.read_wav_audio(&pending.session, "<embedded>", true)?,
        super::wav_tests::owned_wave(),
    );
    let preview = editor.preview_component_signal(&pending.session, "0.5", &linked)?;
    assert_eq!(
        preview.points[0].map(f64::to_bits),
        [0.0, 1.5].map(f64::to_bits)
    );
    linked.values[1] = "1".into();
    let updated = editor.preview_component_signal(&pending.session, "0.5", &linked)?;
    assert_eq!(
        updated.points[0].map(f64::to_bits),
        [0.0, 1.0].map(f64::to_bits)
    );
    assert_eq!(
        generator_transient(&mut editor, "6m")?.table.rows,
        expected.table.rows
    );
    Ok(())
}
