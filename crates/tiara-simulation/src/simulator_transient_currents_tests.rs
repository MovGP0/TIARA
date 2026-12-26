use crate::simulator::Simulator;
use crate::spice_netlist::{Analysis, Netlist, TransientInitialState};

fn deck(lines: &[&str]) -> Netlist {
    Netlist {
        title: "Capacitor constraints".into(),
        lines: lines.iter().map(|line| (*line).to_owned()).collect(),
        asking: Some(Analysis::TransientConfigured {
            step: "100u".into(),
            stop: "500u".into(),
            start: "0".into(),
            max_step: Some("1u".into()),
            initial_state: TransientInitialState::Saved,
            integration: None,
        }),
        ..Netlist::default()
    }
}

#[test]
fn redundant_capacitor_graph_splits_currents_and_refuses_contradictions() {
    use super::super::prepare;
    let circuit = deck(&[
        "R1 a 0 1k",
        "R2 b 0 1k",
        "C1 a 0 1u IC=1",
        "C2 b 0 1u IC=-1",
        "C3 a b 1u IC=2",
    ]);
    let (_, sample) = prepare(&circuit, TransientInitialState::Saved).unwrap();
    let initial = sample.unwrap();
    let mut fixed = super::BTreeMap::new();
    for (name, entry) in &initial.currents {
        let current = if name == "I(C1)" { -1e-3 } else { 1e-3 };
        fixed.insert(entry.column.clone(), current / entry.fraction);
    }
    initial
        .redundant
        .unwrap()
        .recover(&initial.currents, &mut fixed)
        .unwrap();
    for (key, units) in [("I(C1)", -1.0), ("I(C2)", 1.0), ("I(C3)", -2.0)] {
        assert!((fixed[key] - units / 3000.0).abs() < 1e-14);
    }

    for (lines, name) in [
        (
            vec!["C1 a 0 1u IC=1", "C2 b 0 1u IC=-1", "C3 a b 1u IC=3"],
            "C3",
        ),
        (vec!["V1 a 0 1", "C4 a 0 1u IC=2"], "C4"),
    ] {
        let error = prepare(&deck(&lines), TransientInitialState::Saved)
            .err()
            .unwrap()
            .to_string();
        assert!(
            error.contains(name) && error.contains("conflicts"),
            "{error}"
        );
    }
}

#[test]
fn installed_external_delta_and_voltage_clamp_preserve_currents() {
    let Some(simulator) = Simulator::found() else {
        return;
    };
    let circuit = deck(&[
        "R1 a 0 1k",
        "R2 b 0 1k",
        "C1 a 0 1u IC=1",
        "C2 b 0 1u IC=-1",
        "C3 a b 1u IC=2",
        ".TIARA_INITIAL IC1 a 0 1",
    ]);
    let table = simulator.run(&circuit).unwrap();
    // Antisymmetry doubles the bridge capacitance seen from either end.
    for (column, factor) in [
        ("V(A)", 1.0),
        ("V(B)", -1.0),
        ("I(C1)", -1.0 / 3000.0),
        ("I(C2)", 1.0 / 3000.0),
        ("I(C3)", -2.0 / 3000.0),
    ] {
        let values = table.column(column).unwrap();
        for (i, row) in table.rows.iter().enumerate() {
            let decay = (-row[0] / 0.003).exp();
            let tolerance = if i == 0 { 1e-9 } else { 0.002 };
            assert!(
                (values[i] / factor - decay).abs() < tolerance,
                "{column} {row:?}"
            );
        }
    }
    let clamped = deck(&["V1 a 0 1", "R1 a 0 1k", "C1 a 0 1u IC=1"]);
    let table = simulator.run(&clamped).unwrap();
    for (column, expected) in [("V(A)", 1.0), ("I(V1)", -1e-3), ("I(C1)", 0.0)] {
        for actual in table.column(column).unwrap() {
            assert!((actual - expected).abs() < 1e-9, "{column} {actual}");
        }
    }
}
