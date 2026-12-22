use super::*;

#[derive(Debug, Default)]
struct Document(Vec<ActionElement>);

impl Document {
    fn with(elements: &[(&str, &str)]) -> Self {
        Self(
            elements
                .iter()
                .map(|(mode, action)| ActionElement {
                    mode: (*mode).to_owned(),
                    action: (*action).to_owned(),
                })
                .collect(),
        )
    }
}

impl ActionDocument for Document {
    fn action_elements(&self) -> Vec<ActionElement> {
        self.0.clone()
    }
}

fn names() -> ModeNames<'static> {
    ModeNames(["read", "write", "run"])
}

#[test]
fn a_document_with_nothing_in_it_raises_no_flag() {
    assert_eq!(
        read_action_modes(&Document::default(), &names()),
        [false; MODE_FLAG_COUNT]
    );
}

#[test]
fn each_mode_raises_its_own_flag() {
    for (index, name) in names().0.into_iter().enumerate() {
        let document = Document::with(&[(name, "anything")]);
        let mut expected = [false; MODE_FLAG_COUNT];
        expected[index] = true;

        assert_eq!(read_action_modes(&document, &names()), expected, "{name}");
    }
}

#[test]
fn a_mode_none_of_the_three_names_raises_nothing() {
    let document = Document::with(&[("delete", "anything")]);

    assert_eq!(
        read_action_modes(&document, &names()),
        [false; MODE_FLAG_COUNT]
    );
}

#[test]
fn modes_are_matched_without_regard_to_case() {
    let document = Document::with(&[("READ", "a"), ("Write", "b")]);

    assert_eq!(read_action_modes(&document, &names()), [true, true, false]);
}

#[test]
fn flags_gather_across_the_whole_document() {
    let document = Document::with(&[("read", "a"), ("run", "b"), ("read", "c")]);

    assert_eq!(read_action_modes(&document, &names()), [true, false, true]);
}

#[test]
fn nothing_ever_lowers_a_flag_once_it_is_raised() {
    let document = Document::with(&[("read", "a"), ("delete", "b")]);

    assert_eq!(read_action_modes(&document, &names()), [true, false, false]);
}

#[test]
fn the_answer_cannot_say_which_action_had_the_mode() {
    // The two documents differ only in the attribute the reader discards.
    let first = Document::with(&[("read", "open")]);
    let second = Document::with(&[("read", "close")]);

    assert_eq!(
        read_action_modes(&first, &names()),
        read_action_modes(&second, &names())
    );
}

#[test]
fn one_element_raises_two_flags_when_two_names_are_spelled_alike() {
    let document = Document::with(&[("read", "a")]);
    let doubled = ModeNames(["read", "read", "run"]);

    assert_eq!(read_action_modes(&document, &doubled), [true, true, false]);
}

#[test]
fn an_empty_mode_matches_only_an_empty_name() {
    assert!(mode_matches("", ""));
    assert!(!mode_matches("", "read"));
    assert!(!mode_matches("read", ""));
}

#[test]
fn most_of_the_record_holding_the_flags_is_never_written() {
    let untouched = MODE_RECORD_SIZE - MODE_FLAG_COUNT;

    assert_eq!(untouched, 29);
}
