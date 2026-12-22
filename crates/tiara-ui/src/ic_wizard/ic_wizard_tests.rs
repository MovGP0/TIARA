use std::path::Path;

use iced::Task;
use tiara_core::ic_wizard::PowerGroup;

use super::{
    COLOR_DIALOG_CUSTOM_COLORS_SECTION, CustomColorEntry, Message, ModalResult,
    PinLabelColorChoice, PinLabelColorPort, PinLayoutMode, State,
};

#[derive(Debug, Default)]
struct ColorPort {
    loaded: Vec<CustomColorEntry>,
    choice: Option<PinLabelColorChoice>,
    choose_inputs: Vec<(u32, Vec<CustomColorEntry>)>,
    writes: Vec<(String, CustomColorEntry)>,
}

impl PinLabelColorPort for ColorPort {
    fn load_custom_colors(&mut self, section: &str) -> Result<Vec<CustomColorEntry>, String> {
        assert_eq!(section, COLOR_DIALOG_CUSTOM_COLORS_SECTION);
        Ok(self.loaded.clone())
    }

    fn choose_color(
        &mut self,
        current: u32,
        custom_colors: &[CustomColorEntry],
    ) -> Result<Option<PinLabelColorChoice>, String> {
        self.choose_inputs.push((current, custom_colors.to_vec()));
        Ok(self.choice.take())
    }

    fn write_custom_color(
        &mut self,
        section: &str,
        entry: &CustomColorEntry,
    ) -> Result<(), String> {
        self.writes.push((section.to_owned(), entry.clone()));
        Ok(())
    }
}

fn custom_color(name: &str, value: &str) -> CustomColorEntry {
    CustomColorEntry {
        name: name.to_owned(),
        value: value.to_owned(),
    }
}

fn power_group(name: &str) -> PowerGroup {
    if name == "VCC" {
        PowerGroup::First
    } else {
        PowerGroup::Second
    }
}

fn discard(task: Task<Message>) {
    drop(task);
}

#[test]
fn generic_mode_synchronizes_count_and_vendor_mode_retains_lists() {
    let mut state = State::new("Pin count must be even", power_group);
    discard(state.update(Message::IncreasePinCount));
    assert_eq!(state.pin_count(), 9);
    state
        .load_vendor_text(Path::new("pins.csv"), "1,A,INPUT\n")
        .expect("pin list");
    discard(state.update(Message::SelectMode(PinLayoutMode::Vendor)));
    assert_eq!(state.layout().input_group.len(), 1);
    discard(state.update(Message::SelectMode(PinLayoutMode::Generic)));
    assert_eq!(state.pin_count(), 9);
    assert_eq!(state.layout().input_group.len(), 1);
}

#[test]
fn create_builds_configuration_path_clears_pin_groups_and_selects_generic_mode() {
    let mut state = State::new("Pin count must be even", power_group);
    state
        .load_vendor_text(Path::new("pins.csv"), "1,A,INPUT\n2,VCC,POWER\n")
        .expect("pin list");
    discard(state.update(Message::SelectMode(PinLayoutMode::Vendor)));

    discard(state.update(Message::Created(Path::new("C:/Tina").to_path_buf())));

    assert_eq!(
        state.configuration_path(),
        Some(Path::new("C:/Tina/tina.ini"))
    );
    assert_eq!(state.mode(), PinLayoutMode::Generic);
    assert!(state.layout().input_group.is_empty());
    assert!(state.layout().output_group.is_empty());
    assert!(state.layout().first_power_group.is_empty());
    assert!(state.layout().second_power_group.is_empty());
}

#[test]
fn destroy_releases_configuration_and_all_four_pin_groups() {
    let mut state = State::new("Pin count must be even", power_group);
    discard(state.update(Message::Created(Path::new("C:/Tina").to_path_buf())));
    state
        .load_vendor_text(Path::new("pins.csv"), "1,A,INPUT\n2,VCC,POWER\n")
        .expect("pin list");

    discard(state.update(Message::Destroyed));

    assert_eq!(state.configuration_path(), None);
    assert!(state.layout().input_group.is_empty());
    assert!(state.layout().output_group.is_empty());
    assert!(state.layout().first_power_group.is_empty());
    assert!(state.layout().second_power_group.is_empty());
}

#[test]
fn failed_ok_close_is_vetoed_and_retry_clears_first_error() {
    let mut state = State::new("Pin count must be even", power_group);
    discard(state.update(Message::PinCountChanged("5".to_owned())));
    discard(state.update(Message::Ok));
    assert_eq!(state.modal_result(), ModalResult::Ok);
    assert_eq!(state.validation_error(), Some("Pin count must be even"));
    assert!(!state.query_close());
    state.report_validation_error("second".to_owned());
    assert_eq!(state.validation_error(), Some("Pin count must be even"));
    discard(state.update(Message::PinCountChanged("6".to_owned())));
    discard(state.update(Message::Ok));
    assert_eq!(state.validation_error(), None);
    assert!(state.query_close());
}

#[test]
fn pin_number_error_routes_editor_text_to_the_first_error_latch() {
    let mut state = State::new("Pin count must be even", power_group);

    discard(state.update(Message::PinNumberError(
        "Pin count is outside the allowed range".to_owned(),
    )));
    discard(state.update(Message::PinNumberError(
        "A later error must not replace it".to_owned(),
    )));

    assert_eq!(
        state.validation_error(),
        Some("Pin count is outside the allowed range")
    );
}

#[test]
fn pin_label_color_loads_dialog_entries_applies_choice_and_persists_all_entries() {
    let loaded = vec![custom_color("ColorA", "255")];
    let accepted = vec![
        custom_color("ColorA", "65280"),
        custom_color("ColorB", "16711680"),
    ];
    let mut port = ColorPort {
        loaded: loaded.clone(),
        choice: Some(PinLabelColorChoice {
            color: 0x0000_ff00,
            custom_colors: accepted.clone(),
        }),
        ..ColorPort::default()
    };
    let mut state = State::new("Pin count must be even", power_group);

    assert_eq!(state.select_pin_label_color(&mut port), Ok(true));

    assert_eq!(state.pin_label_color(), 0x0000_ff00);
    assert_eq!(port.choose_inputs, vec![(0, loaded)]);
    assert_eq!(
        port.writes,
        accepted
            .into_iter()
            .map(|entry| (COLOR_DIALOG_CUSTOM_COLORS_SECTION.to_owned(), entry))
            .collect::<Vec<_>>()
    );
}

#[test]
fn canceled_pin_label_color_dialog_preserves_color_and_configuration() {
    let mut port = ColorPort {
        loaded: vec![custom_color("ColorA", "255")],
        choice: None,
        ..ColorPort::default()
    };
    let mut state = State::new("Pin count must be even", power_group);

    assert_eq!(state.select_pin_label_color(&mut port), Ok(false));

    assert_eq!(state.pin_label_color(), 0);
    assert!(port.writes.is_empty());
}

#[test]
fn vendor_mode_bypasses_even_count_validation() {
    let mut state = State::new("Pin count must be even", power_group);
    discard(state.update(Message::PinCountChanged("5".to_owned())));
    discard(state.update(Message::SelectMode(PinLayoutMode::Vendor)));
    discard(state.update(Message::Ok));
    assert!(state.query_close());
}

#[test]
fn canceled_selection_preserves_path_button_and_lists() {
    let mut state = State::new("Pin count must be even", power_group);
    state
        .load_vendor_text(Path::new("vendor/pins.csv"), "1,A,INPUT\n")
        .expect("pin list");
    let button_text = state.load_button_text().to_owned();
    discard(state.update(Message::PinListChosen(None)));
    assert_eq!(state.load_button_text(), button_text);
    assert_eq!(state.layout().input_group.len(), 1);
}

#[test]
fn successful_load_appends_and_retains_full_path() {
    let mut state = State::new("Pin count must be even", power_group);
    let path = Path::new("a/very/long/vendor/path/pins.csv");
    state
        .load_vendor_text(path, "1,A,INPUT\n2,VCC,POWER\n")
        .expect("first pin list");
    state
        .load_vendor_text(path, "3,B,OUTPUT\n")
        .expect("second pin list");
    assert_eq!(state.layout().input_group.len(), 1);
    assert_eq!(state.layout().output_group.len(), 1);
    assert_eq!(state.layout().first_power_group.len(), 1);
    assert_eq!(state.full_pin_list_path(), Some(path));
}

#[test]
fn update_routes_count_picker_read_error_and_cancel_messages() {
    let mut state = State::new("Pin count must be even", power_group);

    discard(state.update(Message::PinCountChanged("not a number".to_owned())));
    assert_eq!(state.pin_count(), 8);
    discard(state.update(Message::DecreasePinCount));
    assert_eq!(state.pin_count(), 7);
    discard(state.update(Message::IncreasePinCount));
    assert_eq!(state.pin_count(), 8);

    discard(state.update(Message::ChoosePinList));
    discard(state.update(Message::SelectMode(PinLayoutMode::Vendor)));
    discard(state.update(Message::ChoosePinList));
    discard(state.update(Message::PinListChosen(Some(
        Path::new("vendor/pins.csv").to_path_buf(),
    ))));

    discard(state.update(Message::PinListRead {
        path: Path::new("vendor/missing.csv").to_path_buf(),
        contents: Err("Cannot read pin list".to_owned()),
    }));
    assert_eq!(state.load_error.as_deref(), Some("Cannot read pin list"));

    discard(state.update(Message::PinListRead {
        path: Path::new("vendor/pins.csv").to_path_buf(),
        contents: Ok("1,A,INPUT\n".to_owned()),
    }));
    assert_eq!(state.load_error, None);
    assert_eq!(
        state.full_pin_list_path(),
        Some(Path::new("vendor/pins.csv"))
    );

    discard(state.update(Message::Cancel));
    assert_eq!(state.modal_result(), ModalResult::Cancel);
}

#[test]
fn view_covers_generic_vendor_validation_and_load_error_states() {
    let mut state = State::new("Pin count must be even", power_group);
    drop(state.view());

    discard(state.update(Message::PinCountChanged("5".to_owned())));
    discard(state.update(Message::Ok));
    state.load_error = Some("Cannot read pin list".to_owned());
    drop(state.view());

    discard(state.update(Message::SelectMode(PinLayoutMode::Vendor)));
    drop(state.view());
}
