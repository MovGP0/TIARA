use super::*;

fn record() -> AdviceRecord {
    AdviceRecord {
        penalty: 25,
        lines: vec!["First line".to_owned(), "Second line".to_owned()],
    }
}

#[test]
fn initialization_copies_record_fields_and_clears_the_validation_marker() {
    let mut source = record();
    let window = Window::new(3, &source);
    source.penalty = 90;
    source.lines.clear();

    assert_eq!(window.title(), "Edit Advice #3");
    assert_eq!(window.penalty_text(), "25");
    assert_eq!(window.advice_lines(), ["First line", "Second line"]);
    assert!(!window.validation_requested());
    assert_eq!(window.modal_result(), None);
}

#[test]
fn activation_applies_the_formatted_title_only_when_changed() {
    let window = Window::new(3, &record());
    let mut displayed_title = "Edit Advice".to_owned();

    assert!(window.activate(&mut displayed_title));
    assert_eq!(displayed_title, "Edit Advice #3");
    assert!(!window.activate(&mut displayed_title));
    assert_eq!(displayed_title, "Edit Advice #3");
}

#[test]
fn ok_message_only_marks_the_close_for_validation() {
    let original = record();
    let mut window = Window::new(1, &original);

    drop(window.update(Message::Accept));

    assert!(window.validation_requested());
    assert_eq!(window.modal_result(), Some(ModalResult::Accept));
    assert_eq!(original, record());
}

#[test]
fn inclusive_penalty_bounds_allow_close_and_reset_the_marker() {
    for penalty in [0, 100] {
        let mut window = Window::new(1, &record());
        drop(window.update(Message::PenaltyChanged(penalty.to_string())));
        window.request_accept();

        assert_eq!(window.query_close(), Ok(CloseQueryOutcome::Allowed));
        assert!(!window.validation_requested());
        assert_eq!(window.validation_message(), None);
    }
}

#[test]
fn out_of_range_penalty_vetoes_once_and_prepares_the_editor() {
    let mut window = Window::new(1, &record());
    drop(window.update(Message::PenaltyChanged("101".to_owned())));
    window.request_accept();

    assert_eq!(window.query_close(), Ok(CloseQueryOutcome::Vetoed));
    assert_eq!(window.focus(), FocusTarget::Penalty);
    assert!(window.penalty_selection_all());
    assert_eq!(
        window.validation_message(),
        Some(ValidationMessage::PenaltyOutsideRange)
    );
    assert_eq!(
        window
            .validation_message()
            .map(ValidationMessage::resource_id),
        Some(PENALTY_MESSAGE_RESOURCE)
    );
    assert!(!window.validation_requested());

    drop(window.update(Message::Cancel));
    assert_eq!(window.query_close(), Ok(CloseQueryOutcome::Allowed));
    assert_eq!(window.modal_result(), Some(ModalResult::Cancel));
}

#[test]
fn malformed_penalty_preserves_the_unhandled_exception_boundary() {
    let mut window = Window::new(1, &record());
    drop(window.update(Message::PenaltyChanged("not an integer".to_owned())));
    window.request_accept();

    assert_eq!(window.query_close(), Err(PenaltyParseError));
    assert!(window.validation_requested());
    assert_eq!(window.focus(), FocusTarget::Advice);
    assert!(!window.penalty_selection_all());
    assert_eq!(window.validation_message(), None);
}

#[test]
fn accepted_copy_back_updates_penalty_then_preserves_advice_lines() {
    let mut target = record();
    let mut window = Window::new(2, &target);
    drop(window.update(Message::PenaltyChanged("80".to_owned())));
    window.advice = text_editor::Content::with_text("Updated\nAdvice");
    window.request_accept();
    assert_eq!(window.query_close(), Ok(CloseQueryOutcome::Allowed));

    assert_eq!(window.copy_accepted_fields(&mut target), Ok(()));
    assert_eq!(target.penalty, 80);
    assert_eq!(target.lines, ["Updated", "Advice"]);
}

#[test]
fn malformed_copy_back_leaves_the_record_unchanged() {
    let original = record();
    let mut target = original.clone();
    let mut window = Window::new(1, &target);
    drop(window.update(Message::PenaltyChanged("bad".to_owned())));
    window.advice = text_editor::Content::with_text("Changed");

    assert_eq!(
        window.copy_accepted_fields(&mut target),
        Err(PenaltyParseError)
    );
    assert_eq!(target, original);
}
