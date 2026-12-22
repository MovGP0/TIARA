use std::path::Path;

use super::{
    COLOR_DIALOG_CUSTOM_COLORS_SECTION, CellButton, CellDrawError, CellDrawPlan, CellStyle,
    CustomColorEntry, DrawBounds, HintOverlay, HintSize, HintWindowState, KeyPressResult, Message,
    ModalResult, PinCellSelectionError, PinColorChoice, PinColorError, PinColorPort,
    PinNameHintError, PinNameHintPort, PinPropertyOptions, SYSTEM_INFORMATION_BACKGROUND,
    ScreenPoint, State, WindowConstraints,
};
use iced::Task;

#[derive(Default)]
struct ColorPort {
    loaded: Vec<CustomColorEntry>,
    choice: Option<PinColorChoice>,
    choose_inputs: Vec<(u32, Vec<CustomColorEntry>)>,
    writes: Vec<(String, CustomColorEntry)>,
}

impl PinColorPort for ColorPort {
    fn load_custom_colors(&mut self, section: &str) -> Result<Vec<CustomColorEntry>, String> {
        assert_eq!(section, COLOR_DIALOG_CUSTOM_COLORS_SECTION);
        Ok(self.loaded.clone())
    }

    fn choose_color(
        &mut self,
        current: u32,
        custom_colors: &[CustomColorEntry],
    ) -> Result<Option<PinColorChoice>, String> {
        self.choose_inputs.push((current, custom_colors.to_vec()));
        Ok(self.choice.clone())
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

#[derive(Default)]
struct HintPort {
    measured: HintSize,
    inputs: Vec<(i32, String)>,
}

impl PinNameHintPort for HintPort {
    fn measure_hint(&mut self, maximum_width: i32, text: &str) -> Result<HintSize, String> {
        self.inputs.push((maximum_width, text.to_owned()));
        Ok(self.measured)
    }
}

fn discard(task: Task<Message>) {
    drop(task);
}

fn options() -> PinPropertyOptions {
    PinPropertyOptions {
        visibility: vec!["No".to_owned(), "Yes".to_owned()],
        font_sizes: vec!["8".to_owned(), "10".to_owned()],
        shapes: ["Normal", "Inverted", "Clock", "Inverted Clock", "Bus"]
            .map(str::to_owned)
            .to_vec(),
        lengths: vec!["Short".to_owned(), "Long".to_owned()],
        directions: vec!["East".to_owned(), "West".to_owned()],
        electrical_types: vec!["Input".to_owned(), "Output".to_owned()],
        name_syntax_hint: "Pin-name syntax".to_owned(),
    }
}

#[test]
fn create_builds_constraints_services_and_eight_typed_columns() {
    let mut state = State::new(2, 2);

    discard(state.update(Message::Created {
        application_directory: Path::new("C:/Tina").to_path_buf(),
        width: 665,
        height: 355,
        options: options(),
    }));

    assert_eq!(
        state.constraints(),
        WindowConstraints {
            min_width: 0,
            min_height: 355,
            max_width: Some(665),
            max_height: None,
        }
    );
    assert_eq!(
        state.configuration_path(),
        Some(Path::new("C:/Tina/tina.ini"))
    );
    assert!(state.color_dialog_ready());
    assert_eq!(state.hint_window_state(), HintWindowState::Hidden);
    assert_eq!(state.active_color(), None);
    assert_eq!(state.columns().len(), 8);
    assert_eq!(state.columns()[0].title, "Name");
    assert_eq!(state.columns()[0].button, CellButton::None);
    assert!(!state.columns()[0].button_enabled);
    assert_eq!(state.columns()[1].title, "Show");
    assert_eq!(state.columns()[1].button, CellButton::DropDown);
    assert_eq!(state.columns()[1].choices, ["No", "Yes"]);
    assert_eq!(state.columns()[7].title, "Color");
    assert_eq!(state.columns()[7].button, CellButton::Ellipsis);
    assert!(state.columns().iter().all(|column| column.header_centered));
    assert!(state.columns().iter().all(|column| column.header_bold));
    assert_eq!(state.cell(7, 1), Some(""));
}

#[test]
fn show_restores_name_caption_and_is_safe_before_creation() {
    let mut state = State::new(1, 8);
    discard(state.update(Message::Shown));
    assert!(state.columns().is_empty());

    state.on_create(Path::new("C:/Tina"), 665, 355, options());
    state.columns[0].title = "Changed".to_owned();

    discard(state.update(Message::Shown));

    assert_eq!(state.columns()[0].title, "Name");
}

#[test]
fn deactivate_releases_the_hint_window_but_keeps_other_state() {
    let mut state = State::new(2, 8);
    state.on_create(Path::new("C:/Tina"), 665, 355, options());
    state.begin_edit(Some(0), Some(1), "PIN_A", true);

    discard(state.update(Message::Deactivated));

    assert!(state.edit_session().active_editor().is_some());
    assert!(state.edit_session().edit_mode());
    assert_eq!(state.hint_window_state(), HintWindowState::Unavailable);
    assert!(state.color_dialog_ready());
    assert_eq!(
        state.configuration_path(),
        Some(Path::new("C:/Tina/tina.ini"))
    );
}

#[test]
fn destroy_releases_row_colors_and_configuration_only() {
    let mut state = State::new(2, 8);
    state.on_create(Path::new("C:/Tina"), 665, 355, options());
    state.set_row_colors(vec![0x0012_3456]);

    discard(state.update(Message::Destroyed));

    assert_eq!(state.configuration_path(), None);
    assert_eq!(
        state.cell_draw_plan(7, 1, DrawBounds::default(), CellStyle::default()),
        Err(CellDrawError::MissingRowColor { row: 1 })
    );
    assert!(state.color_dialog_ready());
    assert_eq!(state.hint_window_state(), HintWindowState::Hidden);
    assert_eq!(state.columns().len(), 8);
}

#[test]
fn grid_key_down_hides_the_hint_and_preserves_the_pending_editor() {
    let mut state = State::new(2, 8);
    state.on_create(Path::new("C:/Tina"), 665, 355, options());
    state.begin_edit(Some(0), Some(1), "PIN_A", true);
    state.hint_window = HintWindowState::Visible;

    discard(state.update(Message::GridKeyDown));

    assert_eq!(state.hint_window_state(), HintWindowState::Hidden);
    assert!(state.edit_session().edit_mode());
    assert_eq!(
        state
            .edit_session()
            .active_editor()
            .map(|editor| editor.text.as_str()),
        Some("PIN_A")
    );
}

#[test]
fn name_trigger_key_shows_a_centered_hint_below_the_selected_cell() {
    let mut state = State::new(2, 8);
    state.on_create(Path::new("C:/Tina"), 665, 355, options());
    let mut port = HintPort {
        measured: HintSize {
            width: 80,
            height: 24,
        },
        ..HintPort::default()
    };
    let expected = HintOverlay {
        text: "Pin-name syntax".to_owned(),
        bounds: DrawBounds {
            left: 140,
            top: 260,
            right: 220,
            bottom: 284,
        },
        background_color: SYSTEM_INFORMATION_BACKGROUND,
    };

    assert_eq!(
        state.on_grid_key_press(
            ':',
            0,
            DrawBounds {
                left: 20,
                top: 100,
                right: 120,
                bottom: 150,
            },
            ScreenPoint { x: 110, y: 100 },
            1920,
            &mut port,
        ),
        Ok(KeyPressResult {
            remaining_key: None,
            overlay: Some(expected.clone()),
        })
    );
    assert_eq!(port.inputs, vec![(1920, "Pin-name syntax".to_owned())]);
    assert_eq!(state.hint_window_state(), HintWindowState::Visible);
    assert_eq!(state.active_hint(), Some(&expected));
}

#[test]
fn non_trigger_keys_and_non_name_columns_are_unchanged() {
    let mut state = State::new(2, 8);
    state.on_create(Path::new("C:/Tina"), 665, 355, options());
    let mut port = HintPort::default();

    for (key, column) in [('A', 0), ('*', 1)] {
        assert_eq!(
            state.on_grid_key_press(
                key,
                column,
                DrawBounds::default(),
                ScreenPoint::default(),
                1920,
                &mut port,
            ),
            Ok(KeyPressResult {
                remaining_key: Some(key),
                overlay: None,
            })
        );
    }
    assert!(port.inputs.is_empty());
    assert_eq!(state.hint_window_state(), HintWindowState::Hidden);
    state.on_deactivate();
    assert_eq!(
        state.on_grid_key_press(
            ',',
            0,
            DrawBounds::default(),
            ScreenPoint::default(),
            1920,
            &mut port,
        ),
        Err(PinNameHintError::Unavailable)
    );
}

#[test]
fn selecting_color_and_regular_cells_switches_the_editor_color() {
    let mut state = State::new(3, 8);
    state.set_row_colors(vec![0x0012_3456, 0x0065_4321]);

    assert_eq!(state.on_select_cell(7, 2, 0x00ab_cdef), Ok(0x0065_4321));
    assert_eq!(state.default_editor_color(), Some(0x00ab_cdef));
    assert_eq!(state.editor_color(), Some(0x0065_4321));
    assert_eq!(state.selected_cell(), Some((7, 2)));

    assert_eq!(state.on_select_cell(3, 1, 0x0000_0000), Ok(0x00ab_cdef));
    assert_eq!(state.editor_color(), Some(0x00ab_cdef));
    assert_eq!(state.selected_cell(), Some((3, 1)));
}

#[test]
fn invalid_color_row_preserves_the_prior_selection_and_applied_color() {
    let mut state = State::new(2, 8);
    state.set_row_colors(vec![0x0012_3456]);
    assert_eq!(state.on_select_cell(2, 1, 0x00ab_cdef), Ok(0x00ab_cdef));

    assert_eq!(
        state.on_select_cell(7, 0, 0x0000_0000),
        Err(PinCellSelectionError { row: 0 })
    );
    assert_eq!(state.default_editor_color(), Some(0x00ab_cdef));
    assert_eq!(state.editor_color(), Some(0x00ab_cdef));
    assert_eq!(state.selected_cell(), Some((2, 1)));
}

#[test]
fn draw_skips_header_bolds_bus_name_and_overlays_color_cell() {
    let mut state = State::new(2, 8);
    state.on_create(Path::new("C:/Tina"), 665, 355, options());
    state.cells[1][0] = "DATA".to_owned();
    state.cells[1][3] = "Bus".to_owned();
    state.cells[1][7] = "ignored".to_owned();
    state.set_row_colors(vec![0x0012_3456]);
    let bounds = DrawBounds {
        left: 4,
        top: 20,
        right: 100,
        bottom: 40,
    };
    let style = CellStyle {
        text_color: 1,
        background_color: 2,
        bold: false,
        alignment: 0,
    };

    assert_eq!(state.cell_draw_plan(0, 0, bounds, style), Ok(None));
    assert_eq!(
        state.cell_draw_plan(0, 1, bounds, style),
        Ok(Some(CellDrawPlan {
            text: "DATA".to_owned(),
            bounds,
            horizontal_inset: 2,
            vertical_inset: 2,
            style: CellStyle {
                bold: true,
                ..style
            },
            overlay_color: None,
        }))
    );
    assert_eq!(
        state.cell_draw_plan(7, 1, bounds, style),
        Ok(Some(CellDrawPlan {
            text: "ignored".to_owned(),
            bounds,
            horizontal_inset: 2,
            vertical_inset: 2,
            style,
            overlay_color: Some(0x0012_3456),
        }))
    );
}

#[test]
fn color_draw_reports_a_missing_row_color() {
    let mut state = State::new(2, 8);
    state.on_create(Path::new("C:/Tina"), 665, 355, options());

    assert_eq!(
        state.cell_draw_plan(7, 1, DrawBounds::default(), CellStyle::default()),
        Err(CellDrawError::MissingRowColor { row: 1 })
    );
}

#[test]
fn row_color_selection_applies_choice_and_persists_all_custom_colors() {
    let loaded = vec![CustomColorEntry {
        name: "ColorA".to_owned(),
        value: "255".to_owned(),
    }];
    let accepted = vec![
        CustomColorEntry {
            name: "ColorA".to_owned(),
            value: "65280".to_owned(),
        },
        CustomColorEntry {
            name: "ColorB".to_owned(),
            value: "16711680".to_owned(),
        },
    ];
    let mut port = ColorPort {
        loaded: loaded.clone(),
        choice: Some(PinColorChoice {
            color: 0x0000_ff00,
            custom_colors: accepted.clone(),
        }),
        ..ColorPort::default()
    };
    let mut state = State::new(3, 8);
    state.set_row_colors(vec![0x0000_00ff, 0x00ff_0000]);

    assert_eq!(state.select_row_color(2, &mut port), Ok(true));

    assert_eq!(state.active_color(), Some(0x0000_ff00));
    assert!(state.grid_repaint_requested());
    assert_eq!(port.choose_inputs, vec![(0x00ff_0000, loaded)]);
    assert_eq!(
        state
            .cell_draw_plan(7, 2, DrawBounds::default(), CellStyle::default())
            .expect("color exists")
            .expect("data row")
            .overlay_color,
        Some(0x0000_ff00)
    );
    assert_eq!(
        port.writes,
        accepted
            .into_iter()
            .map(|entry| (COLOR_DIALOG_CUSTOM_COLORS_SECTION.to_owned(), entry))
            .collect::<Vec<_>>()
    );
}

#[test]
fn canceled_row_color_dialog_preserves_the_row_and_reports_missing_rows() {
    let mut port = ColorPort {
        loaded: vec![CustomColorEntry {
            name: "ColorA".to_owned(),
            value: "255".to_owned(),
        }],
        ..ColorPort::default()
    };
    let mut state = State::new(2, 8);
    state.set_row_colors(vec![0x0012_3456]);

    assert_eq!(state.select_row_color(1, &mut port), Ok(false));
    assert_eq!(state.active_color(), Some(0x0012_3456));
    assert!(!state.grid_repaint_requested());
    assert!(port.writes.is_empty());
    assert_eq!(
        state.select_row_color(0, &mut port),
        Err(PinColorError::MissingRowColor { row: 0 })
    );
}

#[test]
fn ok_commits_active_cell_before_modal_acceptance() {
    let mut state = State::new(2, 8);
    state.begin_edit(Some(0), Some(1), "PIN_A", true);
    state.click_ok().expect("valid cell");
    assert_eq!(state.cell(0, 1), Some("PIN_A"));
    assert_eq!(state.modal_result(), ModalResult::Ok);
    assert!(state.edit_session().active_editor().is_none());
    assert!(state.edit_session().repaint_requested());
}

#[test]
fn ok_without_active_editor_accepts_without_cell_change() {
    let mut state = State::new(1, 8);
    state.click_ok().expect("no active editor is valid");
    assert_eq!(state.modal_result(), ModalResult::Ok);
    assert_eq!(state.cell(0, 0), Some(""));
}

#[test]
fn invalid_coordinates_close_editor_without_a_write() {
    let mut state = State::new(1, 8);
    state.begin_edit(None, Some(0), "PIN_A", false);
    state.click_ok().expect("unpositioned editor closes");
    assert_eq!(state.modal_result(), ModalResult::Ok);
    assert_eq!(state.cell(0, 0), Some(""));
    assert!(state.edit_session().active_editor().is_none());
}

#[test]
fn setter_error_prevents_modal_acceptance_and_retains_editor() {
    let mut state = State::new(1, 8);
    state.begin_edit(Some(8), Some(0), "PIN_A", false);
    assert!(state.click_ok().is_err());
    assert_eq!(state.modal_result(), ModalResult::None);
    assert!(state.last_error().is_some());
    assert!(state.edit_session().active_editor().is_some());
    assert!(!state.edit_session().edit_mode());
}
