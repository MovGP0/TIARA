use iced::Task;

use super::{Message, State};

fn discard(task: Task<Message>) {
    drop(task);
}

#[test]
fn create_formats_start_and_current_year_with_injected_owner() {
    let mut state = State::new("Example Labs");

    discard(state.update(Message::Created { current_year: 2026 }));

    assert_eq!(state.copyright_text(), "Copyright 1997-2026 Example Labs");
}

#[test]
fn repeated_creation_replaces_the_previous_year() {
    let mut state = State::new("Example Labs");
    state.on_create(2025);

    state.on_create(2026);

    assert_eq!(state.copyright_text(), "Copyright 1997-2026 Example Labs");
}
