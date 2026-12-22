use super::*;

#[derive(Debug)]
struct Dialog {
    message: String,
    message_left: Option<i32>,
    message_width: i32,
    minimum: i32,
    width: i32,
    captions: Vec<(DialogButton, String)>,
    button_widths: (i32, i32),
    lefts: Vec<(DialogButton, i32)>,
    result: i32,
    prepared: usize,
    finished: usize,
}

impl Default for Dialog {
    fn default() -> Self {
        Self {
            message: String::new(),
            message_left: None,
            message_width: 100,
            minimum: 200,
            width: 300,
            captions: Vec::new(),
            button_widths: (75, 75),
            lefts: Vec::new(),
            result: 1,
            prepared: 0,
            finished: 0,
        }
    }
}

impl MessageDialogHost for Dialog {
    fn prepare(&mut self) {
        self.prepared += 1;
    }

    fn set_message(&mut self, text: &str) {
        text.clone_into(&mut self.message);
    }

    fn set_message_left(&mut self, left: i32) {
        self.message_left = Some(left);
    }

    fn message_width(&self) -> i32 {
        self.message_width
    }

    fn set_message_width(&mut self, width: i32) {
        self.message_width = width;
    }

    fn minimum_message_width(&self) -> i32 {
        self.minimum
    }

    fn dialog_width(&self) -> i32 {
        self.width
    }

    fn set_dialog_width(&mut self, width: i32) {
        self.width = width;
    }

    fn set_button_caption(&mut self, button: DialogButton, text: &str) {
        self.captions.push((button, text.to_owned()));
    }

    fn button_width(&self, button: DialogButton) -> i32 {
        match button {
            DialogButton::First => self.button_widths.0,
            DialogButton::Second => self.button_widths.1,
        }
    }

    fn set_button_left(&mut self, button: DialogButton, left: i32) {
        self.lefts.push((button, left));
    }

    fn show_modal(&mut self) -> i32 {
        self.result
    }

    fn finish(&mut self) {
        self.finished += 1;
    }
}

#[test]
fn the_message_is_centred_by_counting_its_characters() {
    // 10 characters at six pixels each, in a dialog 300 wide.
    assert_eq!(centred_message_left(300, "0123456789"), 120);
}

#[test]
fn an_empty_message_sits_at_the_middle() {
    assert_eq!(centred_message_left(300, ""), 150);
}

#[test]
fn a_message_wider_than_the_dialog_starts_off_the_left_edge() {
    assert!(centred_message_left(20, "a long message indeed") < 0);
}

#[test]
fn saying_something_sets_it_and_then_places_it() {
    let mut dialog = Dialog::default();
    say(&mut dialog, "Ready");

    assert_eq!(dialog.message, "Ready");
    assert_eq!(
        dialog.message_left,
        Some(centred_message_left(300, "Ready"))
    );
}

#[test]
fn a_short_message_is_stretched_and_the_dialog_is_left_alone() {
    assert_eq!(fit_message(100, 200), WidthFit::WidenMessage(200));
}

#[test]
fn a_long_message_stretches_the_dialog_around_it() {
    assert_eq!(fit_message(400, 200), WidthFit::WidenDialog(420));
}

#[test]
fn a_message_exactly_at_the_minimum_stretches_the_dialog() {
    assert_eq!(fit_message(200, 200), WidthFit::WidenDialog(220));
}

#[test]
fn the_buttons_are_spread_through_what_is_left_of_the_dialog() {
    let (first, second) = button_positions(305, 75, 75);

    // 305 - 75 - 75 - 5 leaves 150, shared three ways.
    assert_eq!(first, 50);
    assert_eq!(second, 175);
}

#[test]
fn the_five_pixels_taken_off_leave_the_pair_left_of_centre() {
    let (first, _) = button_positions(300, 75, 75);
    let even = (300 - 75 - 75) / 3;

    assert!(first < even);
}

#[test]
fn halves_round_to_the_even_neighbour() {
    assert_eq!(round_half_to_even(0.5), 0);
    assert_eq!(round_half_to_even(1.5), 2);
    assert_eq!(round_half_to_even(2.5), 2);
    assert_eq!(round_half_to_even(-0.5), 0);
    assert_eq!(round_half_to_even(2.4), 2);
    assert_eq!(round_half_to_even(2.6), 3);
}

#[test]
fn the_reference_message_names_the_circuit_and_its_extension() {
    assert_eq!(
        no_reference_message("Filter"),
        "No reference selected: Filter.TSC"
    );
}

#[test]
fn only_the_cancel_result_counts_as_dismissed() {
    assert!(!answered(CANCEL_RESULT));
    for result in [0, 1, 3, 6] {
        assert!(answered(result), "{result}");
    }
}

#[test]
fn asking_lays_everything_out_before_it_shows_the_dialog() {
    let mut dialog = Dialog::default();

    assert!(ask_about_missing_reference(&mut dialog, "Filter"));
    assert_eq!(dialog.message, "No reference selected: Filter.TSC");
    assert_eq!(dialog.prepared, 1);
    assert_eq!(dialog.finished, 1);
    assert_eq!(dialog.lefts.len(), 2);
}

#[test]
fn the_buttons_are_spread_through_the_width_the_message_produced() {
    let mut dialog = Dialog {
        message_width: 500,
        ..Dialog::default()
    };
    ask_about_missing_reference(&mut dialog, "Filter");

    // The dialog grew to 520, and that is what the buttons were spread in.
    assert_eq!(dialog.width, 520);
    assert_eq!(dialog.lefts[0].1, button_positions(520, 75, 75).0);
}

#[test]
fn a_dismissed_dialog_is_not_an_answer() {
    let mut dialog = Dialog {
        result: CANCEL_RESULT,
        ..Dialog::default()
    };

    assert!(!ask_about_missing_reference(&mut dialog, "Filter"));
}

#[test]
fn only_a_selector_of_zero_names_the_first_button() {
    assert_eq!(DialogButton::from_selector(0), DialogButton::First);
    for selector in [1, 2, -1] {
        assert_eq!(
            DialogButton::from_selector(selector),
            DialogButton::Second,
            "{selector}"
        );
    }
}

#[test]
fn naming_a_button_puts_the_caption_on_the_one_chosen() {
    let mut dialog = Dialog::default();
    name_button(&mut dialog, 0, "Yes");
    name_button(&mut dialog, 1, "No");

    assert_eq!(
        dialog.captions,
        [
            (DialogButton::First, "Yes".to_owned()),
            (DialogButton::Second, "No".to_owned())
        ]
    );
}
