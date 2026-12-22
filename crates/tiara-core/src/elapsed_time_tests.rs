use super::*;

#[test]
fn the_coarsest_unit_that_reaches_one_leads() {
    assert_eq!(ElapsedForm::for_seconds(0), ElapsedForm::Seconds);
    assert_eq!(ElapsedForm::for_seconds(59), ElapsedForm::Seconds);
    assert_eq!(ElapsedForm::for_seconds(60), ElapsedForm::Minutes);
    assert_eq!(ElapsedForm::for_seconds(3599), ElapsedForm::Minutes);
    assert_eq!(ElapsedForm::for_seconds(3600), ElapsedForm::Hours);
    assert_eq!(ElapsedForm::for_seconds(86_399), ElapsedForm::Hours);
    assert_eq!(ElapsedForm::for_seconds(86_400), ElapsedForm::Days);
}

#[test]
fn the_leading_number_is_never_zero() {
    for seconds in [0, 1, 59, 60, 3600, 86_400, 200_000] {
        let written = format_elapsed(seconds);
        assert!(
            !written.starts_with('0') || seconds == 0,
            "{seconds}: {written}"
        );
    }
}

#[test]
fn a_duration_adds_up_to_itself_rather_than_double_counting() {
    assert_eq!(format_elapsed(9_000), "2 hour(s) 30 minute(s) 0 second(s)");
}

#[test]
fn each_form_writes_what_its_template_asks_for() {
    assert_eq!(format_elapsed(5), "5 second(s)");
    assert_eq!(format_elapsed(65), "1 minute(s) 5 second(s)");
    assert_eq!(format_elapsed(3_665), "1 hour(s) 1 minute(s) 5 second(s)");
    assert_eq!(
        format_elapsed(90_065),
        "1 day(s) 1 hour(s) 1 minute(s) 5 second(s)"
    );
}

#[test]
fn plurals_are_not_made_to_agree() {
    assert_eq!(format_elapsed(1), "1 second(s)");
    assert_eq!(format_elapsed(60), "1 minute(s) 0 second(s)");
}

#[test]
fn every_template_has_as_many_placeholders_as_its_form_has_fields() {
    for form in [
        ElapsedForm::Days,
        ElapsedForm::Hours,
        ElapsedForm::Minutes,
        ElapsedForm::Seconds,
    ] {
        assert_eq!(
            form.template().matches("%d").count(),
            form.field_count(),
            "{form:?}"
        );
    }
}

#[test]
fn each_form_writes_as_many_numbers_as_its_template_takes() {
    for (seconds, form) in [
        (5, ElapsedForm::Seconds),
        (65, ElapsedForm::Minutes),
        (3_665, ElapsedForm::Hours),
        (90_065, ElapsedForm::Days),
    ] {
        let written = format_elapsed(seconds);
        let numbers = written
            .split_whitespace()
            .filter(|word| word.parse::<i64>().is_ok())
            .count();
        assert_eq!(numbers, form.field_count(), "{written}");
    }
}

#[test]
fn a_boundary_reads_as_the_larger_unit_with_nothing_left_over() {
    assert_eq!(format_elapsed(3_600), "1 hour(s) 0 minute(s) 0 second(s)");
    assert_eq!(
        format_elapsed(86_400),
        "1 day(s) 0 hour(s) 0 minute(s) 0 second(s)"
    );
}

#[test]
fn a_negative_duration_reads_as_none_at_all() {
    assert_eq!(format_elapsed(-1), "0 second(s)");
}

#[test]
fn a_long_run_still_leads_with_its_days() {
    // Ten days and a bit.
    assert_eq!(
        format_elapsed(10 * 86_400 + 3_661),
        "10 day(s) 1 hour(s) 1 minute(s) 1 second(s)"
    );
}
