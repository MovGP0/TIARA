use std::fs;
use std::path::Path;

use super::{Editor, generator_excitation_column, generator_transient, native_example};
use crate::Edit;
use tiara_circuit::schematic_document::Id;
use tiara_circuit::schematic_file::{GeneratorSignal, GeneratorSignalKind, Pwl};

fn draft(text: impl Into<String>, repeat: bool) -> GeneratorSignal {
    GeneratorSignal {
        kind: GeneratorSignalKind::PiecewiseLinear,
        values: vec![text.into(), u8::from(repeat).to_string()],
    }
}

#[test]
fn native_pwl_editor_previews_exact_knots_and_cancel_does_not_apply() -> Result<(), String> {
    let mut editor = Editor::default();
    let opened = editor.open(&native_example("analog/filter.tsc"))?;
    let id = opened
        .parts
        .iter()
        .find(|part| part.label == "Vin")
        .ok_or("Missing Vin")?
        .id;
    let before = editor.edit(Edit::Select {
        id: Some(id.number()),
    })?;
    let pending = editor.component_properties(id.number())?;
    let pwl = draft("0 0\n1m 1\n1m -2\n2m 0\n", false);
    let preview = editor.preview_component_signal(&pending.session, "0.5", &pwl)?;
    let limits: Vec<_> = preview
        .points
        .iter()
        .filter(|point| (point[0] - 0.001).abs() < 1e-14)
        .map(|point| point[1])
        .collect();
    assert_eq!(limits, [1.5, -1.5]);
    editor.cancel_component_properties(&pending.session);
    assert_eq!(editor.snapshot().parts, before.parts);
    assert_eq!(editor.snapshot().can_undo, before.can_undo);
    Ok(())
}

#[test]
fn native_pwl_editor_previews_files_applies_atomically_and_round_trips() -> Result<(), String> {
    let directory = super::super::super::editor_tests::test_file("pwl-editor")
        .map_err(|why| why.to_string())?;
    let original = directory.join("editable.tsc");
    let cells = directory.join("drive.pwl");
    let source_file = directory.join("imported.pwl");
    let export = directory.join("standalone.pwl");
    let circuit = directory.join("reopened.tsc");
    let exercise = || {
        fs::create_dir_all(&directory).map_err(|why| why.to_string())?;
        fs::copy(native_example("analog/filter.tsc"), &original).map_err(|why| why.to_string())?;
        fs::write(&cells, "0 0\n2m 1\n4m 0\n").map_err(|why| why.to_string())?;
        fs::write(
            &source_file,
            b"TIME_SCALE_FACTOR=1\r\nVALUE_SCALE_FACTOR=1\r\nFILE drive.pwl\r\n",
        )
        .map_err(|why| why.to_string())?;
        let mut editor = Editor::default();
        let opened = editor.open(&original)?;
        let id = opened
            .parts
            .iter()
            .find(|part| part.label == "Vin")
            .ok_or("Missing Vin")?
            .id;
        let before = editor.edit(Edit::Select {
            id: Some(id.number()),
        })?;
        let pending = editor.component_properties(id.number())?;
        assert_eq!(
            pending.generator_signal.map(|signal| signal.kind),
            Some(GeneratorSignalKind::Sine)
        );
        let (file, initial_directory) = editor.pwl_file_paths(&pending.session)?;
        assert_eq!(file, None);
        assert_eq!(initial_directory.as_deref(), Some(directory.as_path()));

        let pwl = check_standalone_pwl(&mut editor, &pending.session, &source_file, &export)?;

        let malformed = draft("0 0\n0.002\n", false);
        let error = editor
            .preview_component_signal(&pending.session, "0.5", &malformed)
            .unwrap_err();
        assert!(error.contains("missing level"), "{error}");
        let missing = draft("FILE missing-editor-input.pwl\n", false);
        let error = editor
            .apply_component_properties_with_signal(
                &pending.session,
                "Do not change".into(),
                "0.5".into(),
                Some(&missing),
            )
            .unwrap_err();
        assert!(
            error.contains("Vin") && error.contains("missing-editor-input.pwl"),
            "{error}"
        );
        assert_eq!(editor.snapshot().parts, before.parts);

        let accepted = editor.apply_component_properties_with_signal(
            &pending.session,
            "Vin".into(),
            "0.5".into(),
            Some(&pwl),
        )?;
        assert!(
            editor
                .save_pwl_file(&pending.session, &export, "bad", false)
                .is_err()
        );
        assert_eq!(editor.edit(Edit::Undo {})?.parts, before.parts);
        assert_eq!(editor.edit(Edit::Redo {})?.parts, accepted.parts);
        editor.save(&circuit)?;
        check_reopened_waveform(&circuit, id, pwl)
    };
    let result = exercise();
    for path in [&circuit, &export, &source_file, &cells, &original] {
        let _ = fs::remove_file(path);
    }
    let _ = fs::remove_dir(&directory);
    result
}

fn check_standalone_pwl(
    editor: &mut Editor,
    session: &str,
    source: &Path,
    export: &Path,
) -> Result<GeneratorSignal, String> {
    let loaded = editor.load_pwl_file(session, source)?;
    assert_eq!(loaded.name, "imported.pwl");
    let original = Pwl::options(loaded.text, None)?;
    assert_eq!(original.scales, ["1", "1"]);
    assert!(!original.explicit_repeat);
    let before = editor.preview_component_signal(session, "0.5", &draft(&original.text, false))?;
    assert!(
        before
            .points
            .iter()
            .any(|point| (point[0] - 0.002).abs() < 1e-14 && (point[1] - 1.5).abs() < 1e-12)
    );
    let edited = Pwl::options(original.text, Some(["0.5".into(), "2".into()]))?;
    let pwl = draft(edited.text, true);
    let preview = editor.preview_component_signal(session, "0.5", &pwl)?;
    assert!(
        preview
            .points
            .iter()
            .any(|point| (point[0] - 0.001).abs() < 1e-14 && (point[1] - 2.5).abs() < 1e-12)
    );
    assert_eq!(editor.pwl_file_paths(session)?.0.as_deref(), Some(source));
    assert_eq!(
        editor.save_pwl_file(session, &export.with_extension(""), &pwl.values[0], true)?,
        "standalone.pwl"
    );
    let saved_text = editor.load_pwl_file(session, export)?.text;
    assert!(saved_text.contains("REPEAT FOREVER\nFILE drive.pwl\nENDREPEAT"));
    let exported = draft(saved_text, false);
    assert_eq!(
        editor
            .preview_component_signal(session, "0.5", &exported)?
            .points,
        preview.points
    );
    Ok(pwl)
}

fn check_reopened_waveform(path: &Path, id: Id, pwl: GeneratorSignal) -> Result<(), String> {
    let mut reopened = Editor::default();
    reopened.open(path)?;
    reopened.edit(Edit::Select {
        id: Some(id.number()),
    })?;
    let pending = reopened.component_properties(id.number())?;
    assert_eq!(pending.generator_signal, Some(pwl));
    let result = generator_transient(&mut reopened, "4m")?;
    let column = generator_excitation_column(&result)?;
    for row in &result.table.rows {
        let phase = (row[0] * 500.0).fract();
        let expected = 4.0_f64.mul_add(phase.min(1.0 - phase), 0.5);
        assert!(
            (row[column] - expected).abs() < 1e-12,
            "time {}, value {}",
            row[0],
            row[column]
        );
    }
    Ok(())
}
