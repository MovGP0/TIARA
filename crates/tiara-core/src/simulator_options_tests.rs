use super::*;

#[derive(Debug, Default)]
struct Simulator {
    wrong: Vec<&'static str>,
    looked_at: Vec<&'static str>,
    reported: Vec<String>,
}

impl OptionCheckHost for Simulator {
    fn check(&mut self, option: &SimulatorOption) -> Option<String> {
        self.looked_at.push(option.name);
        if self.wrong.contains(&option.name) {
            Some(format!("{} is wrong. ", option.key()))
        } else {
            None
        }
    }

    fn report(&mut self, message: &str) {
        self.reported.push(message.to_owned());
    }
}

#[test]
fn the_recovered_options_are_all_there_and_named_with_an_equals_sign() {
    assert_eq!(SIMULATOR_OPTIONS.len(), 43);
    for option in SIMULATOR_OPTIONS {
        assert!(option.name.ends_with('='), "{}", option.name);
        assert!(!option.key().ends_with('='), "{}", option.name);
    }
}

#[test]
fn three_options_carry_a_value_of_their_own() {
    let carried: Vec<(&str, f64)> = SIMULATOR_OPTIONS
        .iter()
        .filter_map(|option| option.default.map(|value| (option.key(), value)))
        .collect();

    assert_eq!(carried, [("ITL1", 150.0), ("ITL2", 20.0), ("ITL4", 10.0)]);
}

#[test]
fn one_number_is_given_to_two_options() {
    assert_eq!(colliding_indices(), [0x18]);
}

#[test]
fn the_later_of_the_two_cannot_be_reached_by_its_number() {
    let shared = colliding_indices()[0];
    let sharing: Vec<&str> = SIMULATOR_OPTIONS
        .iter()
        .filter(|option| option.index == shared)
        .map(SimulatorOption::key)
        .collect();

    assert_eq!(sharing, ["TRMinStep", "ZeroThres"]);
    assert_eq!(
        option_by_index(shared).map(SimulatorOption::key),
        Some("TRMinStep")
    );
}

#[test]
fn the_numbers_otherwise_run_from_one_without_a_gap() {
    let mut numbers: Vec<u8> = SIMULATOR_OPTIONS
        .iter()
        .map(|option| option.index)
        .collect();
    numbers.sort_unstable();
    numbers.dedup();

    assert_eq!(numbers[0], 1);
    for pair in numbers.windows(2) {
        assert_eq!(pair[1], pair[0] + 1);
    }
}

#[test]
fn a_number_nothing_uses_names_nothing() {
    assert!(option_by_index(0).is_none());
    assert!(option_by_index(0xFF).is_none());
}

#[test]
fn every_option_is_looked_at_even_once_one_is_wrong() {
    let mut simulator = Simulator {
        wrong: vec!["TNOM="],
        ..Simulator::default()
    };
    check_options(&mut simulator, false);

    assert_eq!(simulator.looked_at.len(), SIMULATOR_OPTIONS.len());
}

#[test]
fn one_report_names_everything_that_was_wrong() {
    let mut simulator = Simulator {
        wrong: vec!["TNOM=", "CMIN="],
        ..Simulator::default()
    };
    let gathered = check_options(&mut simulator, false).expect("two are wrong");

    assert!(gathered.contains("TNOM"));
    assert!(gathered.contains("CMIN"));
    assert_eq!(simulator.reported.len(), 1);
    assert!(simulator.reported[0].starts_with(REPORT_PREFIX));
}

#[test]
fn nothing_is_reported_when_nothing_is_wrong() {
    let mut simulator = Simulator::default();

    assert_eq!(check_options(&mut simulator, false), None);
    assert!(simulator.reported.is_empty());
}

#[test]
fn being_spared_the_report_suppresses_only_the_telling() {
    let mut simulator = Simulator {
        wrong: vec!["GMIN="],
        ..Simulator::default()
    };
    let gathered = check_options(&mut simulator, true);

    assert!(gathered.is_some());
    assert_eq!(simulator.looked_at.len(), SIMULATOR_OPTIONS.len());
    assert!(simulator.reported.is_empty());
}

#[test]
fn the_options_are_looked_at_in_the_recovered_order() {
    let mut simulator = Simulator::default();
    check_options(&mut simulator, false);
    let expected: Vec<&str> = SIMULATOR_OPTIONS.iter().map(|option| option.name).collect();

    assert_eq!(simulator.looked_at, expected);
}
