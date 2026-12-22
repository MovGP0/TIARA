use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use iced::widget::{button, column, container, row, scrollable, text, text_input};
use iced::{Alignment, Element, Length};

use crate::shared::window_shell;

pub const TITLE: &str = "Menu shortcut editor";
pub const FORM_RESOURCE: &str = "HotkeyEditor";
pub const HOTKEYS_FILE: &str = "hotkeys.ini";

/// The recovered fixed list of menu roots that the shortcut editor never
/// offers.
///
/// The recovered create path qualifies each name with the target menu, exactly
/// like an INI section name, before it tests a root against this list. The
/// order below is the recovered insertion order; the lookup itself is sorted,
/// so the order does not change which roots are accepted.
pub const EXCLUDED_MENU_ROOTS: [&str; 32] = [
    "mnInteractive",
    "mnTM",
    "mnTIUtilities",
    "Help",
    "ORCADPCB1",
    "PCADPCB1",
    "PROTELPCB1",
    "REDACPCB1",
    "TANGOPCB1",
    "EDSPCB1",
    "TINAPCB1",
    "ORCAD1",
    "PCAD1",
    "PROTEL1",
    "REDAC1",
    "TANGO1",
    "EDS1",
    "TINA1",
    "ImportXML",
    "ImportUserLibs",
    "ImportTINA",
    "ImportPalmtopCircuit",
    "ImportPSpice",
    "ImportEDIF",
    "ImportDigit",
    "mnNative",
    "mn3DView",
    "mn2DView",
    "mnTransientStatistics",
    "mnNewton",
    "mnAutoTest",
    "mnThreadTest",
];

pub trait HotkeyIni {
    type Error;

    /// Tests whether a section contains a stable menu-item key.
    ///
    /// # Errors
    ///
    /// Returns an adapter-specific read error.
    fn contains_key(&mut self, path: &Path, section: &str, key: &str) -> Result<bool, Self::Error>;

    /// Reads one shortcut value or returns the supplied fallback.
    ///
    /// # Errors
    ///
    /// Returns an adapter-specific read error.
    fn read(
        &mut self,
        path: &Path,
        section: &str,
        key: &str,
        default: &str,
    ) -> Result<String, Self::Error>;

    /// Writes one shortcut value.
    ///
    /// # Errors
    ///
    /// Returns an adapter-specific write error.
    fn write(
        &mut self,
        path: &Path,
        section: &str,
        key: &str,
        value: &str,
    ) -> Result<(), Self::Error>;
}

pub trait SectionNames {
    fn current(&self, target_name: &str, root_name: &str) -> String;

    fn defaults(&self, target_name: &str, root_name: &str) -> String {
        format!("{}_default", self.current(target_name, root_name))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DelimitedSectionNames {
    separator: String,
}

impl DelimitedSectionNames {
    #[must_use]
    pub const fn new(separator: String) -> Self {
        Self { separator }
    }
}

impl SectionNames for DelimitedSectionNames {
    fn current(&self, target_name: &str, root_name: &str) -> String {
        format!("{target_name}{}{root_name}", self.separator)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuItem {
    pub stable_name: String,
    pub shortcut: String,
    pub children: Vec<Self>,
}

impl MenuItem {
    #[must_use]
    pub const fn new(stable_name: String, shortcut: String, children: Vec<Self>) -> Self {
        Self {
            stable_name,
            shortcut,
            children,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuTarget {
    pub stable_name: String,
    pub roots: Vec<MenuItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortcutRow {
    pub caption_path: String,
    pub stable_name: String,
    pub shortcut: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuTab {
    pub root_name: String,
    pub rows: Vec<ShortcutRow>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortcutMapping {
    pub stable_name: String,
    pub shortcut: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveEditor {
    pub visible: bool,
    pub tab_index: usize,
    /// One-based grid row. Row zero is the recovered header row.
    pub grid_row: usize,
    pub original_shortcut: String,
    pub shortcut: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuplicateShortcut {
    pub shortcut: String,
}

impl DuplicateShortcut {
    #[must_use]
    pub fn message(&self) -> String {
        format!("The shortcut '{}' is already assigned.", self.shortcut)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlushOutcome {
    Unchanged,
    Accepted,
    RejectedDuplicate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommitOutcome {
    pub active_editor: FlushOutcome,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExternalAction {
    Reset,
    Commit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    ActiveShortcutChanged(String),
    ResetRequested,
    OkRequested,
}

#[derive(Debug)]
pub struct Window {
    base_directory: PathBuf,
    target: MenuTarget,
    tabs: Vec<MenuTab>,
    mappings: Vec<ShortcutMapping>,
    excluded_roots: BTreeSet<String>,
    active_editor: Option<ActiveEditor>,
    duplicate_warning: Option<DuplicateShortcut>,
    pending_action: Option<ExternalAction>,
}

impl Window {
    #[must_use]
    pub const fn new(
        base_directory: PathBuf,
        target: MenuTarget,
        tabs: Vec<MenuTab>,
        mappings: Vec<ShortcutMapping>,
    ) -> Self {
        Self {
            base_directory,
            target,
            tabs,
            mappings,
            excluded_roots: BTreeSet::new(),
            active_editor: None,
            duplicate_warning: None,
            pending_action: None,
        }
    }

    /// Implements Ghidra function `FUN_01b77240` at `0x01B77240`.
    ///
    /// Builds the dialog from the owner-supplied menu target and the base
    /// directory that locates `hotkeys.ini`. The recovered constructor stores
    /// only those two inputs: it enumerates no commands, builds no tab or grid
    /// row, reads no mapping, detects no conflict, shows nothing, and writes no
    /// file. Tab and row construction belongs to the create handler, and
    /// persistence to the OK handler.
    #[must_use]
    pub const fn create(base_directory: PathBuf, target: MenuTarget) -> Self {
        Self::new(base_directory, target, Vec::new(), Vec::new())
    }

    #[must_use]
    pub const fn target(&self) -> &MenuTarget {
        &self.target
    }

    #[must_use]
    pub const fn excluded_roots(&self) -> &BTreeSet<String> {
        &self.excluded_roots
    }

    #[must_use]
    pub const fn base_directory(&self) -> &PathBuf {
        &self.base_directory
    }

    #[must_use]
    pub fn tabs(&self) -> &[MenuTab] {
        &self.tabs
    }

    #[must_use]
    pub fn mappings(&self) -> &[ShortcutMapping] {
        &self.mappings
    }

    #[must_use]
    pub const fn duplicate_warning(&self) -> Option<&DuplicateShortcut> {
        self.duplicate_warning.as_ref()
    }

    pub fn set_active_editor(&mut self, editor: Option<ActiveEditor>) {
        self.active_editor = editor;
    }

    /// Implements Ghidra function `FUN_01b778f0` at `0x01B778F0`.
    ///
    /// Starts the staged shortcut mapping empty, builds the sorted excluded
    /// lookup from [`EXCLUDED_MENU_ROOTS`] qualified with the target menu name,
    /// and adds one tab per target menu root that the lookup does not exclude.
    /// Root order follows the target menu. The handler reads no INI file, adds
    /// no grid row, assigns no shortcut, and changes no live menu item; row
    /// construction runs per accepted root afterwards.
    ///
    /// [`BTreeSet`] supplies the recovered sorted-lookup list, so no external
    /// container crate is required.
    pub fn create_menu_tabs(&mut self, sections: &impl SectionNames) {
        self.mappings.clear();
        self.excluded_roots = EXCLUDED_MENU_ROOTS
            .iter()
            .map(|name| sections.current(&self.target.stable_name, name))
            .collect();
        self.tabs = self
            .target
            .roots
            .iter()
            .filter(|root| {
                !self
                    .excluded_roots
                    .contains(&sections.current(&self.target.stable_name, &root.stable_name))
            })
            .map(|root| MenuTab {
                root_name: root.stable_name.clone(),
                rows: Vec::new(),
            })
            .collect();
    }

    /// Implements Ghidra function `FUN_01b78960` at `0x01B78960`.
    ///
    /// Releases the private excluded-root lookup and the staged shortcut
    /// mapping when the dialog closes. The recovered handler frees both lists
    /// and does nothing else: it writes no file, applies no shortcut, and
    /// leaves the target menu untouched. Cancel therefore discards every staged
    /// change, and an already accepted OK stays committed.
    pub fn discard_staged_state(&mut self) {
        self.excluded_roots.clear();
        self.mappings.clear();
        self.tabs.clear();
        self.active_editor = None;
        self.duplicate_warning = None;
    }

    pub fn update(&mut self, message: Message) {
        match message {
            Message::ActiveShortcutChanged(shortcut) => {
                if let Some(editor) = &mut self.active_editor {
                    editor.shortcut = shortcut;
                }
            }
            Message::ResetRequested => self.pending_action = Some(ExternalAction::Reset),
            Message::OkRequested => self.pending_action = Some(ExternalAction::Commit),
        }
    }

    #[must_use]
    pub const fn take_action(&mut self) -> Option<ExternalAction> {
        self.pending_action.take()
    }

    /// Flushes the active shortcut editor into staged state. This ports
    /// Ghidra function `FUN_01b79440` at `0x01B79440`.
    pub fn flush_active_editor(&mut self) -> FlushOutcome {
        let Some(editor) = self.active_editor.as_ref() else {
            return FlushOutcome::Unchanged;
        };
        if !editor.visible || editor.grid_row == 0 || editor.shortcut == editor.original_shortcut {
            return FlushOutcome::Unchanged;
        }

        if let Err(duplicate) = validate_unique_shortcut(&editor.shortcut, &self.mappings) {
            self.duplicate_warning = Some(duplicate);
            return FlushOutcome::RejectedDuplicate;
        }

        let tab_index = editor.tab_index;
        let row_index = editor.grid_row - 1;
        let shortcut = editor.shortcut.clone();
        let Some(row) = self
            .tabs
            .get_mut(tab_index)
            .and_then(|tab| tab.rows.get_mut(row_index))
        else {
            return FlushOutcome::Unchanged;
        };
        row.shortcut.clear();
        row.shortcut.push_str(&shortcut);
        if let Some(mapping) = self
            .mappings
            .iter_mut()
            .find(|mapping| mapping.stable_name == row.stable_name)
        {
            mapping.shortcut.clear();
            mapping.shortcut.push_str(&shortcut);
        }
        self.duplicate_warning = None;
        FlushOutcome::Accepted
    }

    /// Stages every recovered default shortcut without writing the INI file or
    /// changing the live menu. This ports Ghidra function `FUN_01b775c0` at
    /// `0x01B775C0`.
    ///
    /// # Errors
    ///
    /// Returns the INI adapter error. Earlier rows stay reset when a later read
    /// fails, matching the recovered absence of rollback.
    pub fn reset_to_defaults<Store: HotkeyIni>(
        &mut self,
        store: &mut Store,
        sections: &impl SectionNames,
    ) -> Result<(), Store::Error> {
        self.mappings.clear();
        let path = self.base_directory.join(HOTKEYS_FILE);
        for tab in &mut self.tabs {
            let section = sections.defaults(&self.target.stable_name, &tab.root_name);
            for row in &mut tab.rows {
                let shortcut = store.read(&path, &section, &row.stable_name, "")?;
                shortcut.clone_into(&mut row.shortcut);
                if !shortcut.is_empty() {
                    self.mappings.push(ShortcutMapping {
                        stable_name: row.stable_name.clone(),
                        shortcut,
                    });
                }
            }
        }
        Ok(())
    }

    /// Saves all staged rows and then reloads the live target menu. This ports
    /// Ghidra function `FUN_01b77350` at `0x01B77350`.
    ///
    /// # Errors
    ///
    /// Returns the first INI adapter error. Completed writes and live menu
    /// assignments are not rolled back.
    pub fn commit<Store: HotkeyIni>(
        &mut self,
        store: &mut Store,
        sections: &impl SectionNames,
    ) -> Result<CommitOutcome, Store::Error> {
        let active_editor = self.flush_active_editor();
        let path = self.base_directory.join(HOTKEYS_FILE);
        for tab in &self.tabs {
            let section = sections.current(&self.target.stable_name, &tab.root_name);
            for row in &tab.rows {
                store.write(&path, &section, &row.stable_name, &row.shortcut)?;
            }
        }
        reload_hotkeys(&mut self.target, &self.base_directory, store, sections)?;
        Ok(CommitOutcome { active_editor })
    }

    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        let menu = window_shell::empty_menu();
        let toolbar = window_shell::toolbar(&["Reset"], Message::ResetRequested);
        let rows = self.tabs.iter().flat_map(|tab| {
            tab.rows.iter().map(move |item| {
                row![
                    text(format!("{}: {}", tab.root_name, item.caption_path))
                        .width(Length::FillPortion(3)),
                    text(&item.shortcut).width(Length::FillPortion(2)),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .into()
            })
        });
        let warning = self
            .duplicate_warning
            .as_ref()
            .map_or_else(String::new, DuplicateShortcut::message);
        let active_editor: Element<'_, Message> = self.active_editor.as_ref().map_or_else(
            || container(text("Select a command to edit")).into(),
            |editor| {
                text_input("Shortcut", &editor.shortcut)
                    .on_input(Message::ActiveShortcutChanged)
                    .into()
            },
        );
        let body: Element<'_, Message> = container(
            column![
                scrollable(column(rows).spacing(6)).height(Length::Fill),
                active_editor,
                text(warning),
                button("OK").on_press(Message::OkRequested),
            ]
            .spacing(10),
        )
        .padding(16)
        .width(Length::Fill)
        .height(Length::Fill)
        .into();
        window_shell::frame(TITLE, menu, toolbar, body, "Shortcut configuration")
    }
}

/// The recovered modal outcome of the shortcut editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModalResult {
    Ok,
    Cancel,
}

pub trait HotkeyEditorModalHost {
    /// Shows the shortcut editor and reports how the user closed it.
    fn show_hotkey_editor(&mut self, dialog: &mut Window) -> ModalResult;
}

/// Implements Ghidra function `FUN_01b7c5a0` at `0x01B7C5A0`.
///
/// Builds one shortcut editor for the Editor Options target menu and the
/// application base directory, shows it modally, and discards its modal result.
/// The launcher has no running-state, null-target, or re-entry guard, so every
/// click opens a new dialog.
///
/// Editor Options copies nothing back: the shortcut editor owns its own commit
/// boundary. Accepting it writes `hotkeys.ini` and updates the live menu even
/// when Editor Options is cancelled afterwards, and cancelling it stages
/// nothing that a later Editor Options accept could save.
pub fn show_hotkey_editor_modally(
    base_directory: PathBuf,
    target: MenuTarget,
    host: &mut impl HotkeyEditorModalHost,
) {
    let mut dialog = Window::create(base_directory, target);
    let _ = host.show_hotkey_editor(&mut dialog);
}

/// Rejects an exact duplicate non-empty shortcut. This ports Ghidra function
/// `FUN_01b795f0` at `0x01B795F0`.
///
/// # Errors
///
/// Returns the conflicting shortcut for presentation in a modal warning.
pub fn validate_unique_shortcut(
    proposed: &str,
    mappings: &[ShortcutMapping],
) -> Result<(), DuplicateShortcut> {
    if !proposed.is_empty() && mappings.iter().any(|mapping| mapping.shortcut == proposed) {
        return Err(DuplicateShortcut {
            shortcut: proposed.to_owned(),
        });
    }
    Ok(())
}

/// Recursively applies existing shortcut keys to menu descendants. This ports
/// Ghidra function `FUN_01b76f80` at `0x01B76F80`.
///
/// # Errors
///
/// Returns the first INI adapter error. Earlier assignments are not rolled
/// back.
pub fn apply_existing_shortcuts<Store: HotkeyIni>(
    store: &mut Store,
    path: &Path,
    section: &str,
    root: &mut MenuItem,
) -> Result<(), Store::Error> {
    for child in &mut root.children {
        if store.contains_key(path, section, &child.stable_name)? {
            child.shortcut = store.read(path, section, &child.stable_name, "")?;
        }
        apply_existing_shortcuts(store, path, section, child)?;
    }
    Ok(())
}

/// Opens the base-directory hotkey file and applies it to each menu root. This
/// ports Ghidra function `FUN_01b770b0` at `0x01B770B0`.
///
/// # Errors
///
/// Returns the first INI adapter error. Earlier menu assignments are not
/// rolled back.
pub fn reload_hotkeys<Store: HotkeyIni>(
    target: &mut MenuTarget,
    base_directory: &Path,
    store: &mut Store,
    sections: &impl SectionNames,
) -> Result<(), Store::Error> {
    let path = base_directory.join(HOTKEYS_FILE);
    for root in &mut target.roots {
        let section = sections.current(&target.stable_name, &root.stable_name);
        apply_existing_shortcuts(store, &path, &section, root)?;
    }
    Ok(())
}

#[cfg(test)]
mod hotkey_editor_tests;
