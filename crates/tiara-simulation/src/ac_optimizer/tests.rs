#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;

fn circuit(lines: &[&str]) -> Netlist {
    Netlist {
        title: "AC test".into(),
        lines: lines.iter().map(|line| (*line).into()).collect(),
        asking: None,
        ..Netlist::default()
    }
}

fn low_pass() -> Netlist {
    circuit(&["V1 1 0 AC 2", "R1 1 2 1k", "C1 2 0 1u"])
}

fn goal() -> Goal {
    Goal {
        node: "2".into(),
        frequency: 1000.0,
        magnitude: 1.0,
    }
}

#[test]
fn rc_search_uses_the_ac_response_and_preserves_the_input() {
    let netlist = low_pass();
    let before = netlist.clone();
    let goal = goal();
    let found = optimise(&netlist, "R1", &goal, 1.0, 10_000.0).unwrap();
    // |Vout| = Vin/sqrt(1 + (2*pi*f*R*C)^2).
    let ratio = 2.0_f64 / goal.magnitude;
    let expected =
        ratio.mul_add(ratio, -1.0).sqrt() / (std::f64::consts::TAU * goal.frequency * 1e-6);
    assert!((found.value - expected).abs() < 1e-7);
    assert!((found.reached - goal.magnitude).abs() < 1e-9);
    assert_eq!(netlist, before);
    // With the same 2 V source used for DC, the RC output is always 2 V.
    // A DC search cannot produce the 1 V AC target by changing R1.
    let dc_netlist = circuit(&["V1 1 0 2", "R1 1 2 1k", "C1 2 0 1u"]);
    let dc = crate::dc_solver::operating_point(&dc_netlist).unwrap();
    assert!((dc.column("V(2)").unwrap()[0] - 2.0).abs() < 1e-12);
}

#[test]
fn capacitor_and_inductor_controls_use_their_complex_admittances() {
    let goal = goal();
    let capacitance = optimise(&low_pass(), "C1", &goal, 1e-9, 1e-3).unwrap();
    let expected_c = 3.0_f64.sqrt() / (std::f64::consts::TAU * goal.frequency * 1000.0);
    assert!((capacitance.value / expected_c - 1.0).abs() < 1e-8);
    let rl = circuit(&["V1 1 0 2", "L1 1 2 1", "R1 2 0 1k"]);
    let inductance = optimise(&rl, "L1", &goal, 1e-3, 100.0).unwrap();
    let expected_l = 1000.0 * 3.0_f64.sqrt() / (std::f64::consts::TAU * goal.frequency);
    assert!((inductance.value / expected_l - 1.0).abs() < 1e-8);
}

#[test]
fn frequency_changes_the_required_component_value() {
    let first = optimise(&low_pass(), "R1", &goal(), 1.0, 10_000.0).unwrap();
    let mut higher = goal();
    higher.frequency *= 2.0;
    let second = optimise(&low_pass(), "R1", &higher, 1.0, 10_000.0).unwrap();
    assert!((first.value / second.value - 2.0).abs() < 1e-8);
}

#[test]
fn output_selection_uses_actual_non_ground_node_names() {
    assert_eq!(output_nodes(&low_pass()).unwrap(), ["1", "2"]);
    for node in ["0", "missing"] {
        let mut goal = goal();
        goal.node = node.into();
        assert!(
            matches!(optimise(&low_pass(), "R1", &goal, 1.0, 1e4), Err(Error::Beyond(name)) if name.contains(node))
        );
    }
}

#[test]
fn exact_endpoint_goals_are_returned_without_false_bracket_failure() {
    let divider = circuit(&["V1 1 0 10", "R1 1 2 1k", "R2 2 0 1k"]);
    for (magnitude, expected) in [(5.0, 1000.0), (2.5, 3000.0)] {
        let goal = Goal {
            magnitude,
            ..goal()
        };
        let found = optimise(&divider, "R1", &goal, 1000.0, 3000.0).unwrap();
        assert_eq!(found.value, expected);
        assert!((found.reached - magnitude).abs() < 1e-12);
    }
}

#[test]
fn invalid_and_unbracketed_requests_are_refused() {
    for (from, to) in [
        (0.0, 1.0),
        (-1.0, 1.0),
        (2.0, 1.0),
        (1.0, 1.0),
        (f64::NAN, 10.0),
        (1.0, f64::INFINITY),
    ] {
        assert!(optimise(&low_pass(), "R1", &goal(), from, to).is_err());
    }
    for frequency in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let goal = Goal {
            frequency,
            ..goal()
        };
        assert!(optimise(&low_pass(), "R1", &goal, 1.0, 1e4).is_err());
    }
    for magnitude in [-1.0, 3.0, f64::NAN, f64::INFINITY] {
        let goal = Goal {
            magnitude,
            ..goal()
        };
        assert!(optimise(&low_pass(), "R1", &goal, 1.0, 1e4).is_err());
    }
}

#[test]
fn a_wide_bracket_cannot_publish_a_suggestion_that_does_not_reach_the_goal() {
    // The target is bracketed, but forty halvings of this range still leave
    // about one ohm unresolved, much larger than the required RC accuracy.
    if let Ok(found) = optimise(&low_pass(), "R1", &goal(), 1e-3, 1e12) {
        let angular_rc = std::f64::consts::TAU * 1000.0 * found.value * 1e-6;
        let actual = 2.0 / angular_rc.mul_add(angular_rc, 1.0).sqrt();
        assert!((actual - 1.0).abs() < 1e-8);
        assert!((found.reached - actual).abs() < 1e-12);
    }
}

#[test]
fn diagnostics_and_unsupported_sources_or_controls_are_not_ignored() {
    let mut missing = low_pass();
    missing.wanting.push("Unsupported command data".into());
    assert_eq!(
        optimise(&missing, "R1", &goal(), 1.0, 1e4),
        Err(Error::Beyond("Unsupported command data".into()))
    );
    for line in ["D1 2 0 diode", "R2 2 0 1k ignored"] {
        let mut unsupported = low_pass();
        unsupported.lines.push(line.into());
        assert!(matches!(
            optimise(&unsupported, "R1", &goal(), 1.0, 1e4),
            Err(Error::Beyond(name)) if name.contains(line.split_whitespace().next().unwrap())
        ));
    }
    let mut malformed = low_pass();
    malformed.lines.push("I1 0 2 AC 1 bad-phase".into());
    assert!(matches!(
        optimise(&malformed, "R1", &goal(), 1.0, 1e4),
        Err(Error::Unreadable(line)) if line.contains("I1")
    ));
    for control in ["V1", "missing"] {
        assert!(
            matches!(optimise(&low_pass(), control, &goal(), 1.0, 1e4), Err(Error::Beyond(name)) if name.contains(control))
        );
    }
    let mut duplicate = low_pass();
    duplicate.lines.push("r1 2 0 1k".into());
    assert!(
        matches!(optimise(&duplicate, "R1", &goal(), 1.0, 1e4), Err(Error::Beyond(name)) if name.contains("duplicate"))
    );
}

#[test]
fn current_excited_search_reaches_the_derived_resistor_value() {
    let netlist = circuit(&["I1 0 out AC 1m 90", "R1 out 0 1k"]);
    let goal = Goal {
        node: "out".into(),
        frequency: 100.0,
        magnitude: 2.0,
    };
    let found = optimise(&netlist, "R1", &goal, 1.0, 10_000.0).unwrap();
    let expected = goal.magnitude / 1e-3;
    assert!((found.value - expected).abs() < 1e-6);
    assert!((found.reached - goal.magnitude).abs() < 1e-8);
}
