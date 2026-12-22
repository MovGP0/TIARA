use super::{HelpEventOutcome, Message, ModalResult, PartPickerHelp, State};

#[test]
fn update_routes_each_picker_message() {
    let mut state = State::new(vec!["Resistor".to_owned()]);
    state.update(Message::RowClicked(0));
    assert_eq!(state.selected_row(), 0);
    assert_eq!(state.modal_result(), ModalResult::Ok);

    state.update(Message::Created);
    assert_eq!(state.selected_row(), -1);
    state.update(Message::Cancel);
    assert_eq!(state.modal_result(), ModalResult::Cancel);
}

#[derive(Default)]
struct Help(Vec<String>);

impl PartPickerHelp for Help {
    fn dispatch_topic(&mut self, topic: &str) {
        self.0.push(topic.to_owned());
    }
}

#[test]
fn row_click_stores_index_and_accepts_dialog() {
    let mut state = State::new(vec!["Resistor".to_owned(), "Capacitor".to_owned()]);

    state.click_row(1);

    assert_eq!(state.selected_row(), 1);
    assert_eq!(state.modal_result(), ModalResult::Ok);
}

#[test]
fn missing_selection_is_stored_and_accepted_unchanged() {
    let mut state = State::new(Vec::new());

    state.click_row(-1);

    assert_eq!(state.selected_row(), -1);
    assert_eq!(state.modal_result(), ModalResult::Ok);
}

#[test]
fn create_clears_help_topic_and_restores_context_and_selection() {
    let mut state = State::new(vec!["Resistor".to_owned()]);
    state.set_help_topic("parts/help");
    state.click_row(0);

    state.on_create();

    assert_eq!(state.help_topic(), "");
    assert_eq!(state.help_context(), 1);
    assert_eq!(state.selected_row(), -1);
    assert_eq!(state.modal_result(), ModalResult::Ok);
}

#[test]
fn help_dispatches_nonempty_topic_and_suppresses_default_help() {
    let mut state = State::default();
    let mut help = Help::default();
    state.set_help_topic("Parts overview");

    let outcome = state.on_help(&mut help);

    assert_eq!(help.0, ["Parts overview"]);
    assert_eq!(
        outcome,
        HelpEventOutcome {
            handled: true,
            invoke_default_help: false,
        }
    );
}

#[test]
fn empty_help_topic_is_a_handled_no_op() {
    let state = State::default();
    let mut help = Help::default();

    let outcome = state.on_help(&mut help);

    assert!(help.0.is_empty());
    assert!(outcome.handled);
    assert!(!outcome.invoke_default_help);
}
