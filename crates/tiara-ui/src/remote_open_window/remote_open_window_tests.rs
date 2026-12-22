use super::*;

#[derive(Debug)]
struct TestAdapter {
    prerequisites: bool,
    folder_results: Vec<Result<RemoteFetch<Vec<RemoteFolderRecord>>, String>>,
    file_results: Vec<Result<RemoteFetch<Vec<RemoteFileRow>>, String>>,
    preview_result: Result<RemoteFetch<PathBuf>, String>,
    schematic_result: Result<RemoteFetch<PathBuf>, String>,
    folder_calls: Vec<FolderListRequest>,
    file_calls: Vec<FileListRequest>,
    preview_requests: Vec<PreviewRequest>,
    schematic_requests: Vec<SchematicRequest>,
}

impl Default for TestAdapter {
    fn default() -> Self {
        Self {
            prerequisites: true,
            folder_results: Vec::new(),
            file_results: Vec::new(),
            preview_result: Ok(RemoteFetch::Unavailable),
            schematic_result: Ok(RemoteFetch::Unavailable),
            folder_calls: Vec::new(),
            file_calls: Vec::new(),
            preview_requests: Vec::new(),
            schematic_requests: Vec::new(),
        }
    }
}

impl RemoteOpenAdapter for TestAdapter {
    fn prerequisites_available(&mut self) -> bool {
        self.prerequisites
    }

    fn load_folders(
        &mut self,
        request: &FolderListRequest,
    ) -> Result<RemoteFetch<Vec<RemoteFolderRecord>>, String> {
        self.folder_calls.push(request.clone());
        self.folder_results.remove(0)
    }

    fn load_files(
        &mut self,
        request: &FileListRequest,
    ) -> Result<RemoteFetch<Vec<RemoteFileRow>>, String> {
        self.file_calls.push(request.clone());
        self.file_results.remove(0)
    }

    fn download_preview(
        &mut self,
        request: &PreviewRequest,
    ) -> Result<RemoteFetch<PathBuf>, String> {
        self.preview_requests.push(request.clone());
        self.preview_result.clone()
    }

    fn download_schematic(
        &mut self,
        request: &SchematicRequest,
    ) -> Result<RemoteFetch<PathBuf>, String> {
        self.schematic_requests.push(request.clone());
        self.schematic_result.clone()
    }
}

#[test]
fn list_and_report_commands_change_presentation_only() {
    let mut window = window();
    let rows = window.file_rows.clone();
    let preview = window.preview_path.clone();

    window.show_list();
    assert_eq!(window.presentation(), ListPresentation::List);
    assert_eq!(window.file_rows, rows);
    assert_eq!(window.preview_path, preview);

    window.show_report();
    assert_eq!(window.presentation(), ListPresentation::Report);
    assert_eq!(LIST_COLUMNS, ["Name", "Size", "Date"]);
    assert_eq!(report_columns(), &REPORT_COLUMNS);
    assert_eq!(REPORT_COLUMNS.map(|column| column.width), [150, 80, 140]);
}

#[test]
fn iced_messages_stage_remote_actions_without_live_window_io() {
    let mut window = window();
    let root = window.root_folders()[0];

    drop(window.update(Message::ShowList));
    assert_eq!(window.presentation(), ListPresentation::List);

    drop(window.update(Message::FolderSelected(Some(root))));
    assert_eq!(
        window.pending_action(),
        Some(PendingRemoteAction::LoadFolder(root))
    );

    drop(window.update(Message::FileSelected(Some(0))));
    assert_eq!(
        window.pending_action(),
        Some(PendingRemoteAction::RefreshPreview)
    );

    drop(window.update(Message::Accept));
    assert_eq!(window.modal_state(), ModalState::Accepted);
}

#[test]
fn missing_folder_selection_is_a_noop() {
    let mut window = window();
    let before = window.clone();
    let mut adapter = TestAdapter::default();

    let outcome = window
        .select_remote_folder(None, &mut adapter)
        .expect("missing selection must succeed");

    assert_eq!(outcome, None);
    assert_eq!(window, before);
    assert!(adapter.folder_calls.is_empty());
    assert!(adapter.file_calls.is_empty());
}

#[test]
fn repeated_root_load_uses_existing_nodes_without_service_request() {
    let mut window = window();
    let roots = window.root_folders.clone();
    let mut adapter = TestAdapter::default();

    let loaded = window
        .load_remote_folders(None, &mut adapter)
        .expect("root shortcut must succeed");

    assert!(loaded);
    assert_eq!(window.root_folders, roots);
    assert!(adapter.folder_calls.is_empty());
}

#[test]
fn first_folder_click_loads_children_and_files_then_clears_preview() {
    let mut window = window();
    let root = window.root_folders()[0];
    let mut adapter = TestAdapter {
        folder_results: vec![Ok(RemoteFetch::Available(vec![folder_with_parent(
            "Child",
            "root/child",
            "root",
        )]))],
        file_results: vec![Ok(RemoteFetch::Available(vec![file("new.tsc")]))],
        ..TestAdapter::default()
    };

    let outcome = window
        .select_remote_folder(Some(root), &mut adapter)
        .expect("folder load must succeed");

    assert_eq!(
        outcome,
        Some(FolderLoadOutcome {
            child_folders_available: true,
            files_available: true,
        })
    );
    assert_eq!(window.folder(root).expect("root exists").children.len(), 1);
    assert_eq!(
        window.folder(root).expect("root exists").load_state,
        FolderLoadState::Loaded
    );
    assert_eq!(window.file_rows(), [file("new.tsc")]);
    assert_eq!(window.preview_path(), None);
}

#[test]
fn unavailable_child_load_is_marked_and_not_retried() {
    let mut window = window();
    let root = window.root_folders()[0];
    let mut adapter = TestAdapter {
        folder_results: vec![Ok(RemoteFetch::Unavailable)],
        file_results: vec![Ok(RemoteFetch::Unavailable), Ok(RemoteFetch::Unavailable)],
        ..TestAdapter::default()
    };

    window
        .select_remote_folder(Some(root), &mut adapter)
        .expect("handled failure must succeed");
    window
        .select_remote_folder(Some(root), &mut adapter)
        .expect("second click must succeed");

    assert_eq!(adapter.folder_calls.len(), 1);
    assert_eq!(adapter.folder_calls[0].parent_path.as_deref(), Some("root"));
    assert_eq!(adapter.folder_calls[0].endpoint, AJAX_ENDPOINT);
    assert_eq!(adapter.folder_calls[0].operation, FOLDER_OPERATION);
    assert_eq!(
        adapter
            .file_calls
            .iter()
            .map(|request| request.folder_path.as_str())
            .collect::<Vec<_>>(),
        ["root", "root"]
    );
    assert_eq!(adapter.file_calls[0].operation, FILE_OPERATION);
    assert_eq!(adapter.file_calls[0].rooted_folder_key, "EXAMPLESROOT|root");
}

#[test]
fn unavailable_file_load_clears_rows_but_preserves_preview() {
    let mut window = window();
    let root = window.root_folders()[0];
    let old_preview = window.preview_path.clone();
    let mut adapter = TestAdapter {
        folder_results: vec![Ok(RemoteFetch::Available(Vec::new()))],
        file_results: vec![Ok(RemoteFetch::Unavailable)],
        ..TestAdapter::default()
    };

    window
        .select_remote_folder(Some(root), &mut adapter)
        .expect("handled failure must succeed");

    assert!(window.file_rows().is_empty());
    assert_eq!(window.preview_path, old_preview);
}

#[test]
fn child_adapter_exception_stops_before_mark_and_file_load() {
    let mut window = window();
    let root = window.root_folders()[0];
    let mut adapter = TestAdapter {
        folder_results: vec![Err("transport".to_owned())],
        ..TestAdapter::default()
    };

    let error = window
        .select_remote_folder(Some(root), &mut adapter)
        .expect_err("exception must propagate");

    assert_eq!(error, "transport");
    assert_eq!(
        window.folder(root).expect("root exists").load_state,
        FolderLoadState::NotLoaded
    );
    assert!(adapter.file_calls.is_empty());
}

#[test]
fn preview_requires_complete_selection_and_uses_current_size() {
    let mut window = window();
    let mut adapter = TestAdapter {
        preview_result: Ok(RemoteFetch::Available(PathBuf::from("preview.gif"))),
        ..TestAdapter::default()
    };

    assert!(
        !window
            .download_selected_preview(&mut adapter)
            .expect("missing selection must succeed")
    );
    assert!(adapter.preview_requests.is_empty());

    select_first_file(&mut window);
    window.preview_width = 320;
    window.preview_height = 200;
    assert!(
        window
            .refresh_preview_for_file_click(&mut adapter)
            .expect("preview must succeed")
    );

    let request = &adapter.preview_requests[0];
    assert_eq!(request.endpoint, PREVIEW_ENDPOINT);
    assert_eq!(request.selection_parameter, SELECTION_PARAMETER);
    assert_eq!(request.selection.folder_path, "root");
    assert_eq!(request.selection.file_name, "example.tsc");
    assert_eq!(
        request.rooted_selection_key,
        "EXAMPLESROOT|root|example.tsc"
    );
    assert_eq!((request.width, request.height), (320, 200));
    assert_eq!(window.preview_path(), Some(Path::new("preview.gif")));
}

#[test]
fn splitter_and_panel_layout_events_share_preview_refresh() -> Result<(), String> {
    let mut window = window();
    select_first_file(&mut window);
    window.preview_width = 320;
    window.preview_height = 180;
    let mut adapter = TestAdapter {
        preview_result: Ok(RemoteFetch::Available(PathBuf::from("preview.gif"))),
        ..TestAdapter::default()
    };

    assert!(window.right_splitter_moved(&mut adapter)?);
    assert!(window.right_panel_resized(&mut adapter)?);
    assert_eq!(adapter.preview_requests.len(), 2);
    assert!(
        adapter
            .preview_requests
            .iter()
            .all(|request| request.width == 320 && request.height == 180)
    );
    Ok(())
}

#[test]
fn unavailable_preview_preserves_existing_picture() {
    let mut window = window();
    select_first_file(&mut window);
    let old_preview = window.preview_path.clone();
    let mut adapter = TestAdapter::default();

    assert!(
        !window
            .download_selected_preview(&mut adapter)
            .expect("missing output must succeed")
    );

    assert_eq!(window.preview_path, old_preview);
}

#[test]
fn accept_requires_both_folder_and_file_selections() {
    let mut window = window();

    assert!(!window.accept_if_selection_complete());
    assert_eq!(window.selected_remote_key(), "");
    assert_eq!(window.modal_state(), ModalState::Open);

    select_first_file(&mut window);
    assert_eq!(window.selected_remote_key(), "root|example.tsc");
    assert!(window.accept_if_selection_complete());
    assert_eq!(window.modal_state(), ModalState::Accepted);
}

#[test]
fn workflow_stops_before_window_when_prerequisite_fails() {
    let mut adapter = TestAdapter {
        prerequisites: false,
        ..TestAdapter::default()
    };
    let mut shown = false;

    let result = open_remote_schematic(&mut adapter, |_| {
        shown = true;
        None
    })
    .expect("prerequisite rejection must succeed");

    assert_eq!(result, None);
    assert!(!shown);
    assert!(adapter.folder_calls.is_empty());
}

#[test]
fn workflow_cancel_does_not_download_schematic() {
    let mut adapter = TestAdapter {
        folder_results: vec![Ok(RemoteFetch::Available(vec![folder("Root", "root")]))],
        ..TestAdapter::default()
    };

    let result =
        open_remote_schematic(&mut adapter, |_| None).expect("dialog cancellation must succeed");

    assert_eq!(result, None);
    assert!(adapter.schematic_requests.is_empty());
}

#[test]
fn accepted_workflow_downloads_derived_schematic_file_name() {
    let mut adapter = TestAdapter {
        folder_results: vec![Ok(RemoteFetch::Available(vec![folder("Root", "root")]))],
        schematic_result: Ok(RemoteFetch::Available(PathBuf::from("cache/example.tsc"))),
        ..TestAdapter::default()
    };

    let result = open_remote_schematic(&mut adapter, |_| {
        Some(RemoteSelection {
            folder_path: "root/examples".to_owned(),
            file_name: "folder/example.tsc".to_owned(),
        })
    })
    .expect("accepted download must succeed");

    assert_eq!(result, Some(PathBuf::from("cache/example.tsc")));
    assert_eq!(adapter.schematic_requests.len(), 1);
    let request = &adapter.schematic_requests[0];
    assert_eq!(request.endpoint, SCHEMATIC_ENDPOINT);
    assert_eq!(request.selection_parameter, SELECTION_PARAMETER);
    assert_eq!(
        request.rooted_selection_key,
        "EXAMPLESROOT|root/examples|folder/example.tsc"
    );
    assert_eq!(request.destination_file_name, "example.tsc");
}

#[test]
fn folder_xml_parser_preserves_document_order_and_parent_paths() {
    let records = parse_remote_folder_xml(
        r#"<folders><folder name="Analog" path="root/analog" parent="root"/><group><folder name="Digital" path="root/digital" parent="root"/></group></folders>"#,
        "path",
    )
    .expect("folder XML must parse");

    assert_eq!(
        records,
        [
            RemoteFolderRecord {
                name: "Analog".to_owned(),
                path: "root/analog".to_owned(),
                parent_path: "root".to_owned(),
            },
            RemoteFolderRecord {
                name: "Digital".to_owned(),
                path: "root/digital".to_owned(),
                parent_path: "root".to_owned(),
            },
        ]
    );
}

#[test]
fn file_xml_parser_maps_name_size_and_date_to_rows() {
    let rows = parse_remote_file_xml(
        r#"<files><file name="one.tsc" size="12 KB" date="2026-08-20"/><file name="two.tsc" size="8 KB" date="2026-08-19"/></files>"#,
    )
    .expect("file XML must parse");

    assert_eq!(
        rows[0],
        RemoteFileRow {
            name: "one.tsc".to_owned(),
            size: "12 KB".to_owned(),
            date: "2026-08-20".to_owned(),
        }
    );
    assert_eq!(rows[1].name, "two.tsc");
}

#[test]
fn invalid_remote_xml_reports_parser_context() {
    let folder_error =
        parse_remote_folder_xml("<folders>", "path").expect_err("invalid folder XML must fail");
    let file_error = parse_remote_file_xml("<files>").expect_err("invalid file XML must fail");

    assert!(folder_error.starts_with("Invalid remote folder XML:"));
    assert!(file_error.starts_with("Invalid remote file XML:"));
}

fn window() -> Window {
    let mut window = Window::new(vec![folder("Root", "root")]);
    window.file_rows = vec![file("example.tsc")];
    window.preview_path = Some(PathBuf::from("old-preview.gif"));
    window
}

fn select_first_file(window: &mut Window) {
    window.selected_folder = window.root_folders.first().copied();
    window.selected_file = Some(0);
}

fn folder(name: &str, path: &str) -> RemoteFolderRecord {
    folder_with_parent(name, path, "")
}

fn folder_with_parent(name: &str, path: &str, parent_path: &str) -> RemoteFolderRecord {
    RemoteFolderRecord {
        name: name.to_owned(),
        path: path.to_owned(),
        parent_path: parent_path.to_owned(),
    }
}

fn file(name: &str) -> RemoteFileRow {
    RemoteFileRow {
        name: name.to_owned(),
        size: "1 KB".to_owned(),
        date: "2026-08-20".to_owned(),
    }
}
