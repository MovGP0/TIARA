use iced::Task;

use super::{DrawBounds, Message, PinOrderRow, PinRowDrawPlan, State, WindowConstraints};

fn row(label: &str, boundary_flag: bool) -> PinOrderRow {
    PinOrderRow {
        label: label.to_owned(),
        boundary_flag,
    }
}

fn state() -> State {
    State::new(vec![
        row("A", false),
        row("B", false),
        row("C", true),
        row("D", true),
    ])
}

fn discard(task: Task<Message>) {
    drop(task);
}

#[test]
fn idle_disables_both_buttons_without_selection() {
    let mut state = state();

    discard(state.update(Message::Idle));

    assert!(!state.up_enabled());
    assert!(!state.down_enabled());
}

#[test]
fn idle_applies_list_edges_and_flag_boundary_in_both_directions() {
    let mut state = state();

    discard(state.update(Message::Selected(0)));
    assert!(!state.up_enabled());
    assert!(state.down_enabled());

    discard(state.update(Message::Selected(1)));
    assert!(state.up_enabled());
    assert!(!state.down_enabled());

    discard(state.update(Message::Selected(2)));
    assert!(!state.up_enabled());
    assert!(state.down_enabled());

    discard(state.update(Message::Selected(3)));
    assert!(state.up_enabled());
    assert!(!state.down_enabled());
}

#[test]
fn move_messages_reuse_ordered_list_and_refresh_availability() {
    let mut state = State::new(vec![row("A", false), row("B", false), row("C", false)]);
    discard(state.update(Message::Selected(1)));

    discard(state.update(Message::MoveUp));
    assert_eq!(state.selected(), Some(0));
    assert_eq!(state.pins()[0].label, "B");
    assert!(!state.up_enabled());
    assert!(state.down_enabled());
}

#[test]
fn draw_plan_fills_row_and_uses_flag_for_font_weight() {
    let state = state();
    let bounds = DrawBounds {
        left: 9,
        top: 24,
        right: 270,
        bottom: 40,
    };

    assert_eq!(
        state.row_draw_plan(0, bounds),
        Some(PinRowDrawPlan {
            fill_background: true,
            bold: false,
            text: "A".to_owned(),
            origin: (11, 24),
        })
    );
    assert_eq!(
        state.row_draw_plan(2, bounds),
        Some(PinRowDrawPlan {
            fill_background: true,
            bold: true,
            text: "C".to_owned(),
            origin: (11, 24),
        })
    );
}

#[test]
fn draw_plan_rejects_an_out_of_range_row() {
    assert_eq!(state().row_draw_plan(99, DrawBounds::default()), None);
}

#[test]
fn create_fixes_width_sets_minimum_height_and_scales_rows() {
    let mut state = state();

    discard(state.update(Message::Created {
        width: 320,
        height: 240,
        item_height: 17,
        current_ppi: 144,
    }));

    assert_eq!(
        state.constraints(),
        WindowConstraints {
            min_width: 320,
            min_height: 240,
            max_width: Some(320),
            max_height: None,
        }
    );
    assert_eq!(state.item_height(), 26);
}

#[test]
fn create_uses_saturating_dpi_scaling() {
    let mut state = state();

    state.on_create(u32::MAX, u32::MAX, u32::MAX, u32::MAX);

    assert_eq!(state.item_height(), u32::MAX);
}
