use std::fs;

use super::{AnalysisRun, Editor, generator_transient, native_example, native_pwl_with_rows};

fn excitation_column(result: &AnalysisRun) -> Result<usize, String> {
    result
        .table
        .columns
        .iter()
        .position(|name| name.starts_with("Excitation "))
        .ok_or_else(|| "Missing PWL excitation column".into())
}

#[test]
fn native_pwl_file_uses_the_circuit_directory_and_preserves_the_reference_on_save()
-> Result<(), String> {
    if std::env::var_os("TIARA_TINA_HOME").is_none() {
        return Ok(());
    }
    let project = super::super::super::editor_tests::test_file("pwl-file-relative")
        .map_err(|why| why.to_string())?;
    let folder = project.join("input samples");
    let waveform = folder.join("triangle; (relative),=.pwl");
    let original = project.join("circuit.tsc");
    let saved = project.join("reopened.tsc");
    let directive = r#"FILE "input samples\triangle; (relative),=.pwl""#;
    let exercise = || {
        fs::create_dir_all(&folder).map_err(|why| why.to_string())?;
        let example = native_example("User Excitations/TriangleRel.pwl");
        let data = fs::read(example).map_err(|why| why.to_string())?;
        let mut file = b"\xef\xbb\xbf* Shipped relative triangle values\r\n".to_vec();
        file.extend(data);
        fs::write(&waveform, file).map_err(|why| why.to_string())?;
        let rows = ["TIME_SCALE_FACTOR=0.5", "VALUE_SCALE_FACTOR=2", directive];
        fs::write(&original, native_pwl_with_rows(&rows)?).map_err(|why| why.to_string())?;

        let mut editor = Editor::default();
        let circuit = editor.open(&original)?;
        let source = circuit
            .parts
            .iter()
            .find(|part| part.label == "VG1")
            .ok_or("Missing PWL generator")?;
        editor.edit(crate::Edit::Value {
            id: source.id.number(),
            value: "0.3".into(),
        })?;
        let result = generator_transient(&mut editor, "2m")?;
        assert_eq!(result.engine, "Built-in solver");
        let column = excitation_column(&result)?;
        assert!(result.table.rows.iter().any(|row| row[0] > 0.0015));
        for row in &result.table.rows {
            let phase = (row[0] * 2000.0).fract();
            let distance = (phase - 0.25).abs();
            let normalized = if row[0] >= 0.0015 {
                0.0
            } else {
                distance.min(1.0 - distance).mul_add(-4.0, 1.0)
            };
            let expected = normalized.mul_add(0.002, 0.3);
            assert!(
                (row[column] - expected).abs() < 1e-12,
                "time {}, value {}",
                row[0],
                row[column]
            );
        }

        editor.save(&saved)?;
        let (_, payload) = super::native_test_payload(&saved)?;
        assert!(
            payload
                .windows(directive.len())
                .any(|window| window == directive.as_bytes())
        );
        let mut reopened = Editor::default();
        reopened.open(&saved)?;
        assert_eq!(
            result.table.rows,
            generator_transient(&mut reopened, "2m")?.table.rows
        );
        Ok(())
    };
    let result = exercise();
    for path in [&saved, &original, &waveform] {
        let _ = fs::remove_file(path);
    }
    let _ = fs::remove_dir(&folder);
    let _ = fs::remove_dir(&project);
    result
}

#[test]
fn native_pwl_absolute_file_inherits_repeat_and_reports_bad_rows_and_missing_files()
-> Result<(), String> {
    if std::env::var_os("TIARA_TINA_HOME").is_none() {
        return Ok(());
    }
    let circuit = super::super::super::editor_tests::test_file("pwl-file-repeat.tsc")
        .map_err(|why| why.to_string())?;
    let reference = circuit.with_extension("pwl");
    let exercise = || {
        fs::write(
            &reference,
            b"* Local waveform\r\n+ 1 4 ; relative time\r\n(3,6) 240\r\n",
        )
        .map_err(|why| why.to_string())?;
        let absolute = reference.canonicalize().map_err(|why| why.to_string())?;
        let directive = format!(
            r#"REPEAT FOR 2 (1,2) FILE "{}" (4,0) ENDREPEAT"#,
            absolute.display()
        );
        let rows = [
            "TIME_SCALE_FACTOR=0.0009765625",
            "VALUE_SCALE_FACTOR=0.5",
            "0 0",
            &directive,
            "12 8",
        ];
        fs::write(&circuit, native_pwl_with_rows(&rows)?).map_err(|why| why.to_string())?;
        let mut editor = Editor::default();
        editor.open(&circuit)?;
        let result = generator_transient(&mut editor, "12.6953125m")?;
        let column = excitation_column(&result)?;
        let reference_points: [(f64, f64); 10] = [
            (0., 0.),
            (1., 1.),
            (2., 2.),
            (4., 3.),
            (5., 0.),
            (6., 1.),
            (7., 2.),
            (9., 3.),
            (10., 0.),
            (12., 4.),
        ];
        assert!(result.table.rows.iter().any(|row| row[0] * 1024.0 > 12.0));
        for row in &result.table.rows {
            let time = row[0] * 1024.0;
            let expected = reference_points
                .windows(2)
                .find(|pair| time <= pair[1].0)
                .map_or(4.0, |pair| {
                    let fraction = (time - pair[0].0) / (pair[1].0 - pair[0].0);
                    (pair[1].1 - pair[0].1).mul_add(fraction, pair[0].1)
                });
            assert!(
                (row[column] - expected).abs() < 1e-12,
                "time {}, value {}",
                row[0],
                row[column]
            );
        }

        fs::write(&reference, b"* Local waveform\r\n+1 4\r\n3\r\n")
            .map_err(|why| why.to_string())?;
        let malformed = generator_transient(&mut editor, "2m")
            .err()
            .ok_or("A missing PWL level was accepted")?;
        assert!(
            malformed.contains("VG1")
                && malformed.contains("line 3")
                && malformed.contains("missing level"),
            "{malformed}"
        );
        fs::remove_file(&reference).map_err(|why| why.to_string())?;
        let missing = generator_transient(&mut editor, "2m")
            .err()
            .ok_or("The missing PWL file was accepted")?;
        assert!(
            missing.contains("VG1") && missing.contains("pwl-file-repeat.pwl"),
            "{missing}"
        );
        Ok(())
    };
    let result = exercise();
    let _ = fs::remove_file(reference);
    let _ = fs::remove_file(circuit);
    result
}
