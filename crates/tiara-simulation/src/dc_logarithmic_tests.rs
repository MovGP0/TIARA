use super::*;

fn main_range(descending: bool) -> DcSweepRange {
    DcSweepRange {
        source: "V1".to_owned(),
        from: if descending { "2" } else { "0" }.to_owned(),
        to: if descending { "0" } else { "2" }.to_owned(),
        step: if descending { "-1" } else { "1" }.to_owned(),
    }
}

fn logarithmic_range(source: &str) -> LogarithmicRange {
    LogarithmicRange {
        source: source.to_owned(),
        from: "1".to_owned(),
        to: "100".to_owned(),
        points: 3,
    }
}

fn request(descending: bool) -> Request {
    Request {
        main: main_range(descending),
        nested: Some(NestedSweep::Logarithmic(logarithmic_range("V2"))),
    }
}

fn circuit() -> Netlist {
    Netlist {
        lines: ["V1 a 0 0", "V2 b 0 0", "R1 a out 1k", "R2 b out 1k"]
            .map(str::to_owned)
            .to_vec(),
        ..Netlist::default()
    }
}

fn solve(netlist: &Netlist) -> Result<Table, String> {
    let Some(crate::spice_netlist::Analysis::DcSweep {
        source,
        from,
        to,
        step,
    }) = &netlist.asking
    else {
        panic!("an ordinary main DC request is required")
    };
    crate::dc_solver::dc_sweep(
        netlist,
        source,
        from.parse().unwrap(),
        to.parse().unwrap(),
        step.parse().unwrap(),
    )
    .map_err(|why| why.to_string())
}

// DC-NESTED-LOG-RUN-001: use independent decade powers and the circuit equation.
#[test]
fn logarithmic_nested_values_use_total_count_and_exact_endpoints() {
    for (from, to, points, expected) in [
        (1.0, 100.0, 3, vec![1.0, 10.0, 100.0]),
        (
            1e-3,
            1e3,
            7,
            vec![1e-3, 1e-2, 1e-1, 1.0, 10.0, 100.0, 1000.0],
        ),
        (2.0, 18.0, 3, vec![2.0, 6.0, 18.0]),
        (1e-300, 1e50, 3, vec![1e-300, 1e-125, 1e50]),
    ] {
        let values = logarithmic_values(from, to, points).unwrap();
        assert_eq!(values.len(), points);
        assert_eq!(values[0].to_bits(), from.to_bits());
        assert_eq!(values[points - 1].to_bits(), to.to_bits());
        for (actual, expected) in values.into_iter().zip(expected) {
            assert!((actual / expected - 1.0).abs() < 1e-12);
        }
    }
}

#[test]
fn logarithmic_nested_values_refuse_invalid_or_unrepresentable_samples() {
    for (from, to, points) in [
        (0.0, 10.0, 3),
        (-1.0, 10.0, 3),
        (1.0, 1.0, 3),
        (10.0, 1.0, 3),
        (1.0, 1e51, 3),
        (f64::NAN, 10.0, 3),
        (1.0, f64::INFINITY, 3),
        (1.0, 10.0, 0),
        (1.0, 10.0, 1),
        (1.0, 10.0, MAX_CASES + 1),
        (1.0, 1.0 + f64::EPSILON, 3),
    ] {
        assert!(logarithmic_values(from, to, points).is_err());
    }
    assert_eq!(
        logarithmic_values(1.0, 1e50, MAX_CASES).unwrap().len(),
        MAX_CASES
    );
}

#[test]
fn logarithmic_nested_requests_preserve_sources_main_direction_and_physical_families() {
    for descending in [false, true] {
        let request = request(descending);
        assert!(request.linear_analysis().is_none());
        let original = circuit();
        let before = original.clone();
        let mut received = Vec::new();
        let result = request
            .run(&original, |netlist| {
                assert_eq!(netlist.asking, Some(request.main.analysis()));
                received.push(netlist.lines[1].clone());
                assert_eq!(netlist.lines[0], original.lines[0]);
                solve(netlist)
            })
            .unwrap();
        assert_eq!(original, before);
        assert_eq!(received, ["V2 b 0 1", "V2 b 0 10", "V2 b 0 100"]);
        assert_eq!(
            result.column("V1").unwrap(),
            if descending {
                [2.0, 1.0, 0.0]
            } else {
                [0.0, 1.0, 2.0]
            }
        );
        for outer in [1.0, 10.0, 100.0] {
            let column = result
                .columns
                .iter()
                .position(|name| name == &format!("V(out) [V2={outer}]"))
                .unwrap();
            for row in &result.rows {
                assert!((row[column] - row[0].midpoint(outer)).abs() < 1e-10);
            }
        }
    }
}

#[test]
fn logarithmic_nested_current_sources_and_engineering_units_use_the_same_runner() {
    let netlist = Netlist {
        lines: ["V1 a 0 0", "I2 0 b 0", "R1 a 0 1k", "R2 b 0 1k"]
            .map(str::to_owned)
            .to_vec(),
        ..Netlist::default()
    };
    let range = LogarithmicRange {
        source: "i2".to_owned(),
        from: "1u".to_owned(),
        to: "100u".to_owned(),
        points: 3,
    };
    let request = Request {
        main: main_range(false),
        nested: Some(NestedSweep::Logarithmic(range)),
    };
    let result = request.run(&netlist, solve).unwrap();
    let columns = result
        .columns
        .iter()
        .enumerate()
        .filter(|(_, name)| name.starts_with("V(b) [i2="))
        .collect::<Vec<_>>();
    assert_eq!(columns.len(), 3);
    for ((column, name), current) in columns.into_iter().zip([1e-6, 1e-5, 1e-4]) {
        let label_value = name
            .strip_prefix("V(b) [i2=")
            .unwrap()
            .strip_suffix(']')
            .unwrap()
            .parse::<f64>()
            .unwrap();
        assert!((label_value / current - 1.0).abs() < 1e-12);
        for row in &result.rows {
            assert!(1000.0_f64.mul_add(-current, row[column]).abs() < 1e-12);
        }
    }
}

#[test]
fn logarithmic_nested_adapter_failure_or_malformed_family_is_never_published() {
    for fault in 0..9 {
        let mut calls = 0;
        let result = request(true).run(&circuit(), |netlist| {
            calls += 1;
            let mut table = solve(netlist)?;
            if calls == 2 {
                match fault {
                    0 => return Err("adapter stopped".to_owned()),
                    1 => {
                        table.rows.pop();
                    }
                    2 => table.rows.reverse(),
                    3 => table.rows[1][0] += 0.1,
                    4 => table.rows[1][1] = f64::NAN,
                    5 => {
                        table.rows[1].pop();
                    }
                    6 => table.columns.swap(1, 2),
                    7 => table.columns[0] = "unknown".to_owned(),
                    _ => table.columns[2] = table.columns[1].clone(),
                }
            }
            Ok(table)
        });
        assert!(result.is_err(), "fault {fault}");
        assert_eq!(calls, 2);
    }
}

#[test]
fn logarithmic_nested_external_tables_keep_source_identity_and_family_boundaries() {
    let request = request(true);
    let mut received = Vec::new();
    let result = request
        .run(&circuit(), |netlist| {
            assert_eq!(
                netlist.asking.as_ref().unwrap().directive(),
                ".DC V1 2 0 -1"
            );
            let source = netlist.lines[1].split_whitespace().collect::<Vec<_>>();
            assert_eq!(&source[..3], &["V2", "b", "0"]);
            let outer = source[3].parse::<f64>().unwrap();
            received.push(outer);
            Ok(Table {
                columns: vec!["V1".to_owned(), "V(out)".to_owned()],
                rows: [2.0_f64, 1.0, 0.0]
                    .into_iter()
                    .map(|input| vec![input, input.midpoint(outer)])
                    .collect(),
            })
        })
        .unwrap();
    assert_eq!(received, [1.0, 10.0, 100.0]);
    assert_eq!(
        result.columns,
        ["V1", "V(out) [V2=1]", "V(out) [V2=10]", "V(out) [V2=100]"]
    );
    // Each output is (input + nested) / 2, independently of the production solver.
    assert_eq!(
        result.rows,
        [
            vec![2.0, 1.5, 6.0, 51.0],
            vec![1.0, 1.0, 5.5, 50.5],
            vec![0.0, 0.5, 5.0, 50.0]
        ]
    );
}

#[test]
fn logarithmic_nested_bad_sources_or_case_products_are_refused_before_solving() {
    for fault in 0..5 {
        let mut request = request(false);
        let mut netlist = circuit();
        let Some(NestedSweep::Logarithmic(nested)) = request.nested.as_mut() else {
            unreachable!()
        };
        match fault {
            0 => nested.source = "v1".to_owned(),
            1 => nested.source = "V9".to_owned(),
            2 => netlist.lines.push("V2 b 0 0".to_owned()),
            3 => nested.points = MAX_CASES,
            _ => request.main.step = "0".to_owned(),
        }
        let mut calls = 0;
        assert!(
            request
                .run(&netlist, |netlist| {
                    calls += 1;
                    solve(netlist)
                })
                .is_err()
        );
        assert_eq!(calls, 0);
    }
}

#[test]
fn logarithmic_nested_table_size_is_bounded_before_a_second_family() {
    let request = Request {
        main: DcSweepRange {
            source: "V1".to_owned(),
            from: "0".to_owned(),
            to: "999".to_owned(),
            step: "1".to_owned(),
        },
        nested: Some(NestedSweep::Logarithmic(LogarithmicRange {
            points: 100,
            ..logarithmic_range("V2")
        })),
    };
    let mut calls = 0;
    let result = request.run(&circuit(), |_| {
        calls += 1;
        let mut columns = vec!["V1".to_owned()];
        columns.extend((0..50).map(|at| format!("V(n{at})")));
        let rows = (0..1000)
            .map(|at| {
                let mut row = vec![0.0; 51];
                row[0] = f64::from(at);
                row
            })
            .collect();
        Ok(Table { columns, rows })
    });
    assert!(result.unwrap_err().contains("table size"));
    assert_eq!(calls, 1);
}

#[test]
fn ordinary_dc_requests_keep_their_spice_directives() {
    let main = main_range(false);
    let mut request = Request { main, nested: None };
    assert_eq!(
        request.linear_analysis().unwrap().directive(),
        ".DC V1 0 2 1"
    );
    request.nested = Some(NestedSweep::Linear(DcSweepRange {
        source: "V2".to_owned(),
        ..main_range(true)
    }));
    assert_eq!(
        request.linear_analysis().unwrap().directive(),
        ".DC V1 0 2 1 V2 2 0 -1"
    );
    let mut received = Vec::new();
    let result = request
        .run(&circuit(), |netlist| {
            received.push(netlist.asking.clone());
            solve(netlist)
        })
        .unwrap();
    assert_eq!(received, vec![Some(request.main.analysis()); 3]);
    assert_eq!(result.rows.len(), 3);
}
