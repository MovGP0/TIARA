use super::*;

#[test]
fn no_layer_name_is_listed_twice() {
    let mut names: Vec<&str> = LAYERS.iter().map(|(name, _)| *name).collect();
    let before = names.len();
    names.sort_unstable();
    names.dedup();

    assert_eq!(names.len(), before);
}

#[test]
fn there_are_more_names_than_numbers() {
    assert!(LAYERS.len() > numbers_in_use().len());
    assert_eq!(LAYERS.len(), 26);
    assert_eq!(numbers_in_use().len(), 14);
}

#[test]
fn a_name_the_table_does_not_hold_is_drawn_nowhere() {
    assert_eq!(layer_number("NOSUCH"), None);
    assert_eq!(layer_number(""), None);
    assert_eq!(layer_number("DRILL"), Some(15));
}

#[test]
fn eight_numbers_carry_an_outline_and_its_flooded_twin() {
    // So a layer and the copper poured onto it are one layer, told apart
    // only by the name used to write to it.
    assert_eq!(paired_numbers(), [7, 8, 9, 10, 12, 13, 14, 15]);
}

#[test]
fn each_of_those_pairs_is_one_plain_name_and_one_beginning_with_the_prefix() {
    for number in paired_numbers() {
        let names = names_on(number);

        assert_eq!(names.len(), 2);
        assert_eq!(
            names
                .iter()
                .filter(|name| name.starts_with(FLOOD_PREFIX))
                .count(),
            1,
            "{number}"
        );
    }
}

#[test]
fn two_numbers_carry_three_names_each() {
    assert_eq!(crowded_numbers(), [4, 6]);
}

#[test]
fn the_pins_the_board_outline_and_the_targets_are_one_layer() {
    let mut names = names_on(4);
    names.sort_unstable();

    assert_eq!(names, ["BRDOUT", "FLTARG", "PIN"]);
}

#[test]
fn and_the_silkscreen_carries_the_attributes_and_the_reference_designators() {
    // So anything written to describe a part ends up in the same ink as the
    // part's own outline.
    let mut names = names_on(6);
    names.sort_unstable();

    assert_eq!(names, ["ATTR", "REFDES", "SLKSCR"]);
}

#[test]
fn four_numbers_carry_one_name_each() {
    let alone: Vec<i32> = numbers_in_use()
        .into_iter()
        .filter(|number| names_on(*number).len() == 1)
        .collect();

    assert_eq!(alone, [1, 2, 3, 5]);
}

#[test]
fn exactly_one_number_in_the_range_is_drawn_on_by_nothing() {
    // A gap, which is a layer taken out and not renumbered.
    assert_eq!(unused_numbers(), [11]);
}

#[test]
fn and_the_numbers_start_at_one_rather_than_nought() {
    assert_eq!(numbers_in_use().first(), Some(&1));
    assert_eq!(numbers_in_use().last(), Some(&15));
}

#[test]
fn every_number_fits_in_four_bits() {
    // Which is what a layer number in a format of this age is.
    for number in numbers_in_use() {
        assert!((0..16).contains(&number), "{number}");
    }
}

#[test]
fn the_file_does_not_say_which_program_really_wrote_it() {
    assert_eq!(CLAIMED_PROGRAM, "PC-CARDS Version 0.02");
    assert!(!CLAIMED_PROGRAM.to_lowercase().contains("tina"));
}

#[test]
fn and_claims_a_version_below_one() {
    let version = CLAIMED_PROGRAM
        .rsplit(' ')
        .next()
        .expect("a version at the end");

    assert!(version.starts_with("0."));
}

#[test]
fn everything_is_measured_in_thousandths_of_an_inch_and_nothing_else() {
    // So a board designed in millimetres has to be converted before it can
    // be written at all.
    assert_eq!(UNIT, "MIL");
}

#[test]
fn the_view_is_written_outright_rather_than_worked_out_from_the_board() {
    // So every file opens at the same place whatever is on it.
    assert_eq!(VIEW, (750, 350, 8));
    assert_eq!(GRID_SPACING, (50, 50));
}

#[test]
fn the_visibility_line_is_not_one_entry_per_layer() {
    assert_ne!(LAYER_VISIBILITY.len(), numbers_in_use().len());
    assert_ne!(LAYER_VISIBILITY.len(), LAYERS.len());
    assert_eq!(LAYER_VISIBILITY.len(), 27);
}

#[test]
fn the_sections_are_named_once_each() {
    let mut named = SECTIONS.to_vec();
    let before = named.len();
    named.sort_unstable();
    named.dedup();

    assert_eq!(named.len(), before);
}

#[test]
fn the_file_opens_with_the_component_section() {
    assert_eq!(SECTIONS[0], "COMPONENT");
    assert_eq!(SECTIONS[1], "ENVIRONMENT");
}

#[test]
fn the_progress_line_names_what_it_is_making() {
    assert!(PROGRESS_LINE.contains("Netlist"));
}

#[test]
fn the_format_and_the_database_carry_their_own_revisions() {
    assert_eq!(FORMAT_REVISION, "1.30");
    assert_eq!(DATABASE_REVISION, "1.0");
    assert_ne!(FORMAT_REVISION, DATABASE_REVISION);
    assert_eq!(DATABASE_TYPE, "PC-Board");
    assert_eq!(GRID, 1);
}
