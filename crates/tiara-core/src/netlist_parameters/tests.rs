use super::*;

// Offsets and branch order are read independently from FUN_01532880. The
// snapshot starts at native offset 200; each copied numeric slot is 8 bytes.
const BRANCHES: [(usize, ParameterDirective); 13] = [
    (0xc8, ParameterDirective::Tnom),
    (0xd0, ParameterDirective::Abstol),
    (0xe0, ParameterDirective::Vntol),
    (0xe8, ParameterDirective::Reltol),
    (0xf8, ParameterDirective::Pivrel),
    (0x100, ParameterDirective::Pivtol),
    (0x118, ParameterDirective::Itl1),
    (0x120, ParameterDirective::Itl2),
    (0x140, ParameterDirective::Itl4),
    (0x170, ParameterDirective::Chgtol),
    (0x178, ParameterDirective::Tran),
    (0xf0, ParameterDirective::Gmin),
    (0x160, ParameterDirective::Trtol),
];

fn baseline() -> SimulationParameterSnapshot {
    SimulationParameterSnapshot {
        values: Box::new(std::array::from_fn(|index| {
            100.0 + f64::from(u32::try_from(index).unwrap())
        })),
        text: "Original description Ω".into(),
    }
}
fn slot(offset: usize) -> usize {
    (offset - 200) / 8
}

#[test]
fn each_recovered_offset_selects_its_named_directive_and_accepted_value() {
    let previous = baseline();
    for (offset, directive) in BRANCHES {
        let mut accepted = previous.clone();
        accepted.values[slot(offset)] += 1.0;
        let expected = accepted.values[slot(offset)];
        let update = prepare_parameter_update(&previous, &previous, Some(accepted)).unwrap();
        let selected = update.first_changed.unwrap();
        assert_eq!(selected.directive, directive);
        assert_eq!(selected.value.to_bits(), expected.to_bits());
        assert_eq!(
            update.snapshot.values[slot(offset)].to_bits(),
            expected.to_bits()
        );
    }
}

#[test]
fn simultaneous_changes_choose_only_the_first_recovered_branch() {
    let previous = baseline();
    for first in 0..BRANCHES.len() {
        let mut accepted = previous.clone();
        for (offset, _) in &BRANCHES[first..] {
            accepted.values[slot(*offset)] += 1.0;
        }
        let update =
            prepare_parameter_update(&previous, &previous, Some(accepted.clone())).unwrap();
        assert_eq!(update.first_changed.unwrap().directive, BRANCHES[first].1);
        // The global acceptance keeps every value, including lower priorities.
        assert_eq!(update.snapshot, accepted);
    }
}

#[test]
fn nominal_temperature_compares_defaults_even_when_its_previous_value_did_not_change() {
    let previous = baseline();
    let mut defaults = previous.clone();
    defaults.values[0] = 27.0;
    let mut accepted = previous.clone();
    accepted.values[1] += 1.0;
    let update = prepare_parameter_update(&previous, &defaults, Some(accepted)).unwrap();
    let selected = update.first_changed.unwrap();
    assert_eq!(selected.directive, ParameterDirective::Tnom);
    assert_eq!(selected.value.to_bits(), previous.values[0].to_bits());
}

#[test]
fn restoring_nominal_default_does_not_write_tnom_and_allows_the_next_changed_branch() {
    let previous = baseline();
    let mut defaults = previous.clone();
    defaults.values[0] = 27.0;
    let mut accepted = previous.clone();
    accepted.values[0] = defaults.values[0];
    let update = prepare_parameter_update(&previous, &defaults, Some(accepted.clone())).unwrap();
    assert!(update.first_changed.is_none());
    accepted.values[1] += 1.0;
    let update = prepare_parameter_update(&previous, &defaults, Some(accepted)).unwrap();
    assert_eq!(
        update.first_changed.unwrap().directive,
        ParameterDirective::Abstol
    );
}

#[test]
fn other_fields_compare_the_previous_snapshot_instead_of_the_default_block() {
    let previous = baseline();
    let mut defaults = previous.clone();
    defaults.values[1] += 10.0;
    let unchanged = prepare_parameter_update(&previous, &defaults, Some(previous.clone())).unwrap();
    assert!(unchanged.first_changed.is_none());
    let mut accepted = previous.clone();
    accepted.values[1] = defaults.values[1];
    let update = prepare_parameter_update(&previous, &defaults, Some(accepted)).unwrap();
    assert_eq!(
        update.first_changed.unwrap().directive,
        ParameterDirective::Abstol
    );
}

#[test]
fn cancellation_commits_no_block_and_does_not_change_either_baseline() {
    let previous = baseline();
    let defaults = previous.clone();
    assert!(prepare_parameter_update(&previous, &defaults, None).is_none());
    assert_eq!(previous, baseline());
    assert_eq!(defaults, baseline());
}

#[test]
fn unmapped_slots_and_description_are_retained_without_a_guessed_directive() {
    let previous = baseline();
    let mut accepted = previous.clone();
    for index in 0..accepted.values.len() {
        if !BRANCHES.iter().any(|(offset, _)| slot(*offset) == index) {
            accepted.values[index] += 1.0;
        }
    }
    accepted.text = "Accepted description 😀".into();
    // Unmapped data is copied intact, including opaque NaN payload bits.
    accepted.values[49] = f64::from_bits(0x7ff8_0000_0000_0042);
    let expected = accepted.values.map(f64::to_bits);
    let update = prepare_parameter_update(&previous, &previous, Some(accepted)).unwrap();
    assert!(update.first_changed.is_none());
    assert_eq!(update.snapshot.values.map(f64::to_bits), expected);
    assert_eq!(update.snapshot.text, "Accepted description 😀");
    assert_eq!(previous, baseline());
}

#[test]
fn equality_matches_ieee_comparison_without_an_epsilon_or_bitwise_zero_test() {
    let mut previous = baseline();
    previous.values[1] = 1.0;
    let mut accepted = previous.clone();
    accepted.values[1] = f64::from_bits(1.0_f64.to_bits() + 1);
    let update = prepare_parameter_update(&previous, &previous, Some(accepted)).unwrap();
    assert_eq!(
        update.first_changed.unwrap().directive,
        ParameterDirective::Abstol
    );
    previous.values[1] = 0.0;
    let mut accepted = previous.clone();
    accepted.values[1] = -0.0;
    let update = prepare_parameter_update(&previous, &previous, Some(accepted)).unwrap();
    assert!(update.first_changed.is_none());
    assert_eq!(update.snapshot.values[1].to_bits(), (-0.0_f64).to_bits());
}
