//! Iced state for the recovered read-only TINA folder list dialog.

pub const TITLE: &str = "Environment Variables";
pub const FORM_RESOURCE: &str = "frmListEnvVars";

pub const SETTINGS_FOLDER_KEY: &str = "d.ListEnvVars_sSettingsFolder";
pub const CATALOG_FOLDER_KEY: &str = "d.ListEnvVars_sCatalogFolder";
pub const COMMON_CATALOG_FOLDER_KEY: &str = "d.ListEnvVars_sCommonCatalogFolder";
pub const TEMP_FOLDER_KEY: &str = "d.ListEnvVars_sTempFolder";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnvironmentFolderPaths<'a> {
    pub settings: &'a str,
    pub private_catalog: &'a str,
    pub common_catalog: &'a str,
    pub temporary: &'a str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvironmentFolderRow {
    pub label: String,
    pub path: String,
}

pub trait EnvironmentFolderListHost {
    fn install_notification_hook(&mut self);
    fn localize(&mut self, key: &str) -> String;
}

pub trait EnvironmentFolderOpenHost {
    fn folder_text_at_pointer(&mut self) -> Option<String>;
    fn explore_folder(&mut self, path: &str);
}

/// The recovered Delphi `TMouseButton` values reported by the folder list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

/// A pointer position in folder-list client coordinates.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ClientPoint {
    pub x: i32,
    pub y: i32,
}

/// A pointer position in screen coordinates.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ScreenPoint {
    pub x: i32,
    pub y: i32,
}

/// The single sub-item hit-test record the recovered form keeps for its popup
/// commands.
///
/// The recovered form clears this record on every mouse-down, so a cleared
/// record carries row and column zero and names no folder value.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SubItemHitTest {
    pub point: ClientPoint,
    pub row: usize,
    pub column: usize,
}

impl SubItemHitTest {
    /// Reports whether the record names a folder-path cell rather than the
    /// label column.
    #[must_use]
    pub const fn names_path_cell(&self) -> bool {
        self.column > 0
    }
}

pub trait EnvironmentFolderContextMenuHost {
    /// Resolves the list row whose label cell covers the point.
    fn row_at(&mut self, point: ClientPoint) -> Option<usize>;

    /// Resolves the row and column of the cell under the point.
    fn sub_item_at(&mut self, point: ClientPoint) -> Option<(usize, usize)>;

    fn client_to_screen(&mut self, point: ClientPoint) -> ScreenPoint;

    fn show_folder_popup_menu(&mut self, at: ScreenPoint);
}

pub trait EnvironmentFolderClipboardHost {
    /// Reads one folder-path cell. A missing cell reads as an empty value.
    fn sub_item_text(&mut self, row: usize, sub_item_index: usize) -> String;

    fn open_clipboard(&mut self);

    /// Publishes the exact text as `CF_UNICODETEXT`.
    fn write_unicode_text(&mut self, text: &str);

    fn close_clipboard(&mut self);
}

pub trait EnvironmentFolderHookHost {
    /// The list notification handler that the create path saved.
    type Hook;

    fn saved_notification_hook(&self) -> Self::Hook;

    fn set_notification_hook(&mut self, hook: Self::Hook);
}

pub trait EnvironmentFolderModalHost {
    /// Shows the read-only folder list and reports how the user closed it.
    fn show_environment_folder_dialog(&mut self, paths: EnvironmentFolderPaths<'_>) -> ModalResult;
}

/// The recovered modal outcome of the folder list dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModalResult {
    Closed,
    Cancel,
}

/// Implements Ghidra function `FUN_01b75f80` at `0x01B75F80`.
///
/// Installs the list notification hook and creates a fixed-order snapshot of
/// the settings, private catalog, common catalog, and temporary folder paths.
/// Empty paths remain visible rows. This function does not enumerate operating-
/// system environment variables, sort, filter, validate, or persist paths.
pub fn create_environment_folder_rows(
    paths: EnvironmentFolderPaths<'_>,
    host: &mut impl EnvironmentFolderListHost,
) -> Vec<EnvironmentFolderRow> {
    host.install_notification_hook();
    [
        (SETTINGS_FOLDER_KEY, paths.settings),
        (CATALOG_FOLDER_KEY, paths.private_catalog),
        (COMMON_CATALOG_FOLDER_KEY, paths.common_catalog),
        (TEMP_FOLDER_KEY, paths.temporary),
    ]
    .into_iter()
    .map(|(key, path)| EnvironmentFolderRow {
        label: host.localize(key),
        path: path.to_owned(),
    })
    .collect()
}

/// Implements Ghidra function `FUN_01b76360` at `0x01B76360`.
///
/// Resolves the folder cell under the pointer and requests Explorer for its
/// exact nonempty text. A missing or empty cell is a silent no-op. The shell
/// request result is intentionally not checked by this recovered UI path.
pub fn open_environment_folder_at_pointer(host: &mut impl EnvironmentFolderOpenHost) -> bool {
    let Some(path) = host
        .folder_text_at_pointer()
        .filter(|path| !path.is_empty())
    else {
        return false;
    };

    host.explore_folder(&path);
    true
}

/// Implements Ghidra function `FUN_01b76540` at `0x01B76540`.
///
/// Clears the single sub-item hit-test record on every mouse-down and stores
/// the client point. Only the right button continues. A point that the label
/// column already claims keeps the popup closed, because the popup commands
/// address a folder-path cell. Otherwise a sub-item hit test resolves the cell
/// and the popup opens at the screen position of the same point. A failed hit
/// test leaves the record cleared, so the copy command stays a no-op. The
/// handler reads no folder value, changes no selection, and persists nothing.
pub fn record_folder_context_target(
    button: MouseButton,
    point: ClientPoint,
    host: &mut impl EnvironmentFolderContextMenuHost,
) -> SubItemHitTest {
    let cleared = SubItemHitTest {
        point,
        ..SubItemHitTest::default()
    };
    if button != MouseButton::Right || host.row_at(point).is_some() {
        return cleared;
    }

    let Some((row, column)) = host.sub_item_at(point) else {
        return cleared;
    };

    let at = host.client_to_screen(point);
    host.show_folder_popup_menu(at);
    SubItemHitTest { point, row, column }
}

/// Implements Ghidra function `FUN_01b76620` at `0x01B76620`.
///
/// Reads the folder-path cell that the preceding right-click hit test recorded
/// and publishes its exact text on the process-wide clipboard as Unicode text.
/// An empty value performs no clipboard operation, so the clipboard keeps its
/// previous content. The command copies one path, never a `name=value` pair and
/// never all four rows.
///
/// The recovered handler indexes the sub-item list without a guard. The popup
/// only becomes reachable through a successful sub-item hit test, so a cleared
/// record is reported here as the documented no-op instead of an out-of-range
/// read.
pub fn copy_folder_path_to_clipboard(
    hit: SubItemHitTest,
    host: &mut impl EnvironmentFolderClipboardHost,
) -> bool {
    if !hit.names_path_cell() {
        return false;
    }

    let text = host.sub_item_text(hit.row, hit.column - 1);
    if text.is_empty() {
        return false;
    }

    host.open_clipboard();
    host.write_unicode_text(&text);
    host.close_clipboard();
    true
}

/// Implements Ghidra function `FUN_01b766e0` at `0x01B766E0`.
///
/// Restores the list notification handler that the create path saved, which
/// re-enables interactive column-width tracking. The recovered handler assigns
/// the saved value unconditionally and performs no other teardown: it writes no
/// setting, reports no error, and leaves the four folder paths unchanged.
pub fn restore_environment_folder_hook(host: &mut impl EnvironmentFolderHookHost) {
    let saved = host.saved_notification_hook();
    host.set_notification_hook(saved);
}

/// Implements Ghidra function `FUN_01b7c620` at `0x01B7C620`.
///
/// Opens the read-only folder list as an application-owned modal dialog and
/// discards its modal result. Editor Options stages nothing from this dialog,
/// so the launcher writes no setting and updates no Editor Options control. The
/// dialog reads the four current folder strings when it opens; it never
/// refreshes while open, and a later click reads them again.
pub fn show_environment_folders_modally(
    paths: EnvironmentFolderPaths<'_>,
    host: &mut impl EnvironmentFolderModalHost,
) {
    let _ = host.show_environment_folder_dialog(paths);
}

#[cfg(test)]
mod list_environment_variables_tests;
