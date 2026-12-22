use crate::Edit;
use tiara_circuit::schematic_file::{GeneratorSignal, GeneratorSignalKind};

use super::{Editor, generator_excitation_column, generator_transient, native_example, run};

#[test]
fn native_white_noise_preserves_the_unfiltered_signal_through_edit_preview_and_reopen()
-> Result<(), String> {
    if std::env::var_os("TIARA_TINA_HOME").is_none() {
        return Ok(());
    }
    let circuit = super::super::super::editor_tests::test_file("noise-generator.tsc")
        .map_err(|why| why.to_string())?;
    let exercise = || {
        let mut editor = Editor::default();
        let snapshot = editor.open(&native_example("Python/RC filter p.TSC"))?;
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
        let signal = GeneratorSignal {
            kind: GeneratorSignalKind::Noise,
            values: ["0", "0", "2", "1000"].map(str::to_owned).into(),
        };
        let preview = editor.preview_component_signal(&pending.session, "0.5", &signal)?;
        assert_eq!(preview.unit, "V");
        let interval = 3.2 / (1000.0 * 2.0 * std::f64::consts::PI);
        let expected_end = 128.0 * interval;
        assert!(
            (preview.points.last().ok_or("Missing noise preview")?[0] - expected_end).abs() < 1e-14
        );
        editor.cancel_component_properties(&pending.session);
        assert_eq!(editor.snapshot().parts, before.parts);
        let pending = editor.component_properties(id.number())?;
        let accepted = editor.apply_component_properties_with_signal(
            &pending.session,
            "Vin".into(),
            "0.5".into(),
            Some(&signal),
        )?;
        assert_eq!(editor.edit(Edit::Undo {})?.parts, before.parts);
        assert_eq!(editor.edit(Edit::Redo {})?.parts, accepted.parts);

        let result = generator_transient(&mut editor, "6.25m")?;
        let column = generator_excitation_column(&result)?;
        let levels = expected_levels(id.number());
        for row in &result.table.rows {
            let mut phase = row[0] / interval;
            if phase > 12.0 {
                phase -= 12.0;
            }
            let index = (0..12_u32)
                .take_while(|&index| f64::from(index + 1) <= phase)
                .count()
                .min(11);
            let time = f64::from(u32::try_from(index).map_err(|why| why.to_string())?);
            let excursion =
                (phase - time).mul_add(levels[index + 1] - levels[index], levels[index]);
            assert!((row[column] - (excursion + 0.5)).abs() < 1e-10, "{row:?}");
        }
        assert_eq!(
            run(&mut editor, crate::AnalysisRequest::Repeat)?.table.rows,
            result.table.rows
        );
        editor.save(&circuit)?;
        editor.open(&circuit)?;
        editor.edit(Edit::Select {
            id: Some(id.number()),
        })?;
        assert_eq!(
            editor.component_properties(id.number())?.generator_signal,
            Some(signal)
        );
        assert_eq!(
            generator_transient(&mut editor, "6.25m")?.table.rows,
            result.table.rows
        );
        Ok(())
    };
    let result = exercise();
    let _ = std::fs::remove_file(circuit);
    result
}

fn expected_levels(seed: u32) -> [f64; 13] {
    let mut samples = [0.0; 13];
    let mut state = u64::from(seed);
    for level in &mut samples[1..] {
        state = (state * 134_775_813 + 1) % (1_u64 << 32);
        *level = f64::from(u32::try_from(state).unwrap());
    }
    let mean = samples.iter().sum::<f64>() / 13.0;
    let second_moment = samples.iter().map(|value| value * value).sum::<f64>() / 13.0;
    let deviation = f64::mul_add(mean, -mean, second_moment).sqrt();
    for level in &mut samples[1..] {
        *level = (*level - mean) / deviation * 2.0;
    }
    samples
}
