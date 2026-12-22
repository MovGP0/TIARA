use super::*;

#[derive(Default)]
struct Host {
    hooks: usize,
    keys: Vec<String>,
}

impl EnvironmentFolderListHost for Host {
    fn install_notification_hook(&mut self) {
        self.hooks += 1;
    }

    fn localize(&mut self, key: &str) -> String {
        self.keys.push(key.to_owned());
        format!("label:{key}")
    }
}

#[derive(Default)]
struct OpenHost {
    text: Option<String>,
    explored: Vec<String>,
}

impl EnvironmentFolderOpenHost for OpenHost {
    fn folder_text_at_pointer(&mut self) -> Option<String> {
        self.text.take()
    }

    fn explore_folder(&mut self, path: &str) {
        self.explored.push(path.to_owned());
    }
}

#[test]
fn create_installs_hook_and_keeps_all_four_paths_in_fixed_order() {
    let mut host = Host::default();

    let rows = create_environment_folder_rows(
        EnvironmentFolderPaths {
            settings: "settings",
            private_catalog: "",
            common_catalog: "common",
            temporary: "temporary",
        },
        &mut host,
    );

    assert_eq!(host.hooks, 1);
    assert_eq!(
        host.keys,
        [
            SETTINGS_FOLDER_KEY,
            CATALOG_FOLDER_KEY,
            COMMON_CATALOG_FOLDER_KEY,
            TEMP_FOLDER_KEY,
        ]
    );
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[0].path, "settings");
    assert_eq!(rows[1].path, "");
    assert_eq!(rows[2].path, "common");
    assert_eq!(rows[3].path, "temporary");
    assert_eq!(rows[0].label, format!("label:{SETTINGS_FOLDER_KEY}"));
}

#[test]
fn double_click_explores_only_a_nonempty_path_under_the_pointer() {
    let mut host = OpenHost::default();
    assert!(!open_environment_folder_at_pointer(&mut host));

    host.text = Some(String::new());
    assert!(!open_environment_folder_at_pointer(&mut host));
    assert!(host.explored.is_empty());

    host.text = Some(r"C:\Users\Example\Settings".to_owned());
    assert!(open_environment_folder_at_pointer(&mut host));
    assert_eq!(host.explored, [r"C:\Users\Example\Settings"]);
}

#[derive(Default)]
struct ContextHost {
    label_column_rows: Vec<ClientPoint>,
    cells: Vec<(ClientPoint, usize, usize)>,
    popups: Vec<ScreenPoint>,
}

impl EnvironmentFolderContextMenuHost for ContextHost {
    fn row_at(&mut self, point: ClientPoint) -> Option<usize> {
        self.label_column_rows
            .iter()
            .position(|candidate| *candidate == point)
    }

    fn sub_item_at(&mut self, point: ClientPoint) -> Option<(usize, usize)> {
        self.cells
            .iter()
            .find(|(candidate, _, _)| *candidate == point)
            .map(|(_, row, column)| (*row, *column))
    }

    fn client_to_screen(&mut self, point: ClientPoint) -> ScreenPoint {
        ScreenPoint {
            x: point.x + 100,
            y: point.y + 200,
        }
    }

    fn show_folder_popup_menu(&mut self, at: ScreenPoint) {
        self.popups.push(at);
    }
}

#[derive(Default)]
struct ClipboardHost {
    cells: Vec<((usize, usize), String)>,
    log: Vec<String>,
}

impl EnvironmentFolderClipboardHost for ClipboardHost {
    fn sub_item_text(&mut self, row: usize, sub_item_index: usize) -> String {
        self.cells
            .iter()
            .find(|(cell, _)| *cell == (row, sub_item_index))
            .map_or_else(String::new, |(_, text)| text.clone())
    }

    fn open_clipboard(&mut self) {
        self.log.push("open".to_owned());
    }

    fn write_unicode_text(&mut self, text: &str) {
        self.log.push(format!("write:{text}"));
    }

    fn close_clipboard(&mut self) {
        self.log.push("close".to_owned());
    }
}

#[derive(Default)]
struct HookHost {
    saved: u32,
    installed: Vec<u32>,
}

impl EnvironmentFolderHookHost for HookHost {
    type Hook = u32;

    fn saved_notification_hook(&self) -> u32 {
        self.saved
    }

    fn set_notification_hook(&mut self, hook: u32) {
        self.installed.push(hook);
    }
}

#[derive(Default)]
struct ModalHost {
    shown: Vec<String>,
    result: Option<ModalResult>,
}

impl EnvironmentFolderModalHost for ModalHost {
    fn show_environment_folder_dialog(&mut self, paths: EnvironmentFolderPaths<'_>) -> ModalResult {
        self.shown.push(paths.settings.to_owned());
        self.result.take().unwrap_or(ModalResult::Closed)
    }
}

const PATH_CELL: ClientPoint = ClientPoint { x: 240, y: 48 };
const LABEL_CELL: ClientPoint = ClientPoint { x: 20, y: 48 };

#[test]
fn right_click_on_a_path_cell_records_it_and_opens_the_popup_in_screen_space() {
    let mut host = ContextHost {
        cells: vec![(PATH_CELL, 2, 1)],
        ..ContextHost::default()
    };

    let hit = record_folder_context_target(MouseButton::Right, PATH_CELL, &mut host);

    assert_eq!(
        hit,
        SubItemHitTest {
            point: PATH_CELL,
            row: 2,
            column: 1,
        }
    );
    assert_eq!(host.popups, [ScreenPoint { x: 340, y: 248 }]);
}

#[test]
fn only_a_right_click_outside_the_label_column_opens_the_popup() {
    let mut host = ContextHost {
        label_column_rows: vec![LABEL_CELL],
        cells: vec![(PATH_CELL, 2, 1), (LABEL_CELL, 2, 0)],
        ..ContextHost::default()
    };

    for button in [MouseButton::Left, MouseButton::Middle] {
        let hit = record_folder_context_target(button, PATH_CELL, &mut host);
        assert_eq!(hit.point, PATH_CELL);
        assert!(!hit.names_path_cell());
    }

    let hit = record_folder_context_target(MouseButton::Right, LABEL_CELL, &mut host);
    assert!(!hit.names_path_cell());
    assert!(host.popups.is_empty());
}

#[test]
fn a_failed_sub_item_hit_test_clears_the_record_and_keeps_the_popup_closed() {
    let mut host = ContextHost::default();
    let empty = ClientPoint { x: 400, y: 900 };

    let hit = record_folder_context_target(MouseButton::Right, empty, &mut host);

    assert_eq!(
        hit,
        SubItemHitTest {
            point: empty,
            row: 0,
            column: 0,
        }
    );
    assert!(host.popups.is_empty());
}

#[test]
fn copy_publishes_the_exact_recorded_path_between_open_and_close() {
    let mut host = ClipboardHost {
        cells: vec![((2, 0), r"C:\ProgramData\TINA\Catalog".to_owned())],
        ..ClipboardHost::default()
    };

    assert!(copy_folder_path_to_clipboard(
        SubItemHitTest {
            point: PATH_CELL,
            row: 2,
            column: 1,
        },
        &mut host,
    ));
    assert_eq!(
        host.log,
        [
            "open".to_owned(),
            r"write:C:\ProgramData\TINA\Catalog".to_owned(),
            "close".to_owned(),
        ]
    );
}

#[test]
fn copy_is_a_no_op_for_a_cleared_record_and_for_an_empty_path() {
    let mut host = ClipboardHost {
        cells: vec![((3, 0), String::new())],
        ..ClipboardHost::default()
    };

    assert!(!copy_folder_path_to_clipboard(
        SubItemHitTest::default(),
        &mut host
    ));
    assert!(!copy_folder_path_to_clipboard(
        SubItemHitTest {
            point: PATH_CELL,
            row: 3,
            column: 1,
        },
        &mut host,
    ));
    assert!(host.log.is_empty());
}

#[test]
fn destroy_reinstalls_the_saved_list_notification_hook() {
    let mut host = HookHost {
        saved: 7,
        installed: Vec::new(),
    };

    restore_environment_folder_hook(&mut host);

    assert_eq!(host.installed, [7]);
    assert_eq!(host.saved, 7);
}

#[test]
fn the_launcher_shows_the_folder_list_modally_and_ignores_the_result() {
    let mut host = ModalHost {
        result: Some(ModalResult::Cancel),
        ..ModalHost::default()
    };

    show_environment_folders_modally(
        EnvironmentFolderPaths {
            settings: r"C:\Users\Example\TINA",
            private_catalog: "",
            common_catalog: "",
            temporary: "",
        },
        &mut host,
    );

    assert_eq!(host.shown, [r"C:\Users\Example\TINA"]);
}
