use super::*;

fn window(required: bool, output: bool, option_count: usize) -> Window {
    Window::new(
        "",
        required,
        output,
        (0..option_count).map(|index| index.to_string()).collect(),
    )
}

#[test]
fn fun_017bfb90_allows_cancel_and_nonempty_identifier() {
    let mut cancelled = window(true, true, 1);
    drop(cancelled.update(Message::Cancel));
    assert_eq!(cancelled.close_query(), CloseQueryOutcome::Allowed);

    let mut named = window(true, true, 1);
    drop(named.update(Message::IdentifierChanged("BUS1".to_owned())));
    drop(named.update(Message::Accept));
    assert_eq!(named.close_query(), CloseQueryOutcome::Allowed);
}

#[test]
fn fun_017bfb90_allows_only_recovered_empty_identifier_exception() {
    let mut allowed = window(false, false, 0);
    drop(allowed.update(Message::Accept));
    assert_eq!(allowed.close_query(), CloseQueryOutcome::Allowed);

    for (required, output, option_count) in [(true, false, 0), (false, true, 0), (false, false, 1)]
    {
        let mut rejected = window(required, output, option_count);
        drop(rejected.update(Message::Accept));
        assert_eq!(rejected.close_query(), CloseQueryOutcome::Rejected);
    }
}

#[test]
fn fun_017bfc60_sets_help_context_on_create() {
    let mut window = window(false, false, 0);
    assert_eq!(window.help_context(), HELP_CONTEXT);

    window.help_context = 0;
    drop(window.update(Message::Created));

    assert_eq!(window.help_context(), HELP_CONTEXT);
}
