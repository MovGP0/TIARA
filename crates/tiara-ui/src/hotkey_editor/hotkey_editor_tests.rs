use std::collections::HashMap;
use std::convert::Infallible;

use super::*;

#[derive(Debug, Default)]
struct Ini {
    values: HashMap<(PathBuf, String, String), String>,
    writes: Vec<(PathBuf, String, String, String)>,
    reads: Vec<(PathBuf, String, String, String)>,
}

impl Ini {
    fn insert(&mut self, path: &Path, section: &str, key: &str, value: &str) {
        self.values.insert(
            (path.to_path_buf(), section.to_owned(), key.to_owned()),
            value.to_owned(),
        );
    }
}

impl HotkeyIni for Ini {
    type Error = Infallible;

    fn contains_key(&mut self, path: &Path, section: &str, key: &str) -> Result<bool, Self::Error> {
        Ok(self
            .values
            .contains_key(&(path.to_path_buf(), section.to_owned(), key.to_owned())))
    }

    fn read(
        &mut self,
        path: &Path,
        section: &str,
        key: &str,
        default: &str,
    ) -> Result<String, Self::Error> {
        self.reads.push((
            path.to_path_buf(),
            section.to_owned(),
            key.to_owned(),
            default.to_owned(),
        ));
        Ok(self
            .values
            .get(&(path.to_path_buf(), section.to_owned(), key.to_owned()))
            .cloned()
            .unwrap_or_else(|| default.to_owned()))
    }

    fn write(
        &mut self,
        path: &Path,
        section: &str,
        key: &str,
        value: &str,
    ) -> Result<(), Self::Error> {
        self.writes.push((
            path.to_path_buf(),
            section.to_owned(),
            key.to_owned(),
            value.to_owned(),
        ));
        self.insert(path, section, key, value);
        Ok(())
    }
}

fn sections() -> DelimitedSectionNames {
    DelimitedSectionNames::new("/".to_owned())
}

fn item(name: &str, shortcut: &str, children: Vec<MenuItem>) -> MenuItem {
    MenuItem::new(name.to_owned(), shortcut.to_owned(), children)
}

fn target() -> MenuTarget {
    MenuTarget {
        stable_name: "MainForm".to_owned(),
        roots: vec![item(
            "File",
            "ROOT",
            vec![
                item("Open", "OldOpen", Vec::new()),
                item(
                    "Recent",
                    "OldRecent",
                    vec![item("RecentOne", "OldRecentOne", Vec::new())],
                ),
            ],
        )],
    }
}

fn editor() -> Window {
    Window::new(
        PathBuf::from(r"C:\TINA"),
        target(),
        vec![MenuTab {
            root_name: "File".to_owned(),
            rows: vec![
                ShortcutRow {
                    caption_path: "Open".to_owned(),
                    stable_name: "Open".to_owned(),
                    shortcut: "Ctrl+O".to_owned(),
                },
                ShortcutRow {
                    caption_path: "Save".to_owned(),
                    stable_name: "Save".to_owned(),
                    shortcut: "Ctrl+S".to_owned(),
                },
            ],
        }],
        vec![
            ShortcutMapping {
                stable_name: "Open".to_owned(),
                shortcut: "Ctrl+O".to_owned(),
            },
            ShortcutMapping {
                stable_name: "Save".to_owned(),
                shortcut: "Ctrl+S".to_owned(),
            },
        ],
    )
}

#[test]
fn recursive_apply_changes_only_descendants_with_existing_keys() {
    let path = PathBuf::from(r"C:\TINA").join(HOTKEYS_FILE);
    let mut ini = Ini::default();
    ini.insert(&path, "MainForm/File", "Open", "Ctrl+Shift+O");
    ini.insert(&path, "MainForm/File", "RecentOne", "Alt+1");
    let mut target = target();

    assert_eq!(
        reload_hotkeys(&mut target, Path::new(r"C:\TINA"), &mut ini, &sections()),
        Ok(())
    );

    assert_eq!(target.roots[0].shortcut, "ROOT");
    assert_eq!(target.roots[0].children[0].shortcut, "Ctrl+Shift+O");
    assert_eq!(target.roots[0].children[1].shortcut, "OldRecent");
    assert_eq!(target.roots[0].children[1].children[0].shortcut, "Alt+1");
}

#[test]
fn duplicate_validation_accepts_empty_and_uses_exact_equality() {
    let mappings = editor().mappings;
    assert!(validate_unique_shortcut("", &mappings).is_ok());
    assert!(validate_unique_shortcut("ctrl+o", &mappings).is_ok());
    let Err(duplicate) = validate_unique_shortcut("Ctrl+O", &mappings) else {
        panic!("exact duplicate must be rejected");
    };
    assert!(duplicate.message().contains("Ctrl+O"));
}

#[test]
fn active_flush_requires_visible_changed_data_row() {
    let mut window = editor();
    window.set_active_editor(Some(ActiveEditor {
        visible: false,
        tab_index: 0,
        grid_row: 1,
        original_shortcut: "Ctrl+O".to_owned(),
        shortcut: "Alt+O".to_owned(),
    }));
    assert_eq!(window.flush_active_editor(), FlushOutcome::Unchanged);
    window.set_active_editor(Some(ActiveEditor {
        visible: true,
        tab_index: 0,
        grid_row: 0,
        original_shortcut: "Ctrl+O".to_owned(),
        shortcut: "Alt+O".to_owned(),
    }));
    assert_eq!(window.flush_active_editor(), FlushOutcome::Unchanged);
    window.set_active_editor(Some(ActiveEditor {
        visible: true,
        tab_index: 0,
        grid_row: 1,
        original_shortcut: "Ctrl+O".to_owned(),
        shortcut: "Alt+O".to_owned(),
    }));
    assert_eq!(window.flush_active_editor(), FlushOutcome::Accepted);
    assert_eq!(window.tabs[0].rows[0].shortcut, "Alt+O");
    assert_eq!(window.mappings[0].shortcut, "Alt+O");
}

#[test]
fn duplicate_flush_keeps_the_previous_accepted_row_and_mapping() {
    let mut window = editor();
    window.set_active_editor(Some(ActiveEditor {
        visible: true,
        tab_index: 0,
        grid_row: 1,
        original_shortcut: "Ctrl+O".to_owned(),
        shortcut: "Ctrl+S".to_owned(),
    }));

    assert_eq!(
        window.flush_active_editor(),
        FlushOutcome::RejectedDuplicate
    );
    assert_eq!(window.tabs[0].rows[0].shortcut, "Ctrl+O");
    assert_eq!(window.mappings[0].shortcut, "Ctrl+O");
    assert_eq!(
        window
            .duplicate_warning()
            .map(|warning| warning.shortcut.as_str()),
        Some("Ctrl+S")
    );
}

#[test]
fn commit_saves_every_row_after_rejection_and_then_reloads_the_menu() {
    let mut window = editor();
    window.set_active_editor(Some(ActiveEditor {
        visible: true,
        tab_index: 0,
        grid_row: 1,
        original_shortcut: "Ctrl+O".to_owned(),
        shortcut: "Ctrl+S".to_owned(),
    }));
    let mut ini = Ini::default();

    let outcome = match window.commit(&mut ini, &sections()) {
        Ok(outcome) => outcome,
        Err(error) => match error {},
    };

    assert_eq!(outcome.active_editor, FlushOutcome::RejectedDuplicate);
    assert_eq!(ini.writes.len(), 2);
    assert_eq!(ini.writes[0].2, "Open");
    assert_eq!(ini.writes[0].3, "Ctrl+O");
    assert_eq!(ini.writes[1].2, "Save");
    assert_eq!(window.target.roots[0].children[0].shortcut, "Ctrl+O");
}

#[test]
fn reset_clears_missing_defaults_and_rebuilds_nonempty_mappings() {
    let mut window = editor();
    let path = PathBuf::from(r"C:\TINA").join(HOTKEYS_FILE);
    let mut ini = Ini::default();
    ini.insert(&path, "MainForm/File_default", "Open", "Ctrl+Shift+O");

    assert_eq!(window.reset_to_defaults(&mut ini, &sections()), Ok(()));

    assert_eq!(window.tabs[0].rows[0].shortcut, "Ctrl+Shift+O");
    assert_eq!(window.tabs[0].rows[1].shortcut, "");
    assert_eq!(
        window.mappings,
        [ShortcutMapping {
            stable_name: "Open".to_owned(),
            shortcut: "Ctrl+Shift+O".to_owned()
        }]
    );
    assert!(ini.writes.is_empty());
    assert_eq!(window.target.roots[0].children[0].shortcut, "OldOpen");
}

#[test]
fn iced_messages_edit_active_state_and_publish_external_actions() {
    let mut window = editor();
    window.set_active_editor(Some(ActiveEditor {
        visible: true,
        tab_index: 0,
        grid_row: 1,
        original_shortcut: "Ctrl+O".to_owned(),
        shortcut: "Ctrl+O".to_owned(),
    }));
    window.update(Message::ActiveShortcutChanged("Alt+O".to_owned()));
    assert_eq!(
        window
            .active_editor
            .as_ref()
            .map(|editor| editor.shortcut.as_str()),
        Some("Alt+O")
    );
    window.update(Message::ResetRequested);
    assert_eq!(window.take_action(), Some(ExternalAction::Reset));
    window.update(Message::OkRequested);
    assert_eq!(window.take_action(), Some(ExternalAction::Commit));
}

#[derive(Default)]
struct ModalHost {
    seen: Vec<(PathBuf, String, usize)>,
    result: Option<ModalResult>,
}

impl HotkeyEditorModalHost for ModalHost {
    fn show_hotkey_editor(&mut self, dialog: &mut Window) -> ModalResult {
        self.seen.push((
            dialog.base_directory().clone(),
            dialog.target().stable_name.clone(),
            dialog.tabs().len(),
        ));
        self.result.take().unwrap_or(ModalResult::Cancel)
    }
}

#[test]
fn the_constructor_stores_only_the_target_and_base_directory() {
    let window = Window::create(PathBuf::from(r"C:\TINA"), target());

    assert_eq!(window.base_directory(), &PathBuf::from(r"C:\TINA"));
    assert_eq!(window.target().stable_name, "MainForm");
    assert!(window.tabs().is_empty());
    assert!(window.mappings().is_empty());
    assert!(window.excluded_roots().is_empty());
    assert!(window.duplicate_warning().is_none());
}

#[test]
fn create_adds_one_tab_per_accepted_root_and_skips_excluded_roots() {
    let mut window = Window::create(
        PathBuf::from(r"C:\TINA"),
        MenuTarget {
            stable_name: "MainForm".to_owned(),
            roots: vec![
                item("File", "", Vec::new()),
                item("Help", "", Vec::new()),
                item("mn3DView", "", Vec::new()),
                item("View", "", Vec::new()),
            ],
        },
    );

    window.create_menu_tabs(&sections());

    let roots: Vec<&str> = window
        .tabs()
        .iter()
        .map(|tab| tab.root_name.as_str())
        .collect();
    assert_eq!(roots, ["File", "View"]);
    assert!(window.tabs().iter().all(|tab| tab.rows.is_empty()));
    assert!(window.mappings().is_empty());
}

#[test]
fn create_qualifies_every_excluded_root_with_the_target_menu_name() {
    let mut window = Window::create(PathBuf::from(r"C:\TINA"), target());

    window.create_menu_tabs(&sections());

    assert_eq!(window.excluded_roots().len(), EXCLUDED_MENU_ROOTS.len());
    assert!(window.excluded_roots().contains("MainForm/mnThreadTest"));
    assert!(!window.excluded_roots().contains("mnThreadTest"));
}

#[test]
fn create_replaces_previously_staged_tabs_and_mappings() {
    let mut window = editor();

    window.create_menu_tabs(&sections());

    assert_eq!(window.tabs().len(), 1);
    assert!(window.tabs()[0].rows.is_empty());
    assert!(window.mappings().is_empty());
}

#[test]
fn destroy_discards_staged_state_without_writing_or_applying_anything() {
    let mut window = editor();
    let ini = Ini::default();
    window.set_active_editor(Some(ActiveEditor {
        visible: true,
        tab_index: 0,
        grid_row: 1,
        original_shortcut: "Ctrl+O".to_owned(),
        shortcut: "Ctrl+S".to_owned(),
    }));
    assert_eq!(
        window.flush_active_editor(),
        FlushOutcome::RejectedDuplicate
    );
    assert!(window.duplicate_warning().is_some());

    window.discard_staged_state();

    assert!(window.tabs().is_empty());
    assert!(window.mappings().is_empty());
    assert!(window.excluded_roots().is_empty());
    assert!(window.duplicate_warning().is_none());
    assert!(ini.writes.is_empty());
    assert_eq!(window.target().roots[0].children[0].shortcut, "OldOpen");
    assert!(ini.reads.is_empty());
}

#[test]
fn the_launcher_opens_an_unstaged_dialog_modally_and_ignores_the_result() {
    let mut host = ModalHost {
        result: Some(ModalResult::Ok),
        ..ModalHost::default()
    };

    show_hotkey_editor_modally(PathBuf::from(r"C:\TINA"), target(), &mut host);
    show_hotkey_editor_modally(PathBuf::from(r"C:\TINA"), target(), &mut host);

    assert_eq!(
        host.seen,
        [
            (PathBuf::from(r"C:\TINA"), "MainForm".to_owned(), 0),
            (PathBuf::from(r"C:\TINA"), "MainForm".to_owned(), 0),
        ]
    );
}
