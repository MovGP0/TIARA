use super::{
    AXIS_CONFIGURATION_TOOL_STATE, AxisDialogLifecycleHost, AxisFontDialogAdapter, HELP_CONTEXT,
    Message, Window,
};
use tiara_core::equation_style::EquationFont;

struct FontDialog {
    selection: Option<EquationFont>,
    seed: Option<EquationFont>,
}

impl AxisFontDialogAdapter for FontDialog {
    fn select_font(&mut self, current: &EquationFont) -> Option<EquationFont> {
        self.seed = Some(current.clone());
        self.selection.clone()
    }
}

struct LifecycleHost {
    state: u8,
    changes: Vec<u8>,
}

impl AxisDialogLifecycleHost for LifecycleHost {
    fn tool_state(&mut self) -> u8 {
        self.state
    }

    fn set_tool_state(&mut self, state: u8) {
        self.state = state;
        self.changes.push(state);
    }
}

#[test]
fn update_routes_font_request_selection_and_cancel() {
    let mut window = Window::new(EquationFont::default(), 0, 1.0, 3);
    let _ = window.update(Message::RequestNumberFont);
    assert!(window.take_number_font_dialog_request().is_some());

    let selected = EquationFont {
        family: "Selected".to_owned(),
        ..EquationFont::default()
    };
    let _ = window.update(Message::NumberFontSelected(Some(selected.clone())));
    assert_eq!(window.staged_number_font(), &selected);
    let _ = window.update(Message::NumberFontSelected(None));
    assert_eq!(window.staged_number_font(), &selected);
}

#[test]
fn dfs_and_dfp_create_initialize_owned_fonts_help_and_temporary_tool_state() {
    let staged = EquationFont {
        family: "Staged before create".to_owned(),
        ..EquationFont::default()
    };
    let mut window = Window::new(staged, 0, 1.0, 3);
    let mut host = LifecycleHost {
        state: 4,
        changes: Vec::new(),
    };

    window.on_create(&mut host);

    assert_eq!(window.staged_axis_font(), &EquationFont::default());
    assert_eq!(window.staged_number_font(), &EquationFont::default());
    assert_eq!(window.help_context(), HELP_CONTEXT);
    assert_eq!(host.state, AXIS_CONFIGURATION_TOOL_STATE);
    assert_eq!(host.changes, [AXIS_CONFIGURATION_TOOL_STATE]);
}

#[test]
fn dfs_and_dfp_destroy_restore_the_tool_state_saved_during_creation() {
    let mut window = Window::new(EquationFont::default(), 0, 1.0, 3);
    let mut host = LifecycleHost {
        state: 4,
        changes: Vec::new(),
    };
    window.on_create(&mut host);

    window.on_destroy(&mut host);

    assert_eq!(host.state, 4);
    assert_eq!(host.changes, [AXIS_CONFIGURATION_TOOL_STATE, 4]);
}

#[test]
fn cancel_keeps_the_staged_font_summary_and_number_controls() {
    let font = EquationFont::default();
    let mut window = Window::new(font.clone(), 2, 1_000.0, 6);
    let initial_summary = window.number_font_summary().to_owned();
    let mut dialog = FontDialog {
        selection: None,
        seed: None,
    };

    window.choose_number_font(&mut dialog);

    assert_eq!(dialog.seed, Some(font.clone()));
    assert_eq!(window.staged_number_font(), &font);
    assert_eq!(window.number_font_summary(), initial_summary);
    assert_eq!(window.number_format_index(), 2);
    assert!((window.divide_by_factor() - 1_000.0).abs() < f64::EPSILON);
    assert_eq!(window.precision(), 6);
}

#[test]
fn acceptance_replaces_only_the_staged_number_font_and_summary() {
    let selected = EquationFont {
        family: "Source Sans 3".to_owned(),
        size_points: 14,
        bold: true,
        underline: true,
        ..EquationFont::default()
    };
    let mut window = Window::new(EquationFont::default(), 1, 10.0, 4);
    let mut dialog = FontDialog {
        selection: Some(selected.clone()),
        seed: None,
    };

    window.choose_number_font(&mut dialog);

    assert_eq!(window.staged_number_font(), &selected);
    assert_eq!(
        window.number_font_summary(),
        "Name: Source Sans 3, Size: 14, Style: Bold, UnderLine"
    );
    assert_eq!(window.number_format_index(), 1);
    assert!((window.divide_by_factor() - 10.0).abs() < f64::EPSILON);
    assert_eq!(window.precision(), 4);
}

#[test]
fn dfp_font_choice_reuses_the_offset_independent_staging_contract() {
    let selected = EquationFont {
        family: "DFP Number Font".to_owned(),
        size_points: 11,
        italic: true,
        ..EquationFont::default()
    };
    let mut window = Window::new(EquationFont::default(), 2, 100.0, 5);
    let mut dialog = FontDialog {
        selection: Some(selected.clone()),
        seed: None,
    };

    window.choose_number_font(&mut dialog);

    assert_eq!(window.staged_number_font(), &selected);
    assert_eq!(
        window.number_font_summary(),
        "Name: DFP Number Font, Size: 11, Style: Italic"
    );
    assert_eq!(window.number_format_index(), 2);
    assert!((window.divide_by_factor() - 100.0).abs() < f64::EPSILON);
    assert_eq!(window.precision(), 5);
}
