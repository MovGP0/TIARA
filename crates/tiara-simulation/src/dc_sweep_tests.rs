use super::*;
use crate::spice_netlist::Analysis;

fn circuit() -> Netlist {
    Netlist {
        lines: ["V1 a 0 0", "V2 b 0 0", "R1 a out 1k", "R2 b out 1k"]
            .map(str::to_owned)
            .to_vec(),
        ..Netlist::default()
    }
}

fn range(source: &str) -> DcSweepRange {
    DcSweepRange {
        source: source.to_owned(),
        from: "0".to_owned(),
        to: "2".to_owned(),
        step: "1".to_owned(),
    }
}

#[test]
fn explicit_dc_lists_validate_case_limits_and_do_not_return_partial_rows() {
    use tiara_circuit::spice_commands::dc::{Arguments, Sampling, Sweep, Target, parse};

    let oversized = Arguments {
        main: Sweep {
            target: Target::Named("V1".into()),
            sampling: Sampling::List(vec![0.0; usize::from(u16::MAX) + 1]),
        },
        nested: None,
    };
    assert!(
        CommandRequest::from_spice(oversized)
            .unwrap_err()
            .contains("65535")
    );
    let mut combined = parse("V1 0 999 1 V2 LIST 0").unwrap();
    combined.nested.as_mut().unwrap().sampling = Sampling::List(vec![0.0; 101]);
    assert!(
        CommandRequest::from_spice(combined)
            .unwrap_err()
            .contains("100000")
    );
    let request = CommandRequest::from_spice(parse("V1 LIST 0 2 3").unwrap()).unwrap();
    let mut calls = 0;
    let result = request.run(&circuit(), |_| {
        calls += 1;
        Ok(Table {
            columns: vec!["V1".into(), "V(out)".into()],
            rows: vec![vec![0.0, 2.0]],
        })
    });
    assert_eq!(calls, 2);
    let error = result.unwrap_err();
    assert!(error.contains("DC sample 2, V1=2"), "{error}");
}

#[test]
fn nested_temperature_applies_each_case_without_mutating_the_deck() {
    use tiara_circuit::spice_commands::dc::parse;

    let request = CommandRequest::from_spice(parse("V1 0 2 1 DEC TEMP 27 108 2").unwrap()).unwrap();
    assert!(request.sweeps_temperature());
    let mut netlist = circuit();
    netlist.lines.push(".OPTIONS TEMP=65".into());
    let before = netlist.clone();
    let mut settings = Vec::new();
    let error = request
        .run(&netlist, |case| {
            let (last, retained) = case.lines.split_last().unwrap();
            assert_eq!(retained, &before.lines);
            settings.push(last.clone());
            assert_eq!(case.asking.as_ref().unwrap().directive(), ".DC V1 0 2 1");
            if settings.len() == 1 {
                Ok(adapter_table())
            } else {
                Err("test solver refused the second case".into())
            }
        })
        .unwrap_err();
    assert_eq!(settings, [".OPTIONS TEMP=27", ".OPTIONS TEMP=108"]);
    assert_eq!(
        error,
        "Nested sweep TEMP=108: test solver refused the second case"
    );
    assert_eq!(netlist, before);
}

#[test]
fn command_lin_preserves_decimal_endpoints_without_rounding_up_partial_steps() {
    use tiara_circuit::spice_commands::dc::parse;
    let grid = |args: &str| CommandRequest::from_spice(parse(args).unwrap())?.into_source_grid();
    for (spec, first, last) in [
        (".8 .9 .1", 0.8, 0.9),
        (".9 .8 -.1", 0.9, 0.8),
        ("1n 1u 999n", 1e-9, 1e-6),
        ("1u 1n -999n", 1e-6, 1e-9),
        ("100.1 100.2 .1", 100.1, 100.2),
    ] {
        let result = grid(&format!("V1 {spec} V2 0 .3 .1")).unwrap();
        assert_eq!(result.main.values, [first, last]);
        let nested = result.nested.unwrap().values;
        assert_eq!(nested.len(), 4);
        assert_eq!(nested.last(), Some(&0.3));
    }
    assert_eq!(grid("V1 0 1 .4").unwrap().main.values, [0., 0.5, 1.]);
    assert_eq!(grid("V1 0 1p .1p").unwrap().main.values.len(), 11);
    for args in [
        "V1 0 1 1.0000001",
        "V1 0 1p 2p",
        "V1 1n 1u 999.01n",
        "V1 1e16 10000000000000002 3",
    ] {
        assert!(grid(args).is_err(), "{args}");
    }
}

#[test]
fn command_lin_counts_reject_empty_main_intervals_and_keep_single_nested_family() {
    use tiara_circuit::spice_commands::dc::parse;

    let main_too_short = parse("V1 0 2 3").unwrap();
    assert!(
        CommandRequest::from_spice(main_too_short)
            .unwrap_err()
            .contains("main LIN increment exceeds its range")
    );
    let nested_too_large = parse("V1 0 2 1 V2 0 32767 1").unwrap();
    assert!(
        CommandRequest::from_spice(nested_too_large)
            .unwrap_err()
            .contains("nested LIN must not exceed 32767 points")
    );
    let single = CommandRequest::from_spice(parse("V1 0 2 1 V2 3 4 3").unwrap()).unwrap();
    let result = single
        .run(&circuit(), |case| {
            assert_eq!(case.lines[1], "V2 b 0 3");
            Ok(adapter_table())
        })
        .unwrap();
    assert_eq!(result.columns, ["V1", "V(out) [V2=3]", "I(V1) [V2=3]"]);

    let capped = CommandRequest::from_spice(parse("V1 1000 1001 1u").unwrap()).unwrap();
    let result = capped
        .run(&circuit(), |case| {
            let Some(Analysis::DcSweep { from, to, step, .. }) = &case.asking else {
                panic!("a bulk linear request is required");
            };
            crate::dc_solver::dc_sweep(
                case,
                "V1",
                from.parse().unwrap(),
                to.parse().unwrap(),
                step.parse().unwrap(),
            )
            .map_err(|why| why.to_string())
        })
        .unwrap();
    assert_eq!(result.rows.len(), 32_768);
    assert_eq!(
        result.rows.last().unwrap()[0].to_bits(),
        1001.0_f64.to_bits()
    );
}

#[test]
fn spice_dc_dec_refuses_unrepresentable_grids_and_case_counts() {
    use tiara_circuit::spice_commands::dc::parse;

    for (command, diagnostic) in [
        ("DEC V1 1 100 32768", "main DEC must not exceed 32767"),
        (
            "V1 0 2 1 DEC V2 1 10000000000 4000",
            "nested DEC must not exceed 32767",
        ),
        (
            "DEC V1 1 2 999 DEC V2 1 10000 25",
            "combined sweep exceeds 100000",
        ),
        (
            "DEC V1 10000000000000000 10000000000000002 2",
            "cannot be represented distinctly",
        ),
    ] {
        let error = CommandRequest::from_spice(parse(command).unwrap()).unwrap_err();
        assert!(error.contains(diagnostic), "{command}: {error}");
    }
}

// DC-NESTED-RUN-001: the expected output follows Kirchhoff's current law.
#[test]
fn nested_families_equal_the_average_of_the_two_source_voltages() {
    let netlist = circuit();
    let before = netlist.clone();
    let mut received = Vec::new();
    let result = run_nested(&netlist, &range("V1"), &range("V2"), |request| {
        received.push(request.lines[1].clone());
        let Some(Analysis::DcSweep {
            source,
            from,
            to,
            step,
        }) = &request.asking
        else {
            panic!("ordinary DC request required")
        };
        crate::dc_solver::dc_sweep(
            request,
            source,
            from.parse().unwrap(),
            to.parse().unwrap(),
            step.parse().unwrap(),
        )
        .map_err(|why| why.to_string())
    })
    .unwrap();
    assert_eq!(received, ["V2 b 0 0", "V2 b 0 1", "V2 b 0 2"]);
    assert_eq!(netlist, before);
    assert_eq!(result.rows.len(), 3);
    for outer in 0..3 {
        let name = format!("V(out) [V2={outer}]");
        let column = result
            .columns
            .iter()
            .position(|column| *column == name)
            .unwrap();
        for row in &result.rows {
            let expected = row[0].midpoint(f64::from(outer));
            assert!((row[column] - expected).abs() < 1e-10);
        }
    }
    assert_eq!(
        Analysis::DcNested {
            main: range("V1"),
            nested: range("V2")
        }
        .directive(),
        ".DC V1 0 2 1 V2 0 2 1"
    );
}

fn adapter_table() -> Table {
    Table {
        columns: vec!["V1".to_owned(), "V(out)".to_owned(), "I(V1)".to_owned()],
        rows: vec![
            vec![0.0, 0.0, 0.0],
            vec![1.0, 0.5, -0.5e-3],
            vec![2.0, 1.0, -1e-3],
        ],
    }
}

#[test]
fn adapter_rejects_incomplete_nonfinite_or_misaligned_families() {
    for fault in 0..8 {
        let mut calls = 0;
        let result = run_nested(&circuit(), &range("V1"), &range("V2"), |_| {
            calls += 1;
            let mut table = adapter_table();
            if calls == 2 {
                match fault {
                    0 => {
                        table.rows.pop();
                    }
                    1 => table.rows[1][1] = f64::NAN,
                    2 => table.columns.swap(1, 2),
                    3 => table.rows[1][0] += 0.1,
                    4 => {
                        table.rows[1].pop();
                    }
                    5 => table.columns[0] = "unknown sweep".to_owned(),
                    6 => table.columns[2] = table.columns[1].clone(),
                    _ => return Err("adapter stopped".to_owned()),
                }
            }
            Ok(table)
        });
        assert!(result.is_err(), "fault {fault}");
        assert_eq!(calls, 2);
    }
}

#[test]
fn invalid_requests_are_refused_before_the_adapter_runs() {
    for fault in 0..7 {
        let mut netlist = circuit();
        let mut main = range("V1");
        let mut nested = range("V2");
        match fault {
            0 => nested.source = "v1".to_owned(),
            1 => nested.source = "V9".to_owned(),
            2 => main.step = "0".to_owned(),
            3 => main.to = "1/0".to_owned(),
            4 => {
                main.step = "1u".to_owned();
            }
            5 => netlist.lines.push("V2 b 0 0".to_owned()),
            _ => {
                main.step = "1m".to_owned();
                nested.step = "1m".to_owned();
            }
        }
        let mut calls = 0;
        assert!(
            run_nested(&netlist, &main, &nested, |_| {
                calls += 1;
                Ok(adapter_table())
            })
            .is_err()
        );
        assert_eq!(calls, 0);
    }
}

#[test]
fn engineering_ranges_and_case_insensitive_sources_are_supported() {
    let mut nested = range("v2");
    nested.to = "2m".to_owned();
    nested.step = "1m".to_owned();
    let table = run_nested(&circuit(), &range("V1"), &nested, |_| Ok(adapter_table())).unwrap();
    assert_eq!(table.columns[3], "V(out) [v2=0.001]");
    assert!((table.rows[2][0] - 2.0).abs() < 1e-12);
    let values = linear_values(0.0, 1.0, 0.3).unwrap();
    assert_eq!(values.len(), 5);
    assert!((values[4] - 1.0).abs() < 1e-12);
    assert!(linear_values(1e20, 1e20 + 1e6, 1.0).is_err());
}

// DC-DESCENDING-RUN-001: preserve calculation order, including the endpoint.
#[test]
fn descending_values_keep_negative_and_cross_zero_ranges_and_exact_endpoints() {
    for (from, to, step, expected) in [
        (2.0, 0.0, -1.0, vec![2.0, 1.0, 0.0]),
        (-1.0, -2.0, -0.5, vec![-1.0, -1.5, -2.0]),
        (1.0, -1.0, -0.75, vec![1.0, 0.25, -0.5, -1.0]),
        (1.0, 0.0, -0.3, vec![1.0, 0.7, 0.4, 0.1, 0.0]),
    ] {
        let values = linear_values(from, to, step).unwrap();
        assert_eq!(values.len(), expected.len());
        for (actual, expected) in values.iter().zip(expected) {
            assert!((actual - expected).abs() < 1e-12);
        }
        assert_eq!(values.last().unwrap().to_bits(), to.to_bits());
    }
}

#[test]
fn descending_ranges_refuse_invalid_steps_and_enforce_the_case_limit() {
    for (from, to, step) in [
        (2.0, 0.0, 1.0),
        (2.0, 0.0, 0.0),
        (0.0, 2.0, -1.0),
        (0.0, 0.0, -1.0),
        (f64::INFINITY, 0.0, -1.0),
        (2.0, f64::NAN, -1.0),
        (2.0, 0.0, f64::NEG_INFINITY),
        (1e20, 1e20 - 32768.0, -1.0),
        (100_001.0, 1.0, -1.0),
    ] {
        assert!(linear_values(from, to, step).is_err());
    }
    let values = linear_values(100_000.0, 1.0, -1.0).unwrap();
    assert_eq!(values.len(), MAX_CASES);
    assert!((values[MAX_CASES - 1] - 1.0).abs() < f64::EPSILON);
}

fn directed_range(source: &str, descending: bool) -> DcSweepRange {
    if descending {
        DcSweepRange {
            source: source.to_owned(),
            from: "2".to_owned(),
            to: "0".to_owned(),
            step: "-1".to_owned(),
        }
    } else {
        range(source)
    }
}

#[test]
fn nested_sweeps_keep_each_requested_direction_and_physical_output() {
    for main_descending in [false, true] {
        for nested_descending in [false, true] {
            let main = directed_range("V1", main_descending);
            let nested = directed_range("V2", nested_descending);
            let horizontal = if main_descending {
                [2.0, 1.0, 0.0]
            } else {
                [0.0, 1.0, 2.0]
            };
            let outer = if nested_descending {
                [2.0, 1.0, 0.0]
            } else {
                [0.0, 1.0, 2.0]
            };
            let mut received = Vec::new();
            let result = run_nested(&circuit(), &main, &nested, |request| {
                received.push(request.lines[1].clone());
                assert_eq!(request.asking, Some(main.analysis()));
                crate::dc_solver::dc_sweep(
                    request,
                    "V1",
                    main.from.parse().unwrap(),
                    main.to.parse().unwrap(),
                    main.step.parse().unwrap(),
                )
                .map_err(|why| why.to_string())
            })
            .unwrap();
            assert_eq!(received, outer.map(|value| format!("V2 b 0 {value}")));
            assert_eq!(result.column("V1").unwrap(), horizontal);
            let names = result
                .columns
                .iter()
                .filter(|name| name.starts_with("V(out)"))
                .cloned()
                .collect::<Vec<_>>();
            assert_eq!(names, outer.map(|value| format!("V(out) [V2={value}]")));
            for value in outer {
                let output = result.column(&format!("V(out) [V2={value}]")).unwrap();
                for (input, output) in horizontal.iter().zip(output) {
                    assert!((output - input.midpoint(value)).abs() < 1e-10);
                }
            }
        }
    }
}

#[test]
fn descending_adapter_families_reject_reordered_duplicate_and_misaligned_rows() {
    let main = directed_range("V1", true);
    for fault in 0..4 {
        let mut calls = 0;
        let result = run_nested(&circuit(), &main, &range("V2"), |_| {
            calls += 1;
            let mut table = adapter_table();
            table.rows.reverse();
            if calls == 2 {
                match fault {
                    0 => table.rows.reverse(),
                    1 => table.rows[1] = table.rows[0].clone(),
                    2 => table.rows[1][0] += 0.1,
                    _ => {
                        table.rows.pop();
                    }
                }
            }
            Ok(table)
        });
        assert!(result.is_err());
        assert_eq!(calls, 2);
    }
}

#[test]
fn ambiguous_exponents_and_scales_stop_before_dc_solver() -> Result<(), String> {
    use tiara_circuit::spice_commands::dc::parse;
    let mut calls = 0;
    let mut solve = |text: &str| {
        let request = CommandRequest::from_spice(parse(text)?)?;
        request.run(&circuit(), |case| {
            calls += 1;
            let Some(Analysis::DcSweep {
                source,
                from,
                to,
                step,
            }) = &case.asking
            else {
                return Err("Missing DC sample".into());
            };
            crate::dc_solver::dc_sweep(
                case,
                source,
                from.parse().unwrap(),
                to.parse().unwrap(),
                step.parse().unwrap(),
            )
            .map_err(|why| why.to_string())
        })
    };
    for bad in ["1e3k2", "1k2k", "1eV"] {
        assert!(solve(&format!("V1 LIST {bad}")).is_err(), "{bad}");
    }
    let table = solve("V1 LIST 1e3mV 1K2V")?;
    let out = table.column("V(out)").ok_or("missing output")?;
    // V2 is grounded and both arms are 1k.
    for (value, source) in out.iter().zip([1e3 * 1e-3, 12. * 1e3]) {
        assert!((value - source / 2.).abs() < 1e-10);
    }
    assert_eq!(out.len(), 2);
    assert_eq!(calls, 2);
    Ok(())
}
