use super::*;

#[derive(Debug, Clone, PartialEq)]
enum Effect {
    SetLeft(f64),
    SetRight(f64),
    SetTop(f64),
    SetBottom(f64),
    Write {
        section: String,
        key: String,
        value: f64,
    },
    Propagate(NormalizedMargins),
}

#[derive(Debug, Default)]
struct Effects {
    calls: Vec<Effect>,
}

impl BorderMarginEffects for Effects {
    fn set_active_left_margin(&mut self, normalized: f64) {
        self.calls.push(Effect::SetLeft(normalized));
    }

    fn set_active_right_margin(&mut self, normalized: f64) {
        self.calls.push(Effect::SetRight(normalized));
    }

    fn set_active_top_margin(&mut self, normalized: f64) {
        self.calls.push(Effect::SetTop(normalized));
    }

    fn set_active_bottom_margin(&mut self, normalized: f64) {
        self.calls.push(Effect::SetBottom(normalized));
    }

    fn write_page_setup_value(&mut self, section: &str, key: &str, value: f64) {
        self.calls.push(Effect::Write {
            section: section.to_owned(),
            key: key.to_owned(),
            value,
        });
    }

    fn propagate_margins_and_redraw(&mut self, margins: NormalizedMargins) {
        self.calls.push(Effect::Propagate(margins));
    }
}

fn window(unit: LengthUnit, left_text: &str) -> BorderWindow {
    BorderWindow {
        visible: true,
        left_text: left_text.to_owned(),
        right_text: String::new(),
        top_text: String::new(),
        width_height_text: String::new(),
        margins: NormalizedMargins {
            left: 0.1,
            right: 0.9,
            top: 0.2,
            bottom: 0.8,
        },
        page_dimensions: PageDimensions {
            width_mm: 254.0,
            height_mm: 127.0,
        },
        unit,
        selected_unit: unit,
        unit_label_page: match unit {
            LengthUnit::Millimetres => UnitLabelPage::Millimetres,
            LengthUnit::Inches => UnitLabelPage::Inches,
        },
    }
}

fn assert_close(actual: f64, expected: f64) {
    let tolerance = f64::EPSILON * expected.abs().max(1.0);
    assert!((actual - expected).abs() <= tolerance);
}

fn control_value(text: &str) -> f64 {
    text.parse().unwrap()
}

#[test]
fn left_exit_commits_metric_normalized_margin_in_recovered_order() {
    let mut window = window(LengthUnit::Millimetres, "25.4");
    let mut effects = Effects::default();

    let task = window.update(Message::LeftExited, &mut effects).unwrap();
    let expected = 25.4 / 254.0;

    assert_close(window.margins.left, expected);
    assert_eq!(
        effects.calls,
        [
            Effect::SetLeft(expected),
            Effect::Write {
                section: PAGE_SETUP_SECTION.to_owned(),
                key: LEFT_MARGIN_KEY.to_owned(),
                value: expected,
            },
            Effect::Propagate(window.margins),
        ]
    );
    drop(task);
}

#[test]
fn left_exit_converts_page_width_to_inches() {
    let mut window = window(LengthUnit::Inches, "2.5");
    let mut effects = Effects::default();

    window.commit_left_margin(&mut effects).unwrap();

    assert_close(window.margins.left, 0.25);
    assert_eq!(effects.calls[0], Effect::SetLeft(0.25));
}

#[test]
fn changed_message_stages_text_without_model_effects() {
    let mut window = window(LengthUnit::Millimetres, "1");
    let original_margins = window.margins;
    let mut effects = Effects::default();

    let task = window
        .update(Message::LeftChanged("12.5".to_owned()), &mut effects)
        .unwrap();

    assert_eq!(window.left_text, "12.5");
    assert_eq!(window.margins, original_margins);
    assert!(effects.calls.is_empty());
    drop(task);
}

#[test]
fn remaining_changed_messages_stage_text_without_model_effects() {
    let mut window = window(LengthUnit::Millimetres, "1");
    let original_margins = window.margins;
    let mut effects = Effects::default();

    drop(
        window
            .update(Message::RightChanged("2".to_owned()), &mut effects)
            .unwrap(),
    );
    drop(
        window
            .update(Message::TopChanged("3".to_owned()), &mut effects)
            .unwrap(),
    );
    drop(
        window
            .update(Message::WidthHeightChanged("4".to_owned()), &mut effects)
            .unwrap(),
    );

    assert_eq!(window.right_text, "2");
    assert_eq!(window.top_text, "3");
    assert_eq!(window.width_height_text, "4");
    assert_eq!(window.margins, original_margins);
    assert!(effects.calls.is_empty());
}

#[test]
fn invalid_left_text_does_not_commit_or_redraw() {
    let mut window = window(LengthUnit::Millimetres, "not a number");
    let original_margins = window.margins;
    let mut effects = Effects::default();

    let result = window.commit_left_margin(&mut effects);

    assert_eq!(result, Err(MarginEditError::InvalidNumber));
    assert_eq!(window.margins, original_margins);
    assert!(effects.calls.is_empty());
}

#[test]
fn left_text_outside_generic_float_edit_range_is_rejected() {
    let mut window = window(LengthUnit::Millimetres, "1.0000001e50");
    let original_margins = window.margins;
    let mut effects = Effects::default();

    let result = window.commit_left_margin(&mut effects);

    assert_eq!(result, Err(MarginEditError::OutOfRange));
    assert_eq!(window.margins, original_margins);
    assert!(effects.calls.is_empty());
}

#[test]
fn right_exit_commits_distance_from_metric_page_edge() {
    let mut window = window(LengthUnit::Millimetres, "unused");
    window.right_text = "25.4".to_owned();
    let mut effects = Effects::default();

    let task = window.update(Message::RightExited, &mut effects).unwrap();
    let expected = 1.0 - 25.4 / 254.0;

    assert_close(window.margins.right, expected);
    assert_eq!(
        effects.calls,
        [
            Effect::SetRight(expected),
            Effect::Write {
                section: PAGE_SETUP_SECTION.to_owned(),
                key: RIGHT_MARGIN_KEY.to_owned(),
                value: expected,
            },
            Effect::Propagate(window.margins),
        ]
    );
    drop(task);
}

#[test]
fn right_exit_converts_page_width_to_inches() {
    let mut window = window(LengthUnit::Inches, "unused");
    window.right_text = "2.5".to_owned();
    let mut effects = Effects::default();

    window.commit_right_margin(&mut effects).unwrap();

    assert_close(window.margins.right, 0.75);
    assert_eq!(effects.calls[0], Effect::SetRight(0.75));
}

#[test]
fn top_exit_commits_metric_normalized_margin() {
    let mut window = window(LengthUnit::Millimetres, "unused");
    window.top_text = "25.4".to_owned();
    let mut effects = Effects::default();

    let task = window.update(Message::TopExited, &mut effects).unwrap();
    let expected = 25.4 / 127.0;

    assert_close(window.margins.top, expected);
    assert_eq!(
        effects.calls,
        [
            Effect::SetTop(expected),
            Effect::Write {
                section: PAGE_SETUP_SECTION.to_owned(),
                key: TOP_MARGIN_KEY.to_owned(),
                value: expected,
            },
            Effect::Propagate(window.margins),
        ]
    );
    drop(task);
}

#[test]
fn top_exit_converts_page_height_to_inches() {
    let mut window = window(LengthUnit::Inches, "unused");
    window.top_text = "1.25".to_owned();
    let mut effects = Effects::default();

    window.commit_top_margin(&mut effects).unwrap();

    assert_close(window.margins.top, 0.25);
    assert_eq!(effects.calls[0], Effect::SetTop(0.25));
}

#[test]
fn width_height_exit_derives_bottom_coordinate_and_updates_layout() {
    let mut window = window(LengthUnit::Inches, "unused");
    window.width_height_text = "2".to_owned();
    let mut effects = Effects::default();

    let task = window
        .update(Message::WidthHeightExited, &mut effects)
        .unwrap();
    let expected = ((0.9 - 0.1) * 254.0) / 2.0 / 127.0 + 0.2;

    assert_close(window.margins.bottom, expected);
    assert_eq!(
        effects.calls,
        [
            Effect::SetBottom(expected),
            Effect::Write {
                section: PAGE_SETUP_SECTION.to_owned(),
                key: BOTTOM_MARGIN_KEY.to_owned(),
                value: expected,
            },
            Effect::Propagate(window.margins),
        ]
    );
    drop(task);
}

#[test]
fn zero_width_height_ratio_preserves_recovered_unguarded_division() {
    let mut window = window(LengthUnit::Millimetres, "unused");
    window.width_height_text = "0".to_owned();
    let mut effects = Effects::default();

    window.commit_width_height_ratio(&mut effects).unwrap();

    assert!(window.margins.bottom.is_infinite());
    assert!(matches!(effects.calls[0], Effect::SetBottom(value) if value.is_infinite()));
    assert_eq!(effects.calls.len(), 3);
}

#[test]
fn close_request_hides_the_retained_modeless_window() {
    let mut window = window(LengthUnit::Millimetres, "staged");
    let original_margins = window.margins;
    let mut effects = Effects::default();

    assert_eq!(window.form_close_action(), WindowCloseAction::Hide);
    let task = window
        .update(Message::CloseRequested, &mut effects)
        .unwrap();

    assert!(!window.visible);
    assert_eq!(window.left_text, "staged");
    assert_eq!(window.margins, original_margins);
    assert!(effects.calls.is_empty());
    drop(task);
}

#[test]
fn refresh_populates_metric_controls_without_model_or_host_changes() {
    let mut window = window(LengthUnit::Millimetres, "staged");
    let original_margins = window.margins;
    let mut effects = Effects::default();

    let task = window
        .update(Message::RefreshFromModel, &mut effects)
        .unwrap();

    assert_close(control_value(&window.left_text), 25.4);
    assert_close(control_value(&window.right_text), 25.4);
    assert_close(control_value(&window.top_text), 25.4);
    assert_close(
        control_value(&window.width_height_text),
        (0.9 - 0.1) * 254.0 / ((0.8 - 0.2) * 127.0),
    );
    assert_eq!(window.margins, original_margins);
    assert!(effects.calls.is_empty());
    drop(task);
}

#[test]
fn refresh_converts_only_distance_controls_to_inches() {
    let mut window = window(LengthUnit::Inches, "staged");

    window.refresh_controls();

    assert_close(control_value(&window.left_text), 1.0);
    assert_close(control_value(&window.right_text), 1.0);
    assert_close(control_value(&window.top_text), 1.0);
    assert_close(
        control_value(&window.width_height_text),
        (0.9 - 0.1) * 254.0 / ((0.8 - 0.2) * 127.0),
    );
}

#[test]
fn exit_click_only_hides_the_persistent_window() {
    let mut window = window(LengthUnit::Millimetres, "staged");
    let original_margins = window.margins;
    let mut effects = Effects::default();

    let first_task = window.update(Message::ExitClicked, &mut effects).unwrap();
    let second_task = window.update(Message::ExitClicked, &mut effects).unwrap();

    assert!(!window.visible);
    assert_eq!(window.left_text, "staged");
    assert_eq!(window.margins, original_margins);
    assert!(effects.calls.is_empty());
    drop((first_task, second_task));
}

#[test]
fn left_spin_up_stages_one_unit_increment_without_committing() {
    let mut window = window(LengthUnit::Millimetres, "12.5");
    let original_margins = window.margins;
    let mut effects = Effects::default();

    let task = window
        .update(Message::LeftIncremented, &mut effects)
        .unwrap();

    assert_close(control_value(&window.left_text), 13.5);
    assert_eq!(window.margins, original_margins);
    assert!(effects.calls.is_empty());
    drop(task);
}

#[test]
fn left_spin_up_parse_error_preserves_staged_text() {
    let mut window = window(LengthUnit::Millimetres, "invalid");

    let result = window.increment_left_text();

    assert_eq!(result, Err(MarginEditError::InvalidNumber));
    assert_eq!(window.left_text, "invalid");
}

#[test]
fn left_spin_down_stages_one_unit_decrement_without_committing() {
    let mut window = window(LengthUnit::Millimetres, "12.5");
    let original_margins = window.margins;
    let mut effects = Effects::default();

    let task = window
        .update(Message::LeftDecremented, &mut effects)
        .unwrap();

    assert_close(control_value(&window.left_text), 11.5);
    assert_eq!(window.margins, original_margins);
    assert!(effects.calls.is_empty());
    drop(task);
}

#[test]
fn left_spin_down_parse_error_preserves_staged_text() {
    let mut window = window(LengthUnit::Millimetres, "invalid");

    let result = window.decrement_left_text();

    assert_eq!(result, Err(MarginEditError::InvalidNumber));
    assert_eq!(window.left_text, "invalid");
}

#[test]
fn right_spin_up_stages_recovered_reverse_decrement() {
    let mut window = window(LengthUnit::Millimetres, "unused");
    window.right_text = "12.5".to_owned();
    let original_margins = window.margins;
    let mut effects = Effects::default();

    let task = window.update(Message::RightSpinUp, &mut effects).unwrap();

    assert_close(control_value(&window.right_text), 11.5);
    assert_eq!(window.margins, original_margins);
    assert!(effects.calls.is_empty());
    drop(task);
}

#[test]
fn right_spin_up_parse_error_preserves_staged_text() {
    let mut window = window(LengthUnit::Millimetres, "unused");
    window.right_text = "invalid".to_owned();

    let result = window.decrement_right_text_on_spin_up();

    assert_eq!(result, Err(MarginEditError::InvalidNumber));
    assert_eq!(window.right_text, "invalid");
}

#[test]
fn right_spin_down_stages_recovered_reverse_increment() {
    let mut window = window(LengthUnit::Millimetres, "unused");
    window.right_text = "12.5".to_owned();
    let original_margins = window.margins;
    let mut effects = Effects::default();

    let task = window.update(Message::RightSpinDown, &mut effects).unwrap();

    assert_close(control_value(&window.right_text), 13.5);
    assert_eq!(window.margins, original_margins);
    assert!(effects.calls.is_empty());
    drop(task);
}

#[test]
fn right_spin_down_parse_error_preserves_staged_text() {
    let mut window = window(LengthUnit::Millimetres, "unused");
    window.right_text = "invalid".to_owned();

    let result = window.increment_right_text_on_spin_down();

    assert_eq!(result, Err(MarginEditError::InvalidNumber));
    assert_eq!(window.right_text, "invalid");
}

#[test]
fn top_spin_up_stages_recovered_screen_direction_decrement() {
    let mut window = window(LengthUnit::Millimetres, "unused");
    window.top_text = "12.5".to_owned();
    let original_margins = window.margins;
    let mut effects = Effects::default();

    let task = window.update(Message::TopSpinUp, &mut effects).unwrap();

    assert_close(control_value(&window.top_text), 11.5);
    assert_eq!(window.margins, original_margins);
    assert!(effects.calls.is_empty());
    drop(task);
}

#[test]
fn top_spin_up_parse_error_preserves_staged_text() {
    let mut window = window(LengthUnit::Millimetres, "unused");
    window.top_text = "invalid".to_owned();

    let result = window.decrement_top_text_on_spin_up();

    assert_eq!(result, Err(MarginEditError::InvalidNumber));
    assert_eq!(window.top_text, "invalid");
}

#[test]
fn top_spin_down_stages_recovered_screen_direction_increment() {
    let mut window = window(LengthUnit::Millimetres, "unused");
    window.top_text = "12.5".to_owned();
    let original_margins = window.margins;
    let mut effects = Effects::default();

    let task = window.update(Message::TopSpinDown, &mut effects).unwrap();

    assert_close(control_value(&window.top_text), 13.5);
    assert_eq!(window.margins, original_margins);
    assert!(effects.calls.is_empty());
    drop(task);
}

#[test]
fn top_spin_down_parse_error_preserves_staged_text() {
    let mut window = window(LengthUnit::Millimetres, "unused");
    window.top_text = "invalid".to_owned();

    let result = window.increment_top_text_on_spin_down();

    assert_eq!(result, Err(MarginEditError::InvalidNumber));
    assert_eq!(window.top_text, "invalid");
}

#[test]
fn width_height_spin_up_stages_one_tenth_decrement() {
    let mut window = window(LengthUnit::Millimetres, "unused");
    window.width_height_text = "2.5".to_owned();
    let original_margins = window.margins;
    let mut effects = Effects::default();

    let task = window
        .update(Message::WidthHeightSpinUp, &mut effects)
        .unwrap();

    assert_close(control_value(&window.width_height_text), 2.4);
    assert_eq!(window.margins, original_margins);
    assert!(effects.calls.is_empty());
    drop(task);
}

#[test]
fn width_height_spin_up_parse_error_preserves_staged_text() {
    let mut window = window(LengthUnit::Millimetres, "unused");
    window.width_height_text = "invalid".to_owned();

    let result = window.decrement_width_height_text_on_spin_up();

    assert_eq!(result, Err(MarginEditError::InvalidNumber));
    assert_eq!(window.width_height_text, "invalid");
}

#[test]
fn width_height_spin_down_stages_one_tenth_increment() {
    let mut window = window(LengthUnit::Millimetres, "unused");
    window.width_height_text = "2.5".to_owned();
    let original_margins = window.margins;
    let mut effects = Effects::default();

    let task = window
        .update(Message::WidthHeightSpinDown, &mut effects)
        .unwrap();

    assert_close(control_value(&window.width_height_text), 2.6);
    assert_eq!(window.margins, original_margins);
    assert!(effects.calls.is_empty());
    drop(task);
}

#[test]
fn width_height_spin_down_parse_error_preserves_staged_text() {
    let mut window = window(LengthUnit::Millimetres, "unused");
    window.width_height_text = "invalid".to_owned();

    let result = window.increment_width_height_text_on_spin_down();

    assert_eq!(result, Err(MarginEditError::InvalidNumber));
    assert_eq!(window.width_height_text, "invalid");
}

#[test]
fn form_create_selects_metric_unit_and_label_page_only() {
    let mut window = window(LengthUnit::Inches, "staged");
    let original_margins = window.margins;
    let original_text = window.left_text.clone();
    let mut effects = Effects::default();

    let task = window.update(Message::FormCreated, &mut effects).unwrap();

    assert_eq!(window.unit, LengthUnit::Inches);
    assert_eq!(window.selected_unit, LengthUnit::Millimetres);
    assert_eq!(window.unit_label_page, UnitLabelPage::Millimetres);
    assert_eq!(window.left_text, original_text);
    assert_eq!(window.margins, original_margins);
    assert!(effects.calls.is_empty());
    drop(task);
}

#[test]
fn unit_change_selects_label_page_but_uses_process_unit_for_refresh() {
    let mut window = window(LengthUnit::Millimetres, "staged");
    let original_margins = window.margins;
    let mut effects = Effects::default();

    let task = window
        .update(Message::UnitSelected(LengthUnit::Inches), &mut effects)
        .unwrap();

    assert_eq!(window.selected_unit, LengthUnit::Inches);
    assert_eq!(window.unit_label_page, UnitLabelPage::Inches);
    assert_eq!(window.unit, LengthUnit::Millimetres);
    assert_close(control_value(&window.left_text), 25.4);
    assert_eq!(window.margins, original_margins);
    assert!(effects.calls.is_empty());
    drop(task);
}

#[test]
fn metric_combo_item_uses_metric_labels_with_process_inch_values() {
    let mut window = window(LengthUnit::Inches, "staged");

    window.select_unit_and_refresh(LengthUnit::Millimetres);

    assert_eq!(window.selected_unit, LengthUnit::Millimetres);
    assert_eq!(window.unit_label_page, UnitLabelPage::Millimetres);
    assert_eq!(window.unit, LengthUnit::Inches);
    assert_close(control_value(&window.left_text), 1.0);
}

#[test]
fn form_show_uses_process_unit_without_changing_combo_selection() {
    let mut window = window(LengthUnit::Inches, "staged");
    window.selected_unit = LengthUnit::Millimetres;
    window.unit_label_page = UnitLabelPage::Millimetres;
    let original_margins = window.margins;
    let mut effects = Effects::default();

    let task = window.update(Message::FormShown, &mut effects).unwrap();

    assert_eq!(window.unit_label_page, UnitLabelPage::Inches);
    assert_eq!(window.selected_unit, LengthUnit::Millimetres);
    assert_close(control_value(&window.left_text), 1.0);
    assert_eq!(window.margins, original_margins);
    assert!(effects.calls.is_empty());
    drop(task);
}
