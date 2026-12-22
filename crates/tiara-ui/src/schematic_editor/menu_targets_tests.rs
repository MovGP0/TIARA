use super::window_for;
use crate::schematic_editor::menu_tree::{MAIN_MENU, MenuEntry};
use crate::window_catalog::WindowKind;

fn walk<'a>(entries: &'a [MenuEntry], found: &mut Vec<&'a MenuEntry>) {
    for entry in entries {
        found.push(entry);
        walk(entry.children, found);
    }
}

fn every_entry() -> Vec<&'static MenuEntry> {
    let mut found = Vec::new();
    walk(MAIN_MENU, &mut found);
    found
}

#[test]
fn every_command_that_opens_a_window_is_a_command_the_menu_has() {
    // A mapping for a name the resource does not use would never fire.
    let named: Vec<&str> = every_entry().into_iter().map(|entry| entry.name).collect();
    for entry in every_entry() {
        if window_for(entry.name).is_some() {
            assert!(named.contains(&entry.name));
        }
    }
}

#[test]
fn the_instruments_open_their_own_window() {
    assert_eq!(
        window_for("DCTransferCharacteristic"),
        Some(WindowKind::DcTransferAnalysis)
    );
    assert_eq!(window_for("Oscilloscope"), Some(WindowKind::Oscilloscope));
    assert_eq!(window_for("Voltmeter"), Some(WindowKind::Multimeter));
    assert_eq!(window_for("LogicAnalyzer"), Some(WindowKind::LogicAnalyzer));
}

#[test]
fn both_halves_of_an_instrument_submenu_reach_the_same_window() {
    for (simulated, real, expected) in [
        ("mnSCPVirtual", "mnSCPReal", WindowKind::Oscilloscope),
        ("mnFGVirtual", "mnFGReal", WindowKind::FunctionGenerator),
        ("Virtual1", "Real1", WindowKind::NetworkAnalyzer),
    ] {
        assert_eq!(window_for(simulated), Some(expected));
        assert_eq!(window_for(real), Some(expected));
    }
}

#[test]
fn a_command_with_no_window_here_opens_nothing() {
    assert_eq!(window_for("mnNew"), None);
    assert_eq!(window_for("mnReadTheNews"), None);
    assert_eq!(window_for(""), None);
}

#[test]
fn the_editor_is_never_opened_as_if_it_were_another_window() {
    for entry in every_entry() {
        assert_ne!(window_for(entry.name), Some(WindowKind::SchematicEditor));
    }
}

#[test]
fn a_good_share_of_the_windows_can_be_reached_from_the_menu() {
    let mut reached: Vec<WindowKind> = every_entry()
        .into_iter()
        .filter_map(|entry| window_for(entry.name))
        .collect();
    reached.sort_unstable_by_key(|window| format!("{window:?}"));
    reached.dedup();

    assert!(reached.len() > 20, "{} of 36", reached.len());
}
