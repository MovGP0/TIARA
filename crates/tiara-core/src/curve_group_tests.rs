use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
struct TestCurve {
    kind: i32,
    first: bool,
    second: bool,
}

impl TestCurve {
    const fn of(kind: i32) -> Self {
        Self {
            kind,
            first: true,
            second: true,
        }
    }
}

impl Curve for TestCurve {
    fn kind(&self) -> i32 {
        self.kind
    }

    fn first_flag(&self) -> bool {
        self.first
    }

    fn second_flag(&self) -> bool {
        self.second
    }
}

fn group(curve_count: usize) -> CurveGroup<TestCurve> {
    CurveGroup::new("Transient", 2, curve_count, TestCurve::of)
}

fn kinds(group: &CurveGroup<TestCurve>) -> Vec<i32> {
    group.curves().iter().map(Curve::kind).collect()
}

#[test]
fn a_new_group_keeps_its_name_and_kind() {
    let made = group(0);

    assert!(made.is_named("Transient"));
    assert_eq!(made.kind(), 2);
}

#[test]
fn the_name_is_matched_exactly() {
    let made = group(0);

    assert!(!made.is_named("transient"));
    assert!(!made.is_named("Transien"));
}

#[test]
fn a_new_group_starts_with_the_recovered_scale_and_capacity() {
    let made = group(0);

    assert!((made.scale() - 1.0).abs() < f64::EPSILON);
    assert_eq!(made.capacity(), 1024);
}

#[test]
fn its_curves_are_made_at_once_and_belong_to_no_kind() {
    let made = group(3);

    assert_eq!(made.curves().len(), 3);
    assert_eq!(kinds(&made), [UNASSIGNED_KIND; 3]);
}

#[test]
fn no_count_of_any_real_kind_can_see_them() {
    let made = group(3);

    for kind in 0..4 {
        assert_eq!(made.count_of_kind(kind), 0, "{kind}");
    }
}

#[test]
fn asking_for_curves_of_a_real_kind_strands_the_ones_it_started_with() {
    let mut made = group(2);
    made.set_curve_count(1, 2, TestCurve::of);

    assert_eq!(made.curves().len(), 4);
    assert_eq!(made.count_of_kind(1), 2);
    assert_eq!(made.count_of_kind(UNASSIGNED_KIND), 2);
}

#[test]
fn curves_of_a_kind_are_counted_wherever_they_sit() {
    let mut made = group(0);
    made.set_curve_count(1, 2, TestCurve::of);
    made.set_curve_count(2, 1, TestCurve::of);

    assert_eq!(made.count_of_kind(1), 2);
    assert_eq!(made.count_of_kind(2), 1);
    assert_eq!(made.count_of_kind(3), 0);
}

#[test]
fn the_first_curves_of_a_new_kind_go_in_front_of_every_other() {
    let mut made = group(0);
    made.set_curve_count(1, 2, TestCurve::of);
    made.set_curve_count(2, 1, TestCurve::of);

    assert_eq!(kinds(&made), [2, 1, 1]);
}

#[test]
fn more_curves_of_a_kind_go_directly_after_the_ones_it_has() {
    let mut made = group(0);
    made.set_curve_count(1, 2, TestCurve::of);
    made.set_curve_count(2, 1, TestCurve::of);
    made.set_curve_count(1, 4, TestCurve::of);

    assert_eq!(kinds(&made), [2, 1, 1, 1, 1]);
}

#[test]
fn fewer_curves_are_taken_from_the_end_of_that_kinds_run() {
    let mut made = group(0);
    made.set_curve_count(1, 3, TestCurve::of);
    made.set_curve_count(2, 1, TestCurve::of);
    made.set_curve_count(1, 1, TestCurve::of);

    assert_eq!(kinds(&made), [2, 1]);
    assert_eq!(made.count_of_kind(1), 1);
}

#[test]
fn taking_them_all_away_leaves_the_other_kinds_alone() {
    let mut made = group(0);
    made.set_curve_count(1, 2, TestCurve::of);
    made.set_curve_count(2, 2, TestCurve::of);
    made.set_curve_count(1, 0, TestCurve::of);

    assert_eq!(kinds(&made), [2, 2]);
}

#[test]
fn asking_for_the_number_already_held_changes_nothing() {
    let mut made = group(0);
    made.set_curve_count(1, 2, TestCurve::of);
    let before = made.curves().to_vec();
    made.set_curve_count(1, 2, TestCurve::of);

    assert_eq!(made.curves(), before.as_slice());
}

#[test]
fn a_kind_with_no_curves_answers_an_empty_range_starting_at_nothing() {
    let mut made = group(0);
    made.set_curve_count(1, 2, TestCurve::of);
    let range = made.range_of_kind(7);

    assert!(range.is_empty());
    assert_eq!(range.start, 0);
}

#[test]
fn an_empty_group_answers_an_empty_range_the_same_way() {
    assert_eq!(group(0).range_of_kind(1), 0..0);
}

#[test]
fn a_kinds_range_covers_exactly_its_own_curves() {
    let mut made = group(0);
    made.set_curve_count(1, 2, TestCurve::of);
    made.set_curve_count(2, 3, TestCurve::of);
    let range = made.range_of_kind(1);

    assert_eq!(range.len(), 2);
    for index in range {
        assert_eq!(made.curves()[index].kind(), 1);
    }
}

#[test]
fn a_curve_counts_only_when_both_of_its_flags_are_set() {
    let mut made = group(0);
    made.set_curve_count(1, 4, TestCurve::of);
    made.curves[0].first = false;
    made.curves[1].second = false;
    made.curves[2].first = false;
    made.curves[2].second = false;

    assert_eq!(made.counted_curves(), 1);
}

#[test]
fn a_group_with_no_curves_counts_none() {
    assert_eq!(group(0).counted_curves(), 0);
}
