use super::*;

fn syntax() -> CommandSyntax<'static> {
    CommandSyntax {
        mode_keyword: "Run",
        segment_end: ";",
        argument_open: "(",
        argument_separator: ",",
        other_action: "None",
    }
}

#[test]
fn a_command_without_the_keyword_makes_no_action_at_all() {
    assert_eq!(parse_command("nothing here;", &syntax()), None);
    assert_eq!(parse_command("", &syntax()), None);
}

#[test]
fn the_keyword_is_what_the_mode_is_set_to() {
    let action = parse_command("Run Save;", &syntax()).expect("an action");

    assert_eq!(action.mode, "Run");
}

#[test]
fn a_command_that_says_to_save_is_a_save() {
    let action = parse_command("Run Save;", &syntax()).expect("an action");

    assert_eq!(action.action, SAVE_ACTION);
    assert_eq!(action.ref_curve, "");
}

#[test]
fn saving_is_tested_for_before_comparing() {
    let action = parse_command("Run Save Compare(a,1,2) ;", &syntax()).expect("an action");

    assert_eq!(action.action, SAVE_ACTION);
}

#[test]
fn a_command_that_is_neither_takes_the_third_name() {
    let action = parse_command("Run something;", &syntax()).expect("an action");

    assert_eq!(action.action, "None");
}

#[test]
fn a_command_with_no_terminator_reads_as_neither() {
    // The stretch between the keyword and a terminator that is not there
    // comes out empty.
    let action = parse_command("Run Save", &syntax()).expect("an action");

    assert_eq!(action.action, "None");
}

#[test]
fn the_arguments_stop_two_characters_before_the_end_of_the_stretch() {
    // A command whose bracket is closed by a single character loses the
    // last character of its arguments with it.
    let action = parse_command("Run Compare(out,5%,100);", &syntax()).expect("an action");

    assert_eq!(action.points, "10");
}

#[test]
fn a_comparison_gives_up_its_three_arguments_in_order() {
    let action = parse_command("Run Compare(out,5%,100) ;", &syntax()).expect("an action");

    assert_eq!(action.action, COMPARE_ACTION);
    assert_eq!(action.ref_curve, "out");
    assert_eq!(action.tolerance, "5%");
    assert_eq!(action.points, "100");
}

#[test]
fn the_points_take_everything_still_left() {
    let action = parse_command("Run Compare(out,5%,100,200) ;", &syntax()).expect("an action");

    assert_eq!(action.points, "100,200");
}

#[test]
fn a_comparison_with_no_separator_puts_it_all_in_the_points() {
    let action = parse_command("Run Compare(out) ;", &syntax()).expect("an action");

    assert_eq!(action.ref_curve, "");
    assert_eq!(action.tolerance, "");
    assert_eq!(action.points, "out");
}

#[test]
fn a_comparison_with_one_separator_leaves_the_tolerance_empty() {
    let action = parse_command("Run Compare(out,100) ;", &syntax()).expect("an action");

    assert_eq!(action.ref_curve, "out");
    assert_eq!(action.tolerance, "");
    assert_eq!(action.points, "100");
}

#[test]
fn the_marks_are_the_callers_to_choose() {
    let other = CommandSyntax {
        mode_keyword: "Do",
        segment_end: "|",
        argument_open: "[",
        argument_separator: ";",
        other_action: "?",
    };
    let action = parse_command("Do Compare[out;5%;100] |", &other).expect("an action");

    assert_eq!(action.mode, "Do");
    assert_eq!(action.ref_curve, "out");
    assert_eq!(action.tolerance, "5%");
    assert_eq!(action.points, "100");
}

#[test]
fn this_writer_only_ever_produces_one_mode() {
    // The reader at 0x012F2450 knows three; the other two come from
    // somewhere else.
    let first = parse_command("Run Save;", &syntax()).expect("an action");
    let second = parse_command("Run Compare(a,b,c) ;", &syntax()).expect("an action");

    assert_eq!(first.mode, second.mode);
}

#[test]
fn the_keyword_may_sit_anywhere_in_the_command() {
    let action = parse_command("please Run Save;", &syntax()).expect("an action");

    assert_eq!(action.action, SAVE_ACTION);
}

#[test]
fn only_what_lies_before_the_terminator_is_read() {
    let action = parse_command("Run;Save", &syntax()).expect("an action");

    assert_eq!(action.action, "None");
}
