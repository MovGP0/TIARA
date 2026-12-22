use super::*;

#[derive(Default)]
struct Help {
    contexts: Vec<u16>,
}

impl HelpAdapter for Help {
    fn open_context(&mut self, context: u16) {
        self.contexts.push(context);
    }
}

fn width(bits: u32) -> PatternWidth {
    PatternWidth::new(bits).unwrap()
}

#[test]
fn update_routes_lifecycle_method_accept_and_close_messages() {
    let mut window = Window::new(
        PatternDescriptor::default(),
        width(8),
        DialogFormats::default(),
    );
    for message in [
        Message::Shown,
        Message::MethodSelected(PatternMethod::CountDown),
        Message::InitialChanged("01".to_owned()),
        Message::StepChanged("01".to_owned()),
        Message::LimitChanged("00".to_owned()),
        Message::Ok,
        Message::Help,
        Message::CloseRequested,
    ] {
        drop(window.update(message));
    }
    assert_eq!(window.selected_method(), PatternMethod::CountDown);
}

#[test]
fn fun_0140c7c0_show_restores_method_prompt_and_count_editors() {
    let descriptor = PatternDescriptor {
        method: PatternMethod::CountUp,
        step: 3,
        limit: 9,
        ..PatternDescriptor::default()
    };
    let mut window = Window::new(descriptor, width(8), DialogFormats::default());
    window.selected_method = PatternMethod::FillOne;
    window.step.text = "changed".to_owned();

    window.show_with_prompt("Localized hex prompt");

    assert_eq!(window.selected_method(), PatternMethod::CountUp);
    assert_eq!(
        window.initial_editor().placeholder(),
        "Localized hex prompt"
    );
    assert_eq!(window.step_editor().placeholder(), "Localized hex prompt");
    assert_eq!(window.limit_editor().placeholder(), "Localized hex prompt");
    assert_eq!(window.step_editor().text(), "03");
    assert!(window.initial_editor().is_enabled());
    assert!(window.step_editor().is_in_tab_order());
    assert!(window.limit_editor().is_enabled());
}

#[test]
fn fun_0140c9d0_help_uses_context_and_suppresses_default_handling() {
    let mut window = Window::new(
        PatternDescriptor::default(),
        width(8),
        DialogFormats::default(),
    );
    window.set_help_context(27);
    let mut help = Help::default();

    let dispatch = window.show_help(&mut help);
    drop(window.update(Message::Help));

    assert_eq!(help.contexts, [27]);
    assert_eq!(
        dispatch,
        HelpDispatch {
            handled: true,
            call_default_handler: false,
        }
    );
    assert_eq!(window.take_help_request(), Some(27));
    assert_eq!(window.take_help_request(), None);
}

#[test]
fn fixed_method_refresh_sets_defaults_and_disables_all_value_editors() {
    let mut window = Window::new(
        PatternDescriptor::default(),
        width(8),
        DialogFormats::default(),
    );

    window.method_clicked(PatternMethod::WalkZeroRight);

    assert_eq!(window.descriptor().method, PatternMethod::WalkZeroRight);
    assert_eq!(window.initial_editor().text(), "7F");
    assert_eq!(window.step_editor().text(), NOT_ASSIGNED);
    assert!(!window.initial_editor().is_enabled());
    assert!(!window.step_editor().is_in_tab_order());
    assert!(!window.limit_editor().is_enabled());
}

#[test]
fn count_method_refresh_restores_staged_values_and_enables_editors() {
    let descriptor = PatternDescriptor {
        method: PatternMethod::CountUp,
        step: 2,
        limit: 0x20,
        ..PatternDescriptor::default()
    };
    let window = Window::new(descriptor, width(8), DialogFormats::default());

    assert_eq!(window.initial_editor().text(), "00");
    assert_eq!(window.step_editor().text(), "02");
    assert_eq!(window.limit_editor().text(), "20");
    assert!(window.initial_editor().is_enabled());
    assert!(window.step_editor().is_in_tab_order());
    assert!(window.limit_editor().is_enabled());
}

#[test]
fn repeated_method_selection_discards_unparsed_editor_text() {
    let descriptor = PatternDescriptor {
        method: PatternMethod::CountUp,
        step: 3,
        limit: 9,
        ..PatternDescriptor::default()
    };
    let mut window = Window::new(descriptor, width(8), DialogFormats::default());
    drop(window.update(Message::StepChanged("AA".to_owned())));

    window.method_clicked(PatternMethod::CountUp);

    assert_eq!(window.step_editor().text(), "03");
}

#[test]
fn count_accept_validates_in_recovered_order_and_commits_all_values() {
    let descriptor = PatternDescriptor {
        method: PatternMethod::CountDown,
        first: 2,
        last: 7,
        step: 1,
        limit: 7,
        ..PatternDescriptor::default()
    };
    let mut window = Window::new(descriptor, width(8), DialogFormats::default());
    drop(window.update(Message::InitialChanged("FE".to_owned())));
    drop(window.update(Message::StepChanged("02".to_owned())));
    drop(window.update(Message::LimitChanged("0A".to_owned())));

    assert!(window.try_accept());

    assert_eq!(
        window.accepted_descriptor(),
        Some(PatternDescriptor {
            initial: 0xFE,
            step: 2,
            limit: 10,
            ..descriptor
        })
    );
}

#[test]
fn invalid_values_report_only_the_first_label_and_do_not_partially_commit() {
    let descriptor = PatternDescriptor {
        method: PatternMethod::CountUp,
        initial: 4,
        step: 5,
        limit: 6,
        ..PatternDescriptor::default()
    };
    let mut window = Window::new(descriptor, width(8), DialogFormats::default());
    drop(window.update(Message::StepChanged("not hex".to_owned())));
    drop(window.update(Message::LimitChanged("also bad".to_owned())));
    drop(window.update(Message::InitialChanged("still bad".to_owned())));

    assert!(!window.try_accept());

    assert_eq!(
        window.last_error(),
        Some("Invalid value: Increment/decrement")
    );
    assert_eq!(window.descriptor(), descriptor);
    assert!(window.accepted_descriptor().is_none());
}

#[test]
fn binary_fixed_validation_requires_the_configured_character_count() {
    let mut window = Window::new(
        PatternDescriptor {
            method: PatternMethod::FillOne,
            ..PatternDescriptor::default()
        },
        width(4),
        DialogFormats {
            fixed: NumberFormat::Binary,
            count: NumberFormat::Hexadecimal,
        },
    );
    window.initial.text = "111".to_owned();

    assert!(!window.try_accept());
    assert_eq!(window.last_error(), Some("Invalid value: Initial"));
}

#[test]
fn one_validation_failure_vetoes_one_close_request() {
    let mut window = Window::new(
        PatternDescriptor {
            method: PatternMethod::CountUp,
            ..PatternDescriptor::default()
        },
        width(8),
        DialogFormats::default(),
    );
    window.step.text = "not hex".to_owned();

    assert!(!window.try_accept());
    assert!(!window.query_close());
    assert!(window.query_close());
}
