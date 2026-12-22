use super::{Message, SweepType, TABS, TITLE, Window};

// DC-NESTED-RUN-001: both tab inputs must reach the simulation request.
#[test]
fn dc_nested_request_preserves_both_sources() {
    let mut window = Window::default();
    window.offer_sources(vec!["V1".to_owned(), "V2".to_owned()]);
    window.update(Message::TabChosen(1));
    window.update(Message::InputChosen("V2".to_owned()));
    window.update(Message::EndChanged("2".to_owned()));
    window.update(Message::PointsChanged("3".to_owned()));
    let directive = window
        .asking()
        .unwrap()
        .linear_analysis()
        .unwrap()
        .directive();
    assert!(
        directive.contains("V1") && directive.contains("V2 0 2 1"),
        "{directive}"
    );
}

#[test]
fn it_opens_on_the_main_sweep_as_the_resource_does() {
    let window = Window::default();
    assert_eq!(window.showing(), 0);
    assert_eq!(TABS, ["Main sweep", "Nested sweep"]);
    assert_eq!(TITLE, "DC Transfer Characteristic");
    // Linear is what a DC transfer curve wants.
    assert_eq!(window.main().sweep_type, SweepType::Linear);
    assert!(!window.hysteresis());
}

#[test]
fn a_count_of_points_becomes_a_step_across_the_range() {
    let mut window = Window::default();
    window.offer_sources(vec!["V1".to_owned()]);
    window.update(Message::PointsChanged("101".to_owned()));
    assert_eq!(
        window
            .asking()
            .unwrap()
            .linear_analysis()
            .unwrap()
            .directive(),
        ".DC V1 0 5 0.05"
    );
}

#[test]
fn invalid_fields_are_refused_instead_of_changing_the_requested_sweep() {
    for message in [
        Message::EndChanged("bad".to_owned()),
        Message::EndChanged("1/0".to_owned()),
        Message::EndChanged("0".to_owned()),
        Message::StartChanged("5".to_owned()),
        Message::PointsChanged("1".to_owned()),
        Message::PointsChanged("2.5".to_owned()),
        Message::PointsChanged("100001".to_owned()),
    ] {
        let mut window = Window::default();
        window.offer_sources(vec!["V1".to_owned()]);
        window.update(message);
        assert!(window.asking().is_err());
        assert!(!window.can_ask());
    }
}

#[test]
fn the_fields_belong_to_the_tab_that_is_showing() {
    let mut window = Window::default();
    window.update(Message::StartChanged("1".to_owned()));
    window.update(Message::TabChosen(1));
    window.update(Message::StartChanged("2".to_owned()));

    assert_eq!(window.main().start, "1");
    assert_eq!(window.nested().start, "2");
    // And a tab that does not exist does not move the showing one past
    // the end.
    window.update(Message::TabChosen(9));
    assert_eq!(window.showing(), 1);
}

#[test]
fn the_sheets_sources_fill_the_input_list_and_the_first_is_taken() {
    let mut window = Window::default();
    assert!(!window.can_ask());

    window.offer_sources(vec!["V1".to_owned(), "V2".to_owned()]);
    assert!(window.can_ask());
    assert_eq!(window.main().input, "V1");

    // Offering them again does not undo a choice already made.
    window.update(Message::InputChosen("V2".to_owned()));
    window.offer_sources(vec!["V1".to_owned(), "V2".to_owned()]);
    assert_eq!(window.main().input, "V2");
}

#[test]
fn what_is_typed_is_what_is_asked_for() {
    let mut window = Window::default();
    window.offer_sources(vec!["V1".to_owned()]);
    window.update(Message::StartChanged("0".to_owned()));
    window.update(Message::EndChanged("10".to_owned()));
    window.update(Message::PointsChanged("11".to_owned()));

    assert_eq!(
        window
            .asking()
            .unwrap()
            .linear_analysis()
            .unwrap()
            .directive(),
        ".DC V1 0 10 1"
    );
}

#[test]
fn disabling_nesting_keeps_its_draft_range_and_asks_for_one_sweep() {
    let mut window = Window::default();
    window.offer_sources(vec!["V1".to_owned(), "V2".to_owned()]);
    window.update(Message::TabChosen(1));
    window.update(Message::InputChosen("V2".to_owned()));
    window.update(Message::EndChanged("3".to_owned()));
    assert!(window.nested_is_written());
    window.update(Message::InputChosen(super::NO_NESTED_INPUT.to_owned()));
    assert_eq!(window.nested().end, "3");
    assert!(!window.nested_is_written());
    assert!(matches!(
        window.asking(),
        Ok(tiara_core::dc_sweep::Request { nested: None, .. })
    ));
}

#[test]
fn the_buttons_leave_the_settings_alone() {
    let before = Window::default();
    let mut window = Window::default();
    for message in [
        Message::Accepted,
        Message::Cancelled,
        Message::HelpRequested,
    ] {
        window.update(message);
    }
    assert_eq!(window, before);
}

#[test]
fn nested_validation_rejects_duplicate_missing_sources_and_excessive_products() {
    for (input, points) in [("v1", "3"), ("V9", "3"), ("V2", "100001"), ("V2", "100000")] {
        let mut window = Window::default();
        window.offer_sources(vec!["V1".to_owned(), "V2".to_owned()]);
        window.update(Message::TabChosen(1));
        window.update(Message::InputChosen(input.to_owned()));
        window.update(Message::PointsChanged(points.to_owned()));
        assert!(window.asking().is_err());
    }
}

#[test]
fn both_tabs_accept_engineering_units_and_refuse_logarithmic_spacing() {
    let mut window = Window::default();
    window.offer_sources(vec!["V1".to_owned(), "V2".to_owned()]);
    for tab in 0..2 {
        window.update(Message::TabChosen(tab));
        if tab == 1 {
            window.update(Message::InputChosen("V2".to_owned()));
        }
        window.update(Message::EndChanged("2m".to_owned()));
        window.update(Message::PointsChanged("3".to_owned()));
        assert!(window.asking().is_ok());
        window.update(Message::SweepTypeSelected(SweepType::Logarithmic));
        assert!(window.asking().unwrap_err().contains("logarithmic"));
        window.update(Message::SweepTypeSelected(SweepType::Linear));
    }
    assert_eq!(
        window
            .asking()
            .unwrap()
            .linear_analysis()
            .unwrap()
            .directive(),
        ".DC V1 0 0.002 0.001 V2 0 0.002 0.001"
    );
}

// DC-DESCENDING-RUN-001: each tab retains its own signed increment.
#[test]
fn descending_dc_tabs_keep_bounds_count_and_signed_increment() {
    let mut window = Window::default();
    window.offer_sources(vec!["V1".to_owned(), "V2".to_owned()]);
    for tab in 0..2 {
        window.update(Message::TabChosen(tab));
        if tab == 1 {
            window.update(Message::InputChosen("V2".to_owned()));
        }
        window.update(Message::StartChanged("2m".to_owned()));
        window.update(Message::EndChanged("-2m".to_owned()));
        window.update(Message::PointsChanged("5".to_owned()));
        assert!(window.can_ask());
    }
    assert_eq!(
        window
            .asking()
            .unwrap()
            .linear_analysis()
            .unwrap()
            .directive(),
        ".DC V1 0.002 -0.002 -0.001 V2 0.002 -0.002 -0.001"
    );
}

// DC-NESTED-LOG-RUN-001: this count is total points, not points per decade.
#[test]
fn logarithmic_nested_dc_accepts_a_positive_range_and_keeps_the_selected_count() {
    let mut window = Window::default();
    window.offer_sources(vec!["V1".to_owned(), "V2".to_owned()]);
    window.update(Message::TabChosen(1));
    window.update(Message::InputChosen("v2".to_owned()));
    window.update(Message::StartChanged("1m".to_owned()));
    window.update(Message::EndChanged("1k".to_owned()));
    window.update(Message::PointsChanged("7".to_owned()));
    window.update(Message::SweepTypeSelected(SweepType::Logarithmic));
    assert!(window.can_ask(), "{:?}", window.asking());
    assert!(window.nested_is_written());
    assert_eq!(window.nested().points, "7");
    window.update(Message::InputChosen(super::NO_NESTED_INPUT.to_owned()));
    assert!(window.can_ask());
    assert!(!window.nested_is_written());
    assert_eq!(window.nested().sweep_type, SweepType::Logarithmic);
}

#[test]
fn logarithmic_nested_dc_refuses_bad_bounds_counts_and_combined_limits() {
    for (start, end, points) in [
        ("0", "10", "3"),
        ("-1", "10", "3"),
        ("1", "1", "3"),
        ("10", "1", "3"),
        ("1", "1e51", "3"),
        ("1", "1/0", "3"),
        ("1", "10", "1"),
        ("1", "10", "2.5"),
        ("1", "10", "100000"),
    ] {
        let mut window = Window::default();
        window.offer_sources(vec!["V1".to_owned(), "V2".to_owned()]);
        window.update(Message::TabChosen(1));
        window.update(Message::InputChosen("V2".to_owned()));
        window.update(Message::StartChanged(start.to_owned()));
        window.update(Message::EndChanged(end.to_owned()));
        window.update(Message::PointsChanged(points.to_owned()));
        window.update(Message::SweepTypeSelected(SweepType::Logarithmic));
        assert!(
            window.asking().is_err(),
            "{start} to {end} in {points} points"
        );
    }
}
