use super::*;
use std::cell::Cell;
use std::rc::Rc;
use tiara_core::elf_project_lists::StoredLists;

struct Store(StoredLists);

impl RegistryListStore for Store {
    fn load_all(&mut self) -> Result<StoredLists, ListManagerError> {
        Ok(self.0.clone())
    }

    fn write_list(
        &mut self,
        _mode: ManagerMode,
        _serialized: &str,
    ) -> Result<bool, ListManagerError> {
        Ok(true)
    }
}

struct Runner {
    expected_mode: ManagerMode,
    result: ModalResult,
    drops: Rc<Cell<u32>>,
}

impl ManagerDialogRunner for Runner {
    fn show_modal(&mut self, mode: ManagerMode) -> ModalResult {
        assert_eq!(mode, self.expected_mode);
        self.result.clone()
    }
}

impl Drop for Runner {
    fn drop(&mut self) {
        self.drops.set(self.drops.get() + 1);
    }
}

#[test]
fn iced_update_stages_add_and_remove_without_registry_write() {
    let mut window = Window::default();
    window.configure(ManagerMode::Projects, "Manage Projects");
    window
        .show(&mut Store(StoredLists {
            projects: "One,Two".to_owned(),
            workspaces: String::new(),
        }))
        .expect("show");
    let _ = window.update(Message::NewItemChanged("Three".to_owned()));
    let _ = window.update(Message::Add);
    assert_eq!(window.manager().items(), ["One", "Two", "Three"]);
    let _ = window.update(Message::SelectionChanged("Two".to_owned()));
    let _ = window.update(Message::Remove);
    assert_eq!(window.manager().items(), ["One", "Three"]);
}

#[test]
fn project_launcher_refreshes_only_after_acceptance_and_drops_runner() {
    let drops = Rc::new(Cell::new(0));
    let mut parent = ParentLists {
        projects: vec!["Old project".to_owned()],
        workspaces: vec!["Kept workspace".to_owned()],
    };
    assert!(!manage_projects(
        &mut parent,
        Runner {
            expected_mode: ManagerMode::Projects,
            result: ModalResult {
                accepted: false,
                items: vec!["Discarded".to_owned()],
            },
            drops: Rc::clone(&drops),
        },
    ));
    assert_eq!(parent.projects, ["Old project"]);
    assert_eq!(drops.get(), 1);

    assert!(manage_projects(
        &mut parent,
        Runner {
            expected_mode: ManagerMode::Projects,
            result: ModalResult {
                accepted: true,
                items: vec!["New project".to_owned()],
            },
            drops: Rc::clone(&drops),
        },
    ));
    assert_eq!(parent.projects, ["New project"]);
    assert_eq!(parent.workspaces, ["Kept workspace"]);
    assert_eq!(drops.get(), 2);
}

#[test]
fn workspace_launcher_refreshes_only_workspace_items() {
    let drops = Rc::new(Cell::new(0));
    let mut parent = ParentLists {
        projects: vec!["Kept project".to_owned()],
        workspaces: vec!["Old workspace".to_owned()],
    };
    assert!(manage_workspaces(
        &mut parent,
        Runner {
            expected_mode: ManagerMode::Workspaces,
            result: ModalResult {
                accepted: true,
                items: vec!["New workspace".to_owned()],
            },
            drops,
        },
    ));
    assert_eq!(parent.projects, ["Kept project"]);
    assert_eq!(parent.workspaces, ["New workspace"]);
}
