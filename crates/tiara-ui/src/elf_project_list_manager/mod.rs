//! Iced and modal-host adapters for the shared ELF list manager.

use iced::widget::{button, column, pick_list, row, text_input};
use iced::{Element, Task};
use tiara_core::elf_project_lists::{
    ListManagerError, ManagerMode, RegistryListStore, WorkingListManager,
};

pub const LIBRARY_EVALUATION: &str = "iced supplies the temporary edit controls and message flow. The core model uses std collections and strings. Registry access and modal construction remain narrow host traits because the application-owned HKCU path and window owner are not recoverable library concerns; owned runners map normal modal destruction to Rust RAII.";

#[derive(Debug, Clone)]
pub enum Message {
    NewItemChanged(String),
    SelectionChanged(String),
    Add,
    Remove,
}

#[derive(Debug, Default)]
pub struct Window {
    manager: WorkingListManager,
    new_item: String,
    selection: Option<String>,
    last_error: Option<String>,
}

impl Window {
    #[must_use]
    pub const fn manager(&self) -> &WorkingListManager {
        &self.manager
    }

    pub fn configure(&mut self, mode: ManagerMode, caption: &str) {
        self.manager.configure(mode, caption);
    }

    /// Ports Ghidra `FUN_015e5590` at `0x015E5590`.
    ///
    /// The recovered form-show handler delegates directly to the list reload.
    ///
    /// # Errors
    ///
    /// Returns the registry host error without changing the working list.
    pub fn show(&mut self, store: &mut impl RegistryListStore) -> Result<(), ListManagerError> {
        self.manager.load_on_show(store)
    }

    /// # Errors
    ///
    /// Returns the registry host error. A normal skipped write still accepts.
    pub fn accept(&mut self, store: &mut impl RegistryListStore) -> Result<bool, ListManagerError> {
        self.manager.persist_accepted(store).map(|_| true)
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::NewItemChanged(value) => self.new_item = value,
            Message::SelectionChanged(value) => self.selection = Some(value),
            Message::Add => {
                self.manager.add(&self.new_item);
            }
            Message::Remove => {
                let selected = self.selection.as_ref().and_then(|selected| {
                    self.manager
                        .items()
                        .iter()
                        .position(|item| item == selected)
                });
                if let Err(error) = self.manager.remove_selected(selected) {
                    self.last_error = Some(error.to_string());
                }
            }
        }
        Task::none()
    }

    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        let choices = self.manager.items().to_vec();
        column![
            self.manager.caption(),
            pick_list(choices, self.selection.clone(), Message::SelectionChanged),
            row![
                text_input("New item", &self.new_item).on_input(Message::NewItemChanged),
                button("Add").on_press(Message::Add),
                button("Remove").on_press(Message::Remove),
            ]
            .spacing(8),
        ]
        .spacing(8)
        .into()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModalResult {
    pub accepted: bool,
    pub items: Vec<String>,
}

pub trait ManagerDialogRunner {
    fn show_modal(&mut self, mode: ManagerMode) -> ModalResult;
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ParentLists {
    pub projects: Vec<String>,
    pub workspaces: Vec<String>,
}

/// Ports Ghidra `FUN_015e5f30` at `0x015E5F30`.
#[must_use]
pub fn manage_projects(parent: &mut ParentLists, runner: impl ManagerDialogRunner) -> bool {
    run_manager(parent, ManagerMode::Projects, runner)
}

/// Ports Ghidra `FUN_015e5fa0` at `0x015E5FA0`.
#[must_use]
pub fn manage_workspaces(parent: &mut ParentLists, runner: impl ManagerDialogRunner) -> bool {
    run_manager(parent, ManagerMode::Workspaces, runner)
}

fn run_manager(
    parent: &mut ParentLists,
    mode: ManagerMode,
    mut runner: impl ManagerDialogRunner,
) -> bool {
    let result = runner.show_modal(mode);
    if result.accepted {
        match mode {
            ManagerMode::Projects => parent.projects = result.items,
            ManagerMode::Workspaces => parent.workspaces = result.items,
        }
    }
    result.accepted
}

#[cfg(test)]
mod elf_project_list_manager_tests;
