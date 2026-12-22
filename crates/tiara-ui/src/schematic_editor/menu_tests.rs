use super::{
    OpenMenu, ROOT_SPACING, drawn, dropdown_layout, is_an_instrument, root_offset, root_width,
    submenu_offset,
};
use crate::schematic_editor::command_state::EditorState;
use crate::schematic_editor::menu_tree::{MAIN_MENU, MenuEntry};
use crate::shared::theme::CustomThemeFile;
use tiara_core::editor_settings::EditorSettings;

fn empty() -> EditorState {
    EditorState::default()
}

fn menu(caption: &str) -> &'static MenuEntry {
    MAIN_MENU
        .iter()
        .find(|entry| entry.caption == caption)
        .unwrap_or_else(|| panic!("the bar has no {caption} menu"))
}

fn every_dropdown(entries: &'static [MenuEntry], into: &mut Vec<&'static [MenuEntry]>) {
    for entry in entries {
        let children = super::command_state::children_of(entry);
        if !children.is_empty() {
            into.push(children);
            every_dropdown(children, into);
        }
    }
}

#[test]
fn no_dropdown_starts_or_ends_with_a_line() {
    let mut dropdowns = Vec::new();
    every_dropdown(MAIN_MENU, &mut dropdowns);
    assert!(!dropdowns.is_empty());

    for entries in dropdowns {
        let shown = drawn(entries, empty());
        if let Some(first) = shown.first() {
            assert!(!first.is_separator(), "a dropdown starts with a line");
        }
        if let Some(last) = shown.last() {
            assert!(!last.is_separator(), "a dropdown ends with a line");
        }
    }
}

#[test]
fn no_dropdown_draws_two_lines_together() {
    let mut dropdowns = Vec::new();
    every_dropdown(MAIN_MENU, &mut dropdowns);

    for entries in dropdowns {
        let shown = drawn(entries, empty());
        for pair in shown.windows(2) {
            assert!(
                !(pair[0].is_separator() && pair[1].is_separator()),
                "two lines together"
            );
        }
    }
}

#[test]
fn hiding_an_entry_takes_the_line_that_followed_it_too() {
    // Help holds `-`, `Check for Updates...`, `-`, `Getting Started`, both
    // of them hidden. The original draws one line there, not two.
    let help = drawn(super::command_state::children_of(menu("Help")), empty());
    let captions: Vec<&str> = help.iter().map(|entry| entry.caption).collect();

    assert_eq!(
        captions,
        [
            "Contents",
            "Component Help",
            "-",
            "DesignSoft on the Web",
            "-",
            "About",
        ]
    );
}

#[test]
fn the_language_submenu_is_the_one_the_original_builds() {
    let view = drawn(super::command_state::children_of(menu("View")), empty());
    let language = view
        .iter()
        .find(|entry| entry.name == "mnLanguage")
        .expect("View should offer Language");

    let offered: Vec<&str> = super::command_state::children_of(language)
        .iter()
        .map(|entry| entry.caption)
        .collect();

    assert_eq!(offered.len(), 10);
    assert_eq!(offered.first(), Some(&"English"));
    assert!(
        !offered.contains(&"Other"),
        "the resource's placeholder should not be drawn"
    );
}

#[test]
fn an_instrument_is_recognised_by_the_choice_it_offers() {
    let measurement = menu("T&M");
    let oscilloscope = super::command_state::children_of(measurement)
        .iter()
        .find(|entry| entry.caption == "Oscilloscope")
        .expect("T&M should offer the Oscilloscope");

    assert!(is_an_instrument(oscilloscope));
    assert!(!is_an_instrument(measurement));
}

#[test]
fn each_dropdown_uses_the_exact_widths_assigned_to_earlier_roots() {
    let state = empty();
    let roots = super::roots(state);
    let tools = roots
        .iter()
        .position(|entry| entry.caption == "Tools")
        .expect("Tools root");
    let preceding_width = roots[..tools]
        .iter()
        .map(|entry| root_width(entry))
        .sum::<f32>();
    let root_count = f32::from(u16::try_from(tools).unwrap());
    let expected = root_count.mul_add(ROOT_SPACING, preceding_width);

    assert!((root_offset(tools, state) - expected).abs() < f32::EPSILON);
}

#[test]
fn a_submenu_is_offset_to_the_row_that_opened_it() {
    let help = super::command_state::children_of(menu("Help"));
    let offset = submenu_offset(help, "mnDesignSoftontheWeb", empty());

    assert!(offset > 0.0);
}

#[test]
fn a_right_edge_submenu_opens_towards_the_available_space() {
    let narrow = dropdown_layout(400.0, 720.0, true);
    assert!(narrow.submenu_before);
    assert!((narrow.left - 100.0).abs() < f32::EPSILON);

    let wide = dropdown_layout(400.0, 1_200.0, true);
    assert!(!wide.submenu_before);
    assert!((wide.left - 400.0).abs() < f32::EPSILON);
}

#[test]
fn submenu_ownership_keeps_the_parent_path() {
    let state = empty();
    let help_root = super::roots(state)
        .iter()
        .position(|entry| entry.caption == "Help")
        .expect("Help root");
    let mut open = OpenMenu::opening(help_root);

    open.open_entry("mnDesignSoftontheWeb", state);

    assert_eq!(open.path[0], Some("mnDesignSoftontheWeb"));
    assert!(open.close_deepest());
    assert_eq!(open.path, [None; 4]);
}

#[test]
fn menu_rendering_builds_commands_separators_and_both_submenu_directions() {
    let state = empty();
    let tokens = CustomThemeFile::default().tokens;
    let settings = EditorSettings::default();

    for root in super::roots(state) {
        let children = super::command_state::children_of(root);
        drop(super::panel(
            children,
            tokens,
            state,
            &settings,
            super::MENU_WIDTH,
            &[None; 4],
            false,
        ));
    }

    let view_children = super::command_state::children_of(menu("View"));
    let path = [Some("mnLanguage"), None, None, None];
    drop(super::panel(
        view_children,
        tokens,
        state,
        &settings,
        super::MENU_WIDTH,
        &path,
        false,
    ));
    drop(super::panel(
        view_children,
        tokens,
        state,
        &settings,
        super::MENU_WIDTH,
        &path,
        true,
    ));
}
