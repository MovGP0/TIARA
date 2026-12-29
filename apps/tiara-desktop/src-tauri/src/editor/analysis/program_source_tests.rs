use crate::Edit;
use tiara_circuit::global_parameters::{GlobalParameterRow, GlobalParameters};
use tiara_circuit::schematic_file::{GeneratorSignal, GeneratorSignalKind};

use super::{Editor, generator_excitation_column, generator_transient, native_example};

fn program(source: &str) -> GeneratorSignal {
    GeneratorSignal {
        kind: GeneratorSignalKind::Program,
        values: [source, "0.001", "2"].map(str::to_owned).into(),
    }
}

fn set_scale(editor: &mut Editor, value: &str) {
    editor.sheet.set_global_parameters(GlobalParameters {
        rows: vec![GlobalParameterRow::new("Scale", value, true)],
        objects: Vec::new(),
    });
}

#[test]
fn signal_program_failure_beyond_preview_keeps_the_solver_diagnostic() -> Result<(), String> {
    let mut editor = Editor::default();
    let snapshot = editor.open(&native_example("analog/filter.tsc"))?;
    let id = snapshot
        .parts
        .iter()
        .find(|p| p.label == "Vin")
        .ok_or("Missing Vin")?
        .id
        .number();
    editor.edit(Edit::Select { id: Some(id) })?;
    let pending = editor.component_properties(id)?;
    let signal =
        program("Function Signal(t); Begin\n If t>0.001 Then Signal:=1/0 Else Signal:=t;\nEnd;");
    editor.apply_component_properties_with_signal(
        &pending.session,
        "Vin".into(),
        "0".into(),
        Some(&signal),
    )?;
    let Err(error) = generator_transient(&mut editor, "2m") else {
        return Err("Singular waveform accepted".into());
    };
    for expected in ["Vin", "Signal(t)", "evaluation at t=", "line 2"] {
        assert!(error.contains(expected), "{error}");
    }
    Ok(())
}

#[test]
fn signal_program_survives_properties_undo_save_and_rebind() -> Result<(), String> {
    let circuit = super::super::super::editor_tests::test_file("program-generator.tsc")
        .map_err(|why| why.to_string())?;
    let exercise = || {
        let mut editor = Editor::default();
        let snapshot = editor.open(&native_example("analog/filter.tsc"))?;
        let id = snapshot
            .parts
            .iter()
            .find(|part| part.label == "Vin")
            .ok_or("Missing Vin")?
            .id
            .number();
        set_scale(&mut editor, "2");
        let before = editor.edit(Edit::Select { id: Some(id) })?;
        let pending = editor.component_properties(id)?;
        let invalid = program("Function Signal(t); Begin Signal:=; End;");
        let Err(error) = editor.apply_component_properties_with_signal(
            &pending.session,
            "Vin".into(),
            "0.5".into(),
            Some(&invalid),
        ) else {
            return Err("Invalid program accepted".into());
        };
        assert!(error.contains("Vin") && error.contains("line 1"), "{error}");
        assert_eq!(editor.snapshot().parts, before.parts);
        let signal = program("Function Signal(t);\nBegin\n  Signal:=Scale*(1000*t)^2;\nEnd;");
        let preview = editor.preview_component_signal(&pending.session, "0.5", &signal)?;
        assert_eq!(preview.points, [[0., 0.5], [0.0005, 1.], [0.001, 2.5]]);
        let applied = editor.apply_component_properties_with_signal(
            &pending.session,
            "Vin".into(),
            "0.5".into(),
            Some(&signal),
        )?;
        assert_eq!(editor.edit(Edit::Undo {})?.parts, before.parts);
        assert_eq!(editor.edit(Edit::Redo {})?.parts, applied.parts);
        editor.save(&circuit)?;
        editor.open(&circuit)?;
        editor.edit(Edit::Select { id: Some(id) })?;
        let reopened = editor.component_properties(id)?;
        assert_eq!(reopened.generator_signal, Some(signal));
        editor.cancel_component_properties(&reopened.session);
        for scale in [2., 3.] {
            if scale > 2. {
                set_scale(&mut editor, "3");
            }
            let result = generator_transient(&mut editor, "2m")?;
            let column = generator_excitation_column(&result)?;
            assert!(result.table.rows.len() > 5);
            for row in &result.table.rows {
                let expected = (1000. * row[0]).powi(2).mul_add(scale, 0.5);
                assert!(
                    (row[column] - expected).abs() < 1e-10,
                    "{row:?} vs {expected}"
                );
            }
        }
        Ok(())
    };
    let result = exercise();
    let _ = std::fs::remove_file(circuit);
    result
}
