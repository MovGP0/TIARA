use super::*;

#[test]
fn all_diagrams_use_voltage_units_and_continuous_phase_on_nonuniform_frequencies() {
    let seconds = 0.002;
    let frequencies = [10.0, 20.0, 80.0, 100.0];
    let table = Table {
        columns: vec!["frequency".into(), "V(out)".into(), "P(out)".into()],
        rows: frequencies
            .into_iter()
            .map(|frequency| {
                let phase: f64 = -360.0 * seconds * frequency;
                vec![frequency, 2.0, (phase + 180.0).rem_euclid(360.0) - 180.0]
            })
            .collect(),
    };
    let settings = AcTransferSettings {
        diagrams: vec![
            AcDiagram::Amplitude,
            AcDiagram::Phase,
            AcDiagram::Bode,
            AcDiagram::Nyquist,
            AcDiagram::GroupDelay,
        ],
        ..AcTransferSettings::default()
    };
    let diagrams = plots(&table, &settings).unwrap();
    assert_eq!(diagrams.len(), 5);
    for diagram in &diagrams {
        assert_eq!(diagram.curves.len(), 1);
        assert_eq!(diagram.curves[0].name, "V(out)");
        for (index, point) in diagram.curves[0].points.iter().enumerate() {
            let point = point.unwrap();
            let phase = -360.0 * seconds * frequencies[index];
            let expected = match diagram.title {
                "Amplitude" => 2.0,
                "Phase" => phase,
                "Bode amplitude" => 20.0 * 2.0_f64.log10(),
                "Group Delay" => seconds,
                "Nyquist" => 2.0 * phase.to_radians().sin(),
                _ => panic!("Unexpected diagram"),
            };
            assert!((point[1] - expected).abs() < 1e-10);
            if diagram.title == "Nyquist" {
                assert!(!diagram.logarithmic);
                let expected_real = 2.0 * phase.to_radians().cos();
                assert!((point[0] - expected_real).abs() < 1e-10);
            } else {
                assert!(diagram.logarithmic);
                assert!((point[0] - frequencies[index]).abs() < 1e-12);
            }
        }
    }
    assert_eq!(diagrams[2].y_label, "Amplitude [dBV]");
    assert_eq!(diagrams[4].y_label, "Group delay [s]");
}

#[test]
fn phase_wrap_zero_magnitude_and_isolated_delay_are_explicit_gaps() {
    let table = Table {
        columns: vec!["frequency".into(), "V(1)".into(), "P(1)".into()],
        rows: vec![
            vec![1.0, 1.0, -170.0],
            vec![2.0, 1.0, 170.0],
            vec![3.0, 0.0, 0.0],
            vec![4.0, 1.0, 170.0],
        ],
    };
    let settings = AcTransferSettings {
        diagrams: vec![AcDiagram::Bode, AcDiagram::GroupDelay],
        ..AcTransferSettings::default()
    };
    let diagrams = plots(&table, &settings).unwrap();
    assert!(diagrams[0].curves[0].points[2].is_none());
    let phase = &diagrams[1].curves[0].points;
    assert!((phase[1].unwrap()[1] - -190.0).abs() < 1e-12);
    assert!(phase[2].is_none());
    assert!((phase[3].unwrap()[1] - 170.0).abs() < 1e-12);
    let delay = &diagrams[2].curves[0].points;
    assert!((delay[0].unwrap()[1] - 20.0 / 360.0).abs() < 1e-12);
    assert!(delay[1..].iter().all(Option::is_none));
}

#[test]
fn unknown_external_phase_units_and_invalid_tables_are_refused() {
    for table in [
        Table::default(),
        Table {
            columns: vec!["frequency".into(), "V(1)".into()],
            rows: vec![vec![1.0, 1.0]],
        },
        Table {
            columns: vec!["frequency".into(), "V(1)".into(), "P(1)".into()],
            rows: vec![vec![0.0, 1.0, 0.0]],
        },
        Table {
            columns: vec!["frequency".into(), "V(1)".into(), "P(1)".into()],
            rows: vec![vec![1.0, -1.0, 0.0]],
        },
        Table {
            columns: vec!["frequency".into(), "V(1)".into(), "P(1)".into()],
            rows: vec![vec![1.0, 1.0, 0.0], vec![1.0, 1.0, 0.0]],
        },
    ] {
        assert!(plots(&table, &AcTransferSettings::default()).is_err());
    }
}

#[test]
fn delay_uses_nonuniform_quadratic_derivative_and_derived_size_is_bounded() {
    let mut table = Table {
        columns: vec!["frequency".into(), "V(1)".into(), "P(1)".into()],
        rows: [1.0_f64, 2.0, 4.0]
            .into_iter()
            .map(|at| vec![at, 1.0, -at * at])
            .collect(),
    };
    let settings = AcTransferSettings {
        diagrams: vec![AcDiagram::GroupDelay],
        ..AcTransferSettings::default()
    };
    let result = plots(&table, &settings).unwrap();
    assert!((result[0].curves[0].points[1].unwrap()[1] - 4.0 / 360.0).abs() < 1e-12);
    table
        .columns
        .extend(["V(2)".into(), "P(2)".into(), "V(3)".into(), "P(3)".into()]);
    table.rows = (1..=100_000)
        .map(|at| vec![f64::from(at), 1.0, 0.0, 1.0, 0.0, 1.0, 0.0])
        .collect();
    let settings = AcTransferSettings {
        diagrams: vec![
            AcDiagram::Amplitude,
            AcDiagram::Phase,
            AcDiagram::Bode,
            AcDiagram::Nyquist,
            AcDiagram::GroupDelay,
        ],
        ..AcTransferSettings::default()
    };
    assert!(
        plots(&table, &settings)
            .unwrap_err()
            .contains("1000000 curve points")
    );
}
