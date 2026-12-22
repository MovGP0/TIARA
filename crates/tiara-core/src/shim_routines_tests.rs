use super::*;

#[test]
fn the_count_is_what_the_groups_hold() {
    assert_eq!(counted(), SHIM_COUNT);
}

#[test]
fn no_shim_is_listed_twice() {
    let mut routines: Vec<u32> = SHIMS
        .iter()
        .flat_map(|group| group.members.iter().copied())
        .collect();
    let before = routines.len();
    routines.sort_unstable();
    routines.dedup();

    assert_eq!(routines.len(), before);
}

#[test]
fn no_target_is_listed_twice() {
    let mut targets: Vec<u32> = SHIMS.iter().map(|group| group.target).collect();
    let before = targets.len();
    targets.sort_unstable();
    targets.dedup();

    assert_eq!(targets.len(), before);
}

#[test]
fn every_group_is_sorted_so_it_can_be_searched() {
    for group in SHIMS {
        assert!(
            group.members.windows(2).all(|pair| pair[0] < pair[1]),
            "{:#010X}",
            group.target
        );
    }
}

#[test]
fn no_group_is_empty() {
    for group in SHIMS {
        assert!(!group.members.is_empty(), "{:#010X}", group.target);
    }
}

#[test]
fn a_shim_never_stands_in_front_of_itself() {
    for group in SHIMS {
        assert!(
            !group.members.contains(&group.target),
            "{:#010X}",
            group.target
        );
    }
}

#[test]
fn most_targets_are_stood_in_front_of_by_exactly_one() {
    // Which says these are emitted per call site and not per routine.
    let alone = targets_with_one_shim();

    assert!(alone * 2 > SHIMS.len(), "{alone} of {}", SHIMS.len());
}

#[test]
fn but_a_few_are_stood_in_front_of_by_many() {
    let busiest = most_stood_in_front_of(5);

    assert_eq!(busiest.len(), 5);
    assert!(busiest[0].1 > 50, "{busiest:?}");
    assert!(busiest[0].1 > busiest[4].1);
}

#[test]
fn the_busiest_are_the_routines_the_program_leans_on() {
    // Assigning a string is the one with the most, which is what a program
    // built out of strings looks like from underneath.
    let busiest = most_stood_in_front_of(1);

    assert_eq!(busiest[0].0, 0x00414AD0);
}

#[test]
fn a_shim_can_be_found_by_its_address() {
    let known = SHIMS[0].members[0];

    assert_eq!(target_of(known), Some(SHIMS[0].target));
    assert_eq!(target_of(0), None);
    assert_eq!(target_of(0xFFFF_FFFF), None);
}

#[test]
fn and_a_target_by_its_own() {
    for group in SHIMS.iter().take(20) {
        let found = shims_for(group.target).expect("it is listed");

        assert_eq!(found.members.len(), group.members.len());
    }
    assert!(shims_for(0).is_none());
}

#[test]
fn none_of_these_is_already_spoken_for_as_a_landing_pad() {
    // The two sweeps are of one population and must not overlap.
    for group in SHIMS.iter().take(200) {
        for routine in group.members {
            assert!(
                crate::frame_pads::pad_at(*routine).is_none(),
                "{routine:#010X}"
            );
        }
    }
}
