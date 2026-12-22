use super::*;

#[derive(Debug)]
struct Store {
    lists: StoredLists,
    writes: Vec<(ManagerMode, String)>,
    write_result: bool,
}

#[derive(Debug, Default)]
struct Registry {
    opens: usize,
    open_result: bool,
    writes: Vec<(String, String)>,
    write_error: bool,
}

impl CurrentUserRegistry for Registry {
    fn open_application_key(&mut self) -> Result<bool, ListManagerError> {
        self.opens += 1;
        Ok(self.open_result)
    }

    fn write_string(&mut self, name: &str, value: &str) -> Result<(), ListManagerError> {
        if self.write_error {
            return Err(ListManagerError::Storage("write failed".to_owned()));
        }
        self.writes.push((name.to_owned(), value.to_owned()));
        Ok(())
    }
}

impl RegistryListStore for Store {
    fn load_all(&mut self) -> Result<StoredLists, ListManagerError> {
        Ok(self.lists.clone())
    }

    fn write_list(
        &mut self,
        mode: ManagerMode,
        serialized: &str,
    ) -> Result<bool, ListManagerError> {
        self.writes.push((mode, serialized.to_owned()));
        Ok(self.write_result)
    }
}

fn store() -> Store {
    Store {
        lists: StoredLists {
            projects: "Alpha,Beta".to_owned(),
            workspaces: "C:/One,C:/Two".to_owned(),
        },
        writes: Vec::new(),
        write_result: true,
    }
}

#[test]
fn add_rejects_only_empty_and_exact_duplicates() {
    let mut manager = WorkingListManager::default();
    assert!(!manager.add(""));
    assert!(manager.add("Alpha"));
    assert!(!manager.add("Alpha"));
    assert!(manager.add("alpha"));
    assert!(manager.add("  spaced  "));
    assert_eq!(manager.items(), ["Alpha", "alpha", "  spaced  "]);
}

#[test]
fn remove_requires_a_selected_synchronized_row() {
    let mut manager = WorkingListManager::default();
    manager.add("Alpha");
    manager.add("Beta");
    assert!(!manager.remove_selected(None).expect("no selection"));
    assert!(manager.remove_selected(Some(0)).expect("remove"));
    assert_eq!(manager.items(), ["Beta"]);
    assert_eq!(
        manager.remove_selected(Some(5)),
        Err(ListManagerError::SelectionOutOfSync)
    );
}

#[test]
fn mode_configuration_and_show_load_the_matching_registry_list() {
    let mut store = store();
    let mut manager = WorkingListManager::default();
    manager.configure(ManagerMode::Projects, "Manage Projects");
    manager.load_on_show(&mut store).expect("projects");
    assert_eq!(manager.caption(), "Manage Projects");
    assert_eq!(manager.items(), ["Alpha", "Beta"]);

    manager.configure(ManagerMode::Workspaces, "Manage Workspaces");
    manager.load_on_show(&mut store).expect("workspaces");
    assert_eq!(manager.items(), ["C:/One", "C:/Two"]);
}

#[test]
fn accepted_persist_serializes_the_full_list_and_writes_even_when_unchanged() {
    let mut store = store();
    let mut manager = WorkingListManager::default();
    manager.configure(ManagerMode::Projects, "Manage Projects");
    manager.load_on_show(&mut store).expect("load");
    manager.add("quoted\"name");
    let outcome = manager.persist_accepted(&mut store).expect("persist");
    assert_eq!(outcome.serialized, "Alpha,Beta,quoted\"name");
    assert!(outcome.persisted);
    assert!(manager.accepted());
    assert_eq!(
        store.writes,
        [(ManagerMode::Projects, "Alpha,Beta,quoted\"name".to_owned())]
    );
}

#[test]
fn registry_writer_removes_all_quotes_and_selects_mode_specific_value() {
    for (mode, expected_name) in [
        (ManagerMode::Projects, PROJECT_REGISTRY_VALUE),
        (ManagerMode::Workspaces, WORKSPACE_REGISTRY_VALUE),
    ] {
        let mut registry = Registry {
            open_result: true,
            ..Registry::default()
        };
        assert!(
            write_managed_list_to_registry(&mut registry, "one,\"two\",quo\"ted", mode,)
                .expect("registry write")
        );
        assert_eq!(registry.opens, 1);
        assert_eq!(
            registry.writes,
            [(expected_name.to_owned(), "one,two,quoted".to_owned())]
        );
    }
}

#[test]
fn registry_open_failure_skips_the_write_without_an_error() {
    let mut registry = Registry::default();
    assert!(
        !write_managed_list_to_registry(&mut registry, "project", ManagerMode::Projects,)
            .expect("skipped write")
    );
    assert_eq!(registry.opens, 1);
    assert!(registry.writes.is_empty());
}

#[test]
fn registry_write_error_propagates_without_retry() {
    let mut registry = Registry {
        open_result: true,
        write_error: true,
        ..Registry::default()
    };
    assert!(
        write_managed_list_to_registry(&mut registry, "project", ManagerMode::Projects,).is_err()
    );
    assert_eq!(registry.opens, 1);
    assert!(registry.writes.is_empty());
}

#[test]
fn accepted_modal_state_does_not_depend_on_registry_write_success() {
    let mut store = store();
    store.write_result = false;
    let mut manager = WorkingListManager::default();
    let outcome = manager.persist_accepted(&mut store).expect("skipped write");
    assert!(!outcome.persisted);
    assert!(manager.accepted());
}

#[test]
fn empty_stored_value_loads_as_an_empty_list() {
    let mut store = Store {
        lists: StoredLists::default(),
        writes: Vec::new(),
        write_result: true,
    };
    let mut manager = WorkingListManager::default();
    manager.load_on_show(&mut store).expect("empty list");
    assert!(manager.items().is_empty());
}
