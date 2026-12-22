//! Iced modal state for Digital Signal Generator load and save choices.
//!
//! The existing `rfd` dependency is the maintained native file-picker mapping.
//! This module returns typed picker requests and completion actions so update
//! tests do not require a live window or filesystem.

use std::path::{Path, PathBuf};

const LEGACY_PATH_BYTES: usize = 0x50;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogCaller {
    DialogSelf,
    GeneratorWindow,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegacyDialogPath(String);

impl LegacyDialogPath {
    #[must_use]
    pub fn from_path(path: &Path) -> Self {
        let lowercase = path.to_string_lossy().to_ascii_lowercase();
        let mut end = lowercase.len().min(LEGACY_PATH_BYTES);
        while !lowercase.is_char_boundary(end) {
            end -= 1;
        }
        Self(lowercase[..end].to_owned())
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickerKind {
    SaveDefinition,
    SaveSamples,
    LoadDefinition,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DialogAction {
    OpenSave,
    OpenLoad,
    RequestPicker(PickerKind),
    SaveDefinition(LegacyDialogPath),
    SaveSamples(LegacyDialogPath),
    TransferToTina,
    LoadDefinition(LegacyDialogPath),
    ReloadFromTina,
    CloseSave,
    CloseLoadAndRefresh,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveDialogState {
    pub selected_index: i32,
    caller: DialogCaller,
    pending_picker: Option<PickerKind>,
    remembered_path: Option<LegacyDialogPath>,
}

impl Default for SaveDialogState {
    fn default() -> Self {
        Self::on_create()
    }
}

impl SaveDialogState {
    /// Reimplements Ghidra function `FUN_01509c50` at `0x01509C50`.
    ///
    /// The recovered `OnCreate` handler stores its sender as the initial
    /// caller. Rust records that temporary self-reference as a typed state
    /// instead of creating a raw self pointer. The generator opener replaces
    /// it before the modal dialog is shown. Rust ownership and iced state are
    /// sufficient for this adapter, so no additional crate is required.
    #[must_use]
    pub const fn on_create() -> Self {
        Self {
            selected_index: 0,
            caller: DialogCaller::DialogSelf,
            pending_picker: None,
            remembered_path: None,
        }
    }

    pub const fn attach_generator_window(&mut self) {
        self.caller = DialogCaller::GeneratorWindow;
    }

    /// Reimplements Ghidra function `FUN_01509840` at `0x01509840`.
    ///
    /// Index zero requests a `.dsg` path, index one requests a `.dgb` path,
    /// and every other index transfers to Tina generators immediately.
    #[must_use]
    pub const fn accept(&mut self) -> DialogAction {
        let picker = match self.selected_index {
            0 => PickerKind::SaveDefinition,
            1 => PickerKind::SaveSamples,
            _ => return DialogAction::TransferToTina,
        };
        self.pending_picker = Some(picker);
        DialogAction::RequestPicker(picker)
    }

    #[must_use]
    pub fn picker_completed(&mut self, path: Option<PathBuf>) -> DialogAction {
        let Some(picker) = self.pending_picker.take() else {
            return DialogAction::CloseSave;
        };
        let Some(path) = path else {
            return DialogAction::CloseSave;
        };
        let path = LegacyDialogPath::from_path(&path);
        self.remembered_path = Some(path.clone());
        match picker {
            PickerKind::SaveDefinition => DialogAction::SaveDefinition(path),
            PickerKind::SaveSamples => DialogAction::SaveSamples(path),
            PickerKind::LoadDefinition => DialogAction::CloseSave,
        }
    }

    /// Reimplements Ghidra function `FUN_01509c40` at `0x01509C40`.
    ///
    /// Cancel closes the modal state without inspecting or executing a target.
    #[must_use]
    pub const fn cancel() -> DialogAction {
        DialogAction::CloseSave
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadDialogState {
    pub selected_index: i32,
    caller: DialogCaller,
    pending_picker: bool,
    remembered_path: Option<LegacyDialogPath>,
}

impl Default for LoadDialogState {
    fn default() -> Self {
        Self::on_create()
    }
}

impl LoadDialogState {
    /// Reimplements Ghidra function `FUN_0150a4e0` at `0x0150A4E0`.
    ///
    /// The recovered `OnCreate` handler stores its sender as the initial
    /// caller. This typed state replaces the temporary raw self pointer. The
    /// generator opener replaces it before the modal dialog is shown. Rust
    /// ownership and iced state require no additional crate.
    #[must_use]
    pub const fn on_create() -> Self {
        Self {
            selected_index: 0,
            caller: DialogCaller::DialogSelf,
            pending_picker: false,
            remembered_path: None,
        }
    }

    pub const fn attach_generator_window(&mut self) {
        self.caller = DialogCaller::GeneratorWindow;
    }

    /// Reimplements Ghidra function `FUN_0150a2c0` at `0x0150A2C0`.
    ///
    /// Exact index zero requests a `.dsg` file. Every nonzero index reloads the
    /// borrowed target from its current Tina generator immediately.
    #[must_use]
    pub const fn accept(&mut self) -> DialogAction {
        if self.selected_index != 0 {
            return DialogAction::ReloadFromTina;
        }
        self.pending_picker = true;
        DialogAction::RequestPicker(PickerKind::LoadDefinition)
    }

    #[must_use]
    pub fn picker_completed(&mut self, path: Option<PathBuf>) -> DialogAction {
        if !self.pending_picker {
            return DialogAction::CloseLoadAndRefresh;
        }
        self.pending_picker = false;
        let Some(path) = path else {
            return DialogAction::CloseLoadAndRefresh;
        };
        let path = LegacyDialogPath::from_path(&path);
        self.remembered_path = Some(path.clone());
        if path.is_empty() {
            DialogAction::CloseLoadAndRefresh
        } else {
            DialogAction::LoadDefinition(path)
        }
    }

    /// Reimplements Ghidra function `FUN_0150a4d0` at `0x0150A4D0`.
    ///
    /// The dialog itself performs no load on Cancel. Its parent still rebuilds
    /// derived data after this normal modal return.
    #[must_use]
    pub const fn cancel() -> DialogAction {
        DialogAction::CloseLoadAndRefresh
    }
}

#[cfg(test)]
#[path = "dialogs_tests.rs"]
mod dialogs_tests;
