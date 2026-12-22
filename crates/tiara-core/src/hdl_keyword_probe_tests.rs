use super::*;

#[test]
fn a_match_and_a_miss_both_lead_somewhere() {
    for probe in KEYWORD_PROBES {
        assert_ne!(probe.state(true), probe.state(false));
        assert!(probe.state(true) > 0);
        assert!(probe.state(false) > 0);
    }
}

#[test]
fn a_match_moves_on_by_exactly_one_more_than_a_miss() {
    for probe in KEYWORD_PROBES {
        assert_eq!(probe.step(), 1, "{probe:?}");
    }
}

#[test]
fn the_second_probe_answers_from_a_step_further_along() {
    assert_eq!(
        SECOND_TABLE_PROBE.unmatched,
        ALWAYS_TABLE_PROBE.unmatched + 1
    );
    assert_eq!(SECOND_TABLE_PROBE.matched, ALWAYS_TABLE_PROBE.matched + 1);
}

#[test]
fn no_two_probes_read_the_same_table() {
    let mut tables: Vec<u32> = KEYWORD_PROBES.iter().map(|probe| probe.table).collect();
    let before = tables.len();
    tables.sort_unstable();
    tables.dedup();

    assert_eq!(tables.len(), before);
}

#[test]
fn most_probes_share_a_state_pair_and_so_are_alternatives_not_a_chain() {
    let sharing = KEYWORD_PROBES
        .iter()
        .filter(|probe| {
            probe.unmatched == ALWAYS_TABLE_PROBE.unmatched
                && probe.matched == ALWAYS_TABLE_PROBE.matched
        })
        .count();

    assert_eq!(sharing, 3);
    assert_ne!(THIRD_TABLE_PROBE.table, ALWAYS_TABLE_PROBE.table);
}

#[test]
fn the_first_probes_states_are_the_lowest_pair() {
    assert_eq!(ALWAYS_TABLE_PROBE.unmatched, 1);
    assert_eq!(ALWAYS_TABLE_PROBE.matched, 2);
}

#[test]
fn one_probes_match_is_the_others_miss() {
    // Which is what makes them a chain rather than two choices.
    assert_eq!(ALWAYS_TABLE_PROBE.matched, SECOND_TABLE_PROBE.unmatched);
}
