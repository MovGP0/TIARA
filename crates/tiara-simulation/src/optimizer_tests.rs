use super::{Goal, optimise};
use crate::dc_solver::Error;
use crate::spice_netlist::{Analysis, Netlist};

fn a_netlist(lines: &[&str]) -> Netlist {
    Netlist {
        title: "Test".to_owned(),
        lines: lines.iter().map(|it| (*it).to_owned()).collect(),
        wanting: Vec::new(),
        asking: Some(Analysis::OperatingPoint),
    }
}

fn a_divider() -> Netlist {
    a_netlist(&["V1 1 0 10", "R1 1 2 1k", "R2 2 0 1k"])
}

#[test]
fn it_finds_the_resistor_that_makes_the_divider_divide() {
    // 10 V across R1 and R2 puts V2 = 10 * R2 / (R1 + R2). For 2.5 V
    // with R1 at 1k, R2 must be 1000/3 - which is worked out here
    // rather than looked up, so the test says what it means.
    let found = optimise(
        &a_divider(),
        "R2",
        &Goal {
            node: "2".to_owned(),
            value: 2.5,
        },
        1.0,
        10e3,
    )
    .unwrap();

    let wanted = 1000.0 * 2.5 / (10.0 - 2.5);
    assert!(
        (found.value - wanted).abs() < 1e-6,
        "{} against {wanted}",
        found.value
    );
    assert!((found.reached - 2.5).abs() < 1e-9, "{}", found.reached);
}

#[test]
fn it_finds_the_other_resistor_just_as_well() {
    let found = optimise(
        &a_divider(),
        "R1",
        &Goal {
            node: "2".to_owned(),
            value: 7.5,
        },
        1.0,
        10e3,
    )
    .unwrap();

    // V2 = 10 * R2 / (R1 + R2), so R1 = R2 * (10 - V2) / V2.
    let wanted = 1000.0 * (10.0 - 7.5) / 7.5;
    assert!((found.value - wanted).abs() < 1e-6, "{}", found.value);
}

#[test]
fn a_goal_the_range_does_not_hold_is_refused_rather_than_searched_for() {
    // A divider cannot put more at the middle than the source has.
    let found = optimise(
        &a_divider(),
        "R2",
        &Goal {
            node: "2".to_owned(),
            value: 20.0,
        },
        1.0,
        10e3,
    );
    assert_eq!(found, Err(Error::DoesNotSettle));
}

#[test]
fn a_part_the_circuit_has_not_got_is_refused_by_name() {
    let found = optimise(
        &a_divider(),
        "R9",
        &Goal {
            node: "2".to_owned(),
            value: 5.0,
        },
        1.0,
        10e3,
    );
    assert_eq!(found, Err(Error::Beyond("R9".to_owned())));
}

#[test]
fn a_node_the_circuit_has_not_got_is_refused_by_name() {
    let found = optimise(
        &a_divider(),
        "R2",
        &Goal {
            node: "9".to_owned(),
            value: 5.0,
        },
        1.0,
        10e3,
    );
    assert_eq!(found, Err(Error::Beyond("9".to_owned())));
}

#[test]
fn a_range_that_makes_no_sense_is_refused() {
    let goal = Goal {
        node: "2".to_owned(),
        value: 5.0,
    };
    assert_eq!(
        optimise(&a_divider(), "R2", &goal, 10e3, 1.0),
        Err(Error::DoesNotSettle)
    );
    assert_eq!(
        optimise(&a_divider(), "R2", &goal, 1.0, 1.0),
        Err(Error::DoesNotSettle)
    );
}

#[test]
fn a_source_can_be_the_part_that_is_changed() {
    // Nothing says the control has to be a resistor: to put 2 V at the
    // middle of an even divider the source must be 4 V.
    let found = optimise(
        &a_divider(),
        "V1",
        &Goal {
            node: "2".to_owned(),
            value: 2.0,
        },
        0.0,
        100.0,
    )
    .unwrap();
    assert!((found.value - 4.0).abs() < 1e-6, "{}", found.value);
}

#[test]
fn it_works_on_a_circuit_that_bends_as_well() {
    // A diode and a resistor: what resistor puts 0.6 V across the
    // diode? Checked by putting the answer back into the circuit.
    let circuit = a_netlist(&["V1 1 0 5", "R1 1 2 1k", "D1 2 0 D"]);
    let found = optimise(
        &circuit,
        "R1",
        &Goal {
            node: "2".to_owned(),
            value: 0.6,
        },
        1.0,
        1e6,
    )
    .unwrap();

    assert!((found.reached - 0.6).abs() < 1e-6, "{}", found.reached);
    // And the resistor is carrying what the diode wants at 0.6 V.
    let through = (5.0 - 0.6) / found.value;
    let wanted = crate::dc_solver::diode::current(0.6);
    assert!(
        (through - wanted).abs() < wanted * 1e-3,
        "{through} against {wanted}"
    );
}
