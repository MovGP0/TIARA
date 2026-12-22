use super::{MAIN_MENU, MenuEntry, find};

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
fn the_bar_lists_the_menus_the_resource_names() {
    let titles: Vec<&str> = MAIN_MENU.iter().map(|entry| entry.caption).collect();

    assert_eq!(
        titles,
        vec![
            "File",
            "Edit",
            "Insert",
            "View",
            "Analysis",
            "Interactive",
            "T&M",
            "Tools",
            "TI Utilities",
            "Help",
        ]
    );
}

#[test]
fn but_it_shows_only_the_nine_the_resource_leaves_visible() {
    // What the resource says, which is not the last word: the editor
    // settles what is drawn in `command_state::is_shown`.
    let shown: Vec<&str> = MAIN_MENU
        .iter()
        .filter(|entry| entry.visible)
        .map(|entry| entry.caption)
        .collect();

    assert_eq!(shown.len(), 9);
    assert!(!shown.contains(&"TI Utilities"));
}

#[test]
fn the_entries_the_resource_hides_are_marked_hidden() {
    for name in [
        "mnTIUtilities",
        "mnLanguage",
        "mn2DView",
        "mnStopInteractive",
    ] {
        let entry = find(name).unwrap_or_else(|| panic!("{name} is missing"));
        assert!(!entry.visible, "{name} should be hidden");
    }
}

#[test]
fn undo_and_redo_delegate_eligibility_to_the_active_document() {
    for name in ["mnUndo", "mnRedo"] {
        let entry = find(name).unwrap_or_else(|| panic!("{name} is missing"));
        assert!(entry.visible);
        assert!(entry.enabled, "{name} must allow the live document state");
    }
}

#[test]
fn every_menu_on_the_bar_opens_something() {
    for entry in MAIN_MENU {
        assert!(entry.opens_a_submenu(), "{} opens nothing", entry.caption);
    }
}

#[test]
fn no_caption_carries_a_drawn_arrow() {
    // The shell this replaces put a literal "  >" in the caption of the
    // entries that should have opened a submenu, and gave them no children.
    for entry in every_entry() {
        assert!(!entry.caption.contains('>'), "{}", entry.caption);
    }
}

#[test]
fn each_instrument_appears_once_under_test_and_measurement() {
    // The resource names each of them twice, as a submenu and as a plain
    // command, and the original shows one or the other.
    let test_and_measurement = MAIN_MENU
        .iter()
        .find(|entry| entry.caption == "T&M")
        .expect("a T&M menu");
    let mut captions: Vec<&str> = test_and_measurement
        .children
        .iter()
        .filter(|entry| !entry.is_separator())
        .map(|entry| entry.caption)
        .collect();
    let before = captions.len();
    captions.sort_unstable();
    captions.dedup();

    assert_eq!(
        captions.len(),
        before,
        "an instrument is still listed twice"
    );
}

#[test]
fn a_merged_instrument_keeps_its_handler_and_its_choices() {
    let scope = find("Oscilloscope").expect("the Oscilloscope command");

    assert!(scope.handler.is_some(), "the command half was lost");
    let choices: Vec<&str> = scope.children.iter().map(|entry| entry.caption).collect();
    assert_eq!(choices, vec!["Simulated", "Real-time"]);
}

#[test]
fn both_choices_of_a_merged_instrument_still_run_something() {
    for name in ["mnSCPVirtual", "mnSCPReal"] {
        let entry = find(name).unwrap_or_else(|| panic!("{name} is missing"));
        assert!(entry.handler.is_some(), "{name} lost its handler");
    }
}

#[test]
fn a_command_carries_the_address_of_the_handler_it_runs() {
    let addressed = every_entry()
        .into_iter()
        .filter(|entry| entry.handler.is_some())
        .count();

    assert!(addressed > 200, "{addressed}");
}

#[test]
fn a_separator_is_not_a_command() {
    for entry in every_entry() {
        if entry.is_separator() {
            assert!(entry.handler.is_none());
            assert!(!entry.opens_a_submenu());
            assert!(entry.name.is_empty());
        }
    }
}

#[test]
fn every_command_is_identified_by_its_own_name() {
    let mut names: Vec<&str> = every_entry()
        .into_iter()
        .filter(|entry| !entry.is_separator())
        .map(|entry| entry.name)
        .collect();
    let before = names.len();
    names.sort_unstable();
    names.dedup();

    assert_eq!(names.len(), before, "two entries share a name");
}

#[test]
fn the_file_menu_opens_the_submenus_the_original_shows() {
    let file = MAIN_MENU
        .iter()
        .find(|entry| entry.caption == "File")
        .expect("a File menu");
    let nested: Vec<&str> = file
        .children
        .iter()
        .filter(|entry| entry.opens_a_submenu())
        .map(|entry| entry.caption)
        .collect();

    assert_eq!(nested, vec!["TinaCloud", "PCB library", "Export", "Import"]);
}

#[test]
fn the_accelerator_points_at_the_letter_the_original_underlines() {
    let file = MAIN_MENU
        .iter()
        .find(|entry| entry.caption == "File")
        .expect("a File menu");
    assert_eq!(file.accelerator, Some(0));

    let save_as = find("SaveAs").expect("Save As");
    assert_eq!(save_as.caption, "Save As...");
    assert_eq!(save_as.accelerator, Some(5));
    assert_eq!(save_as.caption.as_bytes()[5], b'A');
}

#[test]
fn a_doubled_ampersand_marks_nothing_and_stays_in_the_caption() {
    let measurement = MAIN_MENU
        .iter()
        .find(|entry| entry.caption == "T&M")
        .expect("the T&M menu");

    assert_eq!(measurement.accelerator, Some(0));
}

#[test]
fn an_accelerator_never_points_past_its_caption() {
    for entry in every_entry() {
        if let Some(at) = entry.accelerator {
            assert!(at < entry.caption.chars().count(), "{}", entry.caption);
        }
    }
}

#[test]
fn most_commands_carry_one() {
    let marked = every_entry()
        .into_iter()
        .filter(|entry| entry.accelerator.is_some())
        .count();

    assert!(marked > 100, "{marked}");
}

#[test]
fn a_command_can_be_found_by_its_name() {
    let entry = find("mnNew").expect("the New command");

    assert_eq!(entry.caption, "New");
    assert!(!entry.opens_a_submenu());
    assert_eq!(entry.shortcut, Some("Ctrl+N"));
}

#[test]
fn a_name_nothing_uses_finds_nothing() {
    assert!(find("mnThereIsNoSuchCommand").is_none());
    assert!(find("").is_none());
}

#[test]
fn every_entry_that_is_not_a_separator_can_be_found() {
    for entry in every_entry() {
        if !entry.is_separator() {
            assert!(find(entry.name).is_some(), "{}", entry.name);
        }
    }
}
