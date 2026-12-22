use iced::Task;

use super::{
    DeviceRowDrawPlan, DrawBounds, ImportDevice, Message, SearchTextTone, State, WindowConstraints,
};

fn device(label: &str, preview_key: Option<&str>) -> ImportDevice {
    ImportDevice {
        label: label.to_owned(),
        preview_key: preview_key.map(str::to_owned),
    }
}

fn discard(task: Task<Message>) {
    drop(task);
}

#[test]
fn create_fixes_width_and_scales_minimum_height() {
    let mut state = State::new(Vec::new(), " ");

    discard(state.update(Message::Created {
        width: 320,
        minimum_height: 200,
        current_ppi: 144,
    }));

    assert_eq!(
        state.constraints(),
        WindowConstraints {
            min_width: 320,
            min_height: 300,
            max_width: Some(320),
            max_height: None,
        }
    );
}

#[test]
fn create_saturates_an_overflowing_scaled_height() {
    let mut state = State::new(Vec::new(), " ");

    state.on_create(640, u32::MAX, u32::MAX);

    assert_eq!(state.constraints().min_height, u32::MAX);
}

#[test]
fn row_draw_plan_fills_background_draws_text_and_offsets_preview() {
    let state = State::new(vec![device("Amplifier", Some("device:amplifier"))], " ");
    let bounds = DrawBounds {
        left: 8,
        top: 20,
        right: 128,
        bottom: 68,
    };

    assert_eq!(
        state.device_row_draw_plan(0, bounds, -12),
        Some(DeviceRowDrawPlan {
            fill_background: true,
            text: "Amplifier".to_owned(),
            text_origin: (10, 20),
            preview_bounds: DrawBounds { top: 32, ..bounds },
            preview_key: Some("device:amplifier".to_owned()),
        })
    );
}

#[test]
fn row_draw_plan_returns_none_for_an_unknown_index() {
    let state = State::new(vec![device("Amplifier", None)], " ");

    assert_eq!(
        state.device_row_draw_plan(1, DrawBounds::default(), -12),
        None
    );
}

#[test]
fn search_change_selects_a_case_insensitive_prefix() {
    let mut state = State::new(
        vec![device("Amplifier", None), device("NPN Transistor", None)],
        " ",
    );

    discard(state.update(Message::SearchChanged {
        text: "npn".to_owned(),
        control_ready: true,
    }));

    assert_eq!(state.selected_index(), Some(1));
}

#[test]
fn search_change_uses_injected_prefix_then_defaults_to_first_device() {
    let mut state = State::new(vec![device("Visible", None), device("@Hidden", None)], "@");

    state.on_search_changed("hid", true);
    assert_eq!(state.selected_index(), Some(1));

    state.on_search_changed("missing", true);
    assert_eq!(state.selected_index(), Some(0));
}

#[test]
fn search_change_is_a_no_op_when_control_is_not_ready_or_text_is_empty() {
    let mut state = State::new(
        vec![device("Amplifier", None), device("NPN Transistor", None)],
        " ",
    );
    state.on_search_changed("npn", true);

    state.on_search_changed("amp", false);
    state.on_search_changed("", true);

    assert_eq!(state.selected_index(), Some(1));
}

#[test]
fn search_enter_restores_normal_tone_and_clears_placeholder() {
    let mut state = State::new(Vec::new(), " ");

    discard(state.update(Message::SearchEntered));

    assert_eq!(state.search_text(), "");
    assert_eq!(state.search_text_tone(), SearchTextTone::WindowText);
}

#[test]
fn search_exit_restores_placeholder_tone_and_text() {
    let mut state = State::new(Vec::new(), " ");
    state.on_search_entered();
    state.on_search_changed("amplifier", true);

    discard(state.update(Message::SearchExited));

    assert_eq!(state.search_text(), "Search");
    assert_eq!(state.search_text_tone(), SearchTextTone::Placeholder);
}
