use super::*;

#[test]
fn the_count_is_what_the_table_holds() {
    assert_eq!(ACCESSORS.len(), ACCESSOR_COUNT);
}

#[test]
fn the_table_is_sorted_so_it_can_be_searched() {
    assert!(
        ACCESSORS
            .windows(2)
            .all(|pair| pair[0].routine < pair[1].routine)
    );
}

#[test]
fn every_width_is_one_a_machine_can_load_in_one_go() {
    for held in &ACCESSORS {
        assert!(
            matches!(held.width, 1 | 2 | 4 | 8),
            "{:#010X}",
            held.routine
        );
    }
}

#[test]
fn reads_outnumber_writes() {
    // So a good half of these fields are never set through a routine of
    // their own.
    let reads = going(Direction::Reads).len();
    let writes = going(Direction::Writes).len();

    assert!(reads > writes, "{reads} reads, {writes} writes");
}

#[test]
fn and_both_ways_are_well_represented() {
    assert!(going(Direction::Writes).len() * 3 > ACCESSORS.len());
}

#[test]
fn the_widest_fields_are_the_commonest() {
    // Which in a program of this age means these are mostly references to
    // other objects rather than values.
    let widths = widths_in_use();

    assert_eq!(widths[0].0, 8);
}

#[test]
fn every_width_a_machine_can_load_is_used_at_least_once() {
    let widths = widths_in_use();

    for wide in [1u8, 2, 4, 8] {
        assert!(widths.iter().any(|(held, _)| *held == wide), "{wide}");
    }
}

#[test]
fn some_places_are_reached_by_several_routines() {
    let commonest = commonest_places(5);

    assert!(commonest[0].1 > 1);
    assert!(commonest[0].1 >= commonest[4].1);
}

#[test]
fn the_commonest_places_are_near_the_front_of_an_object() {
    // Which is where a base class puts what it keeps.
    for (offset, _) in commonest_places(5) {
        assert!(offset < 0x100, "{offset:#x}");
    }
}

#[test]
fn many_places_are_read_and_never_written() {
    let orphans = read_but_never_written();

    assert!(!orphans.is_empty());
    assert!(orphans.len() * 2 > commonest_places(usize::MAX).len() / 2);
}

#[test]
fn a_place_that_is_written_is_not_among_them() {
    let orphans = read_but_never_written();
    for held in going(Direction::Writes) {
        assert!(!orphans.contains(&held.offset), "{:#x}", held.offset);
    }
}

#[test]
fn an_accessor_can_be_found_by_its_address() {
    let known = ACCESSORS[0].routine;

    assert!(accessor_at(known).is_some());
    assert!(accessor_at(0).is_none());
    assert!(accessor_at(0xFFFF_FFFF).is_none());
}

#[test]
fn a_place_can_be_found_by_its_offset() {
    let known = ACCESSORS[0].offset;

    assert!(!reaching(known).is_empty());
    assert!(reaching(0xFFFF_FFFF).is_empty());
}

#[test]
fn none_of_these_is_already_a_landing_pad_or_a_shim() {
    // The sweeps are of one population and must not overlap.
    for held in ACCESSORS.iter().take(200) {
        assert!(
            crate::frame_pads::pad_at(held.routine).is_none(),
            "{:#010X}",
            held.routine
        );
        assert!(
            crate::shim_routines::target_of(held.routine).is_none(),
            "{:#010X}",
            held.routine
        );
    }
}

#[test]
fn the_places_reached_most_often_are_reached_at_several_widths() {
    // Because objects of different classes are laid out over each other:
    // an offset does not identify a field.
    let mut disagreeing = 0;
    for (offset, _) in commonest_places(40) {
        let mut widths: Vec<u8> = reaching(offset).iter().map(|held| held.width).collect();
        widths.sort_unstable();
        widths.dedup();
        if widths.len() > 1 {
            disagreeing += 1;
        }
    }

    assert!(disagreeing * 2 > 40, "{disagreeing} of the 40 commonest");
}

#[test]
fn but_most_places_over_all_are_reached_at_one_width() {
    // The busy places are the ambiguous ones; the rare ones are clean.
    let mut ambiguous = 0;
    let mut places = 0;
    for (offset, _) in commonest_places(usize::MAX) {
        places += 1;
        let mut widths: Vec<u8> = reaching(offset).iter().map(|held| held.width).collect();
        widths.sort_unstable();
        widths.dedup();
        if widths.len() > 1 {
            ambiguous += 1;
        }
    }

    assert!(ambiguous * 2 < places, "{ambiguous} of {places}");
}

#[test]
fn which_is_why_none_of_these_offsets_is_given_a_name() {
    // Naming one would be inventing something the program does not say.
    let mut distinct: Vec<u8> = reaching(commonest_places(1)[0].0)
        .iter()
        .map(|held| held.width)
        .collect();
    distinct.sort_unstable();
    distinct.dedup();

    assert!(distinct.len() > 2, "{distinct:?}");
}
