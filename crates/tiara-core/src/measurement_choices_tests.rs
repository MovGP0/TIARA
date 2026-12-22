use super::*;

#[derive(Debug, Default)]
struct Column {
    offered: bool,
    kind: i32,
    chosen: i32,
    cleared: usize,
    prepared: usize,
    added: Vec<String>,
    choices: Vec<i32>,
    order: Vec<&'static str>,
}

impl MeasurementListHost for Column {
    fn measurements_offered(&mut self) -> bool {
        self.offered
    }

    fn curve_kind(&mut self) -> i32 {
        self.kind
    }

    fn clear(&mut self) {
        self.cleared += 1;
        self.added.clear();
        self.order.push("clear");
    }

    fn prepare_curve(&mut self) {
        self.prepared += 1;
        self.order.push("prepare");
    }

    fn add(&mut self, measurement: &str) {
        self.added.push(measurement.to_owned());
        self.order.push("add");
    }

    fn chosen_measurement(&mut self) -> i32 {
        self.chosen
    }

    fn choose(&mut self, measurement: i32) {
        self.choices.push(measurement);
        self.order.push("choose");
    }
}

fn column(kind: i32) -> Column {
    Column {
        offered: true,
        kind,
        ..Column::default()
    }
}

#[test]
fn every_kind_offers_its_average_first() {
    for unit in [AxisUnit::Time, AxisUnit::Level, AxisUnit::Frequency] {
        assert_eq!(measurements_for(unit)[0], "Average", "{unit:?}");
    }
}

#[test]
fn only_a_frequency_curve_offers_the_margins() {
    for name in ["Gain margin", "Phase margin"] {
        assert!(FREQUENCY_MEASUREMENTS.contains(&name));
        assert!(!TIME_MEASUREMENTS.contains(&name));
        assert!(!LEVEL_MEASUREMENTS.contains(&name));
    }
}

#[test]
fn only_a_frequency_curve_is_asked_anything_about_its_horizontal_axis() {
    for name in ["XMIN", "XMAX"] {
        assert!(FREQUENCY_MEASUREMENTS.contains(&name));
        assert!(!TIME_MEASUREMENTS.contains(&name));
    }
}

#[test]
fn a_swept_level_curve_has_nothing_to_ripple_against() {
    for name in ["Absolute Ripple", "Relative Ripple"] {
        assert!(!LEVEL_MEASUREMENTS.contains(&name));
        assert!(TIME_MEASUREMENTS.contains(&name));
    }
}

#[test]
fn each_shorter_list_is_contained_in_each_longer_one() {
    for name in LEVEL_MEASUREMENTS {
        assert!(TIME_MEASUREMENTS.contains(&name), "{name}");
    }
    for name in TIME_MEASUREMENTS {
        assert!(FREQUENCY_MEASUREMENTS.contains(&name), "{name}");
    }
}

#[test]
fn the_kinds_agree_with_the_ones_the_range_labels_are_chosen_from() {
    // Two functions recovered apart, neither aware of the other.
    assert_eq!(AxisUnit::from_mode(0), Some(AxisUnit::Time));
    assert!(measurements_for(AxisUnit::Time).contains(&"Absolute Ripple"));
    assert_eq!(AxisUnit::from_mode(2), Some(AxisUnit::Frequency));
    assert!(measurements_for(AxisUnit::Frequency).contains(&"Gain margin"));
}

#[test]
fn a_curve_against_time_is_offered_its_five() {
    let mut host = column(0);
    fill_measurements(&mut host);

    assert_eq!(host.added, TIME_MEASUREMENTS);
}

#[test]
fn a_curve_against_frequency_is_offered_its_nine() {
    let mut host = column(2);
    fill_measurements(&mut host);

    assert_eq!(host.added, FREQUENCY_MEASUREMENTS);
}

#[test]
fn a_kind_that_matches_none_of_the_three_leaves_the_list_empty() {
    let mut host = column(7);
    fill_measurements(&mut host);

    assert_eq!(host.cleared, 1);
    assert!(host.added.is_empty());
}

#[test]
fn nothing_happens_at_all_when_the_column_is_not_offered() {
    let mut host = Column {
        offered: false,
        kind: 2,
        ..Column::default()
    };
    fill_measurements(&mut host);

    assert_eq!(host.cleared, 0);
    assert!(host.order.is_empty());
}

#[test]
fn the_list_is_emptied_before_the_curve_is_readied_and_filled() {
    let mut host = column(1);
    fill_measurements(&mut host);

    assert_eq!(
        host.order,
        ["clear", "prepare", "add", "add", "add", "choose"]
    );
}

#[test]
fn what_was_chosen_is_set_again_by_number_after_the_rebuild() {
    let mut host = Column {
        chosen: 4,
        ..column(2)
    };
    fill_measurements(&mut host);

    assert_eq!(host.choices, [4]);
}

#[test]
fn a_number_that_meant_one_measurement_may_mean_another_afterwards() {
    // Position 4 is "Relative Ripple" against frequency and "YMAX"
    // against time; the same number survives the change.
    assert_eq!(FREQUENCY_MEASUREMENTS[4], "Relative Ripple");
    assert_eq!(TIME_MEASUREMENTS[4], "YMAX");
}

#[test]
fn a_number_may_come_to_mean_nothing_at_all() {
    // Nothing sits at position 4 of the shortest list.
    assert!(LEVEL_MEASUREMENTS.len() <= 4);
}
