use super::{Editor, native_example};
use crate::Edit;
use tiara_circuit::schematic_file::{GeneratorSignal, GeneratorSignalKind::*};

#[test]
fn signal_apply_replaces_every_waveform_and_retries_invalid_drafts() -> Result<(), String> {
    let path = super::super::super::editor_tests::test_file("signal-transitions.tsc")
        .map_err(|why| why.to_string())?;
    let audio = path.with_extension("wav");
    let audio = audio.to_str().ok_or("Missing WAV path")?;
    let cases: [(_, &[&str]); 11] = [
        (Pulse, &["2", "1m"]),
        (UnitStep, &["3", "2m"]),
        (
            Trapezoidal,
            &["2", "-2", "1m", "2m", "1m", "1m", "2m", "1m", "1m"],
        ),
        (
            Program,
            &[
                "Function Signal(t); Begin Signal:=1000*t; End;",
                "0.001",
                "4",
            ],
        ),
        (PiecewiseLinear, &["0 0\n1m 1\n2m 0\n", "1"]),
        (Wav, &[audio, "2", "2", "1", "1", "0"]),
        (Noise, &["0", "0", "2", "1000"]),
        (Square, &["3", "50", "0"]),
        (Triangle, &["2", "60"]),
        (Cosine, &["2", "500", "30"]),
        (Sine, &["2 * 3", "100", "45"]),
    ];
    let exercise = || {
        std::fs::write(audio, super::wav_tests::owned_wave()).map_err(|why| why.to_string())?;
        let mut editor = Editor::default();
        editor.open(&native_example("analog/filter.tsc"))?;
        for (kind, fields) in cases {
            let id = editor
                .snapshot()
                .parts
                .iter()
                .find(|p| p.label == "Vin")
                .ok_or("Missing Vin")?
                .id
                .number();
            let before = editor.edit(Edit::Select { id: Some(id) })?;
            let session = editor.component_properties(id)?.session;
            let draft = GeneratorSignal {
                kind,
                values: fields.iter().map(|field| (*field).to_owned()).collect(),
            };
            let mut invalid = draft.clone();
            invalid.values[0] = "invalid".into();
            assert!(
                editor
                    .apply_component_properties_with_signal(
                        &session,
                        "Uncommitted".into(),
                        "7".into(),
                        Some(&invalid)
                    )
                    .is_err(),
                "{kind:?} accepted invalid input"
            );
            assert_eq!(editor.snapshot().parts, before.parts);
            let preview = editor.preview_component_signal(&session, "0.5", &draft)?;
            assert!(!preview.points.is_empty(), "{kind:?}");
            let accepted = editor.apply_component_properties_with_signal(
                &session,
                "Vin".into(),
                "0.5".into(),
                Some(&draft),
            )?;
            assert_eq!(editor.edit(Edit::Undo {})?.parts, before.parts);
            assert_eq!(editor.edit(Edit::Redo {})?.parts, accepted.parts);
            editor.save(&path)?;
            editor = Editor::default();
            let reopened = editor.open(&path)?;
            let saved = reopened
                .parts
                .iter()
                .find(|p| p.label == "Vin")
                .ok_or("Missing saved Vin")?
                .id
                .number();
            editor.edit(Edit::Select { id: Some(saved) })?;
            let properties = editor.component_properties(saved)?;
            assert_eq!(
                properties.generator_signal.as_ref(),
                Some(&draft),
                "{kind:?}"
            );
            editor.cancel_component_properties(&properties.session);
        }
        Ok(())
    };
    let result = exercise();
    let _ = std::fs::remove_file(audio);
    let _ = std::fs::remove_file(path);
    result
}
