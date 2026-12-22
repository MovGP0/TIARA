use super::*;

#[test]
fn accept_captures_all_four_edits_without_validation() {
    let mut window = Window {
        source_folder: "source".to_owned(),
        circuit_folders: "one,two".to_owned(),
        source_prefix: "old".to_owned(),
        target_prefixes: "new1,new2".to_owned(),
        ..Window::default()
    };

    window.capture_clone_test_bench_inputs();

    assert_eq!(
        window.accepted_request,
        Some(CloneTestBenchRequest {
            source_folder: "source".to_owned(),
            circuit_folders: "one,two".to_owned(),
            source_prefix: "old".to_owned(),
            target_prefixes: "new1,new2".to_owned(),
        })
    );
}

#[test]
fn folder_selection_updates_only_after_acceptance() {
    let mut window = Window {
        source_folder: "source".to_owned(),
        circuit_folders: "circuits".to_owned(),
        ..Window::default()
    };

    let _none = window.update(Message::SourceFolderSelected(None));
    assert_eq!(window.source_folder, "source");
    let _some = window.update(Message::CircuitFolderSelected(Some(PathBuf::from("new"))));
    assert_eq!(window.source_folder, "source");
    assert_eq!(window.circuit_folders, "new");
}

#[test]
fn comma_text_quotes_paths_and_preserves_order() -> Result<(), String> {
    let serialized = serialize_comma_text(["first path", "second,path", "third"])?;

    assert_eq!(serialized, "first path,\"second,path\",third");
    Ok(())
}

#[test]
fn show_and_close_exchange_only_source_folder_settings() {
    let mut window = Window::default();
    window.load_clone_test_bench_settings(&StoredSettings {
        source_folder: "saved".to_owned(),
    });
    window.source_folder = "changed".to_owned();

    let stored = window.persist_source_folder_on_close();

    assert_eq!(stored.source_folder, "changed");
    assert!(!window.settings_loaded);
}

#[test]
fn update_routes_every_clone_test_bench_message() {
    let mut window = Window::default();

    let _task = window.update(Message::SourceFolderChanged("source".to_owned()));
    let _task = window.update(Message::CircuitFoldersChanged("one,two".to_owned()));
    let _task = window.update(Message::SourcePrefixChanged("old".to_owned()));
    let _task = window.update(Message::TargetPrefixesChanged("new1,new2".to_owned()));
    let _task = window.update(Message::SourceFolderSelected(Some(PathBuf::from(
        "selected-source",
    ))));
    let _task = window.update(Message::CircuitFolderSelected(None));
    let _task = window.update(Message::CircuitFoldersImported(Ok(Some(
        "imported-one,imported-two".to_owned(),
    ))));
    let _task = window.update(Message::CircuitFoldersImported(Ok(None)));
    let _task = window.update(Message::CircuitFoldersImported(Err(
        "import failed".to_owned()
    )));
    let _task = window.update(Message::BrowseSourceFolder);
    let _task = window.update(Message::BrowseCircuitFolder);
    let _task = window.update(Message::ImportCircuitFolders);
    let _task = window.update(Message::Accept);
    let _task = window.update(Message::Cancel);
    let _task = window.update(Message::Help);

    assert_eq!(window.source_folder, "selected-source");
    assert_eq!(window.circuit_folders, "imported-one,imported-two");
    assert_eq!(window.source_prefix, "old");
    assert_eq!(window.target_prefixes, "new1,new2");
    assert_eq!(window.last_error.as_deref(), Some("import failed"));
    assert_eq!(
        window.accepted_request,
        Some(CloneTestBenchRequest {
            source_folder: "selected-source".to_owned(),
            circuit_folders: "imported-one,imported-two".to_owned(),
            source_prefix: "old".to_owned(),
            target_prefixes: "new1,new2".to_owned(),
        })
    );

    let _view = window.view();
}
