use super::*;

#[derive(Debug, Default)]
struct TestStore {
    lines: Vec<String>,
    writes: Vec<(PathBuf, Vec<String>)>,
}

impl SourceTextStore for TestStore {
    fn load_lines(&mut self, _path: &Path) -> Result<Vec<String>, String> {
        Ok(self.lines.clone())
    }

    fn save_lines(&mut self, path: &Path, lines: &[String]) -> Result<(), String> {
        self.writes.push((path.to_owned(), lines.to_vec()));
        Ok(())
    }
}

#[derive(Debug)]
struct TestCompiler(AssemblyCompileReport);

impl AssemblyCompiler for TestCompiler {
    fn compile(
        &mut self,
        _request: &AssemblyCompileRequest,
    ) -> Result<AssemblyCompileReport, String> {
        Ok(self.0.clone())
    }
}

#[test]
fn lifecycle_applies_capabilities_show_mapping_and_owned_cleanup() {
    let mut window = window(McuFamily::Pic12);
    window.mode = InputMode::CProject;

    window.create(SelectorCapabilities {
        flowchart: false,
        kernel_image: true,
    });

    assert_eq!(window.lifecycle(), LifecycleState::Created);
    assert!(window.close_query());
    assert_eq!(
        window.enabled_actions(),
        [
            InputMode::Assembly,
            InputMode::HexAndList,
            InputMode::CProject,
            InputMode::KernelImage,
        ]
    );

    window.show();
    assert_eq!(window.lifecycle(), LifecycleState::Visible);
    assert_eq!(window.displayed_radio_index(), 2);

    window.destroy();
    assert_eq!(window.lifecycle(), LifecycleState::Destroyed);
    assert!(window.assembly_sources().is_empty());
    assert!(window.hex_files().is_empty());
    assert!(window.listing_files().is_empty());
}

#[test]
fn compact_pic_family_remaps_flowchart_radio_to_c_project() {
    let mut window = window(McuFamily::Pic12);

    window.select_input_mode(2);

    assert_eq!(window.mode(), InputMode::CProject);
    assert_eq!(window.action_group(), InputMode::CProject);
    assert_eq!(window.current_name(), NEW_ASSEMBLY_NAME);
}

#[test]
fn assembly_selection_cancel_is_noop_and_plain_selection_stages_path() {
    let mut window = window(McuFamily::Other);
    let before = window.clone();
    let mut store = TestStore::default();
    let mut compiler = TestCompiler(AssemblyCompileReport::Success);

    window
        .select_asm_file(None, false, false, &mut store, &mut compiler)
        .expect("cancel must succeed");
    assert_eq!(window, before);

    window
        .select_asm_file(
            Some(Path::new("source.asm")),
            false,
            false,
            &mut store,
            &mut compiler,
        )
        .expect("selection must succeed");
    assert_eq!(window.assembly_sources(), ["source.asm"]);
    assert!(store.writes.is_empty());
}

#[test]
fn precompile_failure_retains_assembly_and_reports_line() {
    let mut window = window(McuFamily::Other);
    let mut store = TestStore {
        lines: vec!["bad".to_owned()],
        writes: Vec::new(),
    };
    let mut compiler = TestCompiler(AssemblyCompileReport::Failure {
        message: "syntax".to_owned(),
        line: 4,
    });

    window
        .select_asm_file(
            Some(Path::new("source.asm")),
            true,
            true,
            &mut store,
            &mut compiler,
        )
        .expect("normal failure must remain in the modal");

    assert_eq!(window.assembly_sources(), ["source.asm"]);
    assert_eq!(window.last_error(), Some("Error: syntax in line 4"));
    assert_eq!(window.mode(), InputMode::Assembly);
}

#[test]
fn successful_precompile_switches_to_temporary_hex_and_listing() {
    let mut window = window(McuFamily::Other);
    let mut store = TestStore {
        lines: vec!["END".to_owned()],
        writes: Vec::new(),
    };
    let mut compiler = TestCompiler(AssemblyCompileReport::Success);

    window
        .select_asm_file(
            Some(Path::new("source.asm")),
            true,
            false,
            &mut store,
            &mut compiler,
        )
        .expect("compile must succeed");

    assert_eq!(window.mode(), InputMode::HexAndList);
    assert_eq!(
        PathBuf::from(&window.hex_files()[0]),
        PathBuf::from("temp/flash_rom.hex")
    );
    assert_eq!(
        PathBuf::from(&window.listing_files()[0]),
        PathBuf::from("temp/flash_rom.lst")
    );
    assert_eq!(store.writes[0].0, PathBuf::from("temp/flash_rom.asm"));
}

#[test]
fn file_selection_after_mode_change_clears_incompatible_staging() {
    let mut window = window(McuFamily::Other);
    window.select_input_mode(1);

    window.select_hex_file(Some(Path::new("firmware.hex")));
    window.select_listing_file(Some(Path::new("firmware.lst")));

    assert!(window.assembly_sources().is_empty());
    assert_eq!(window.hex_files(), ["firmware.hex"]);
    assert_eq!(window.listing_files(), ["firmware.lst"]);
}

#[test]
fn source_editor_accepts_existing_lines_and_new_cancel_restores_name() {
    let mut window = window(McuFamily::Other);
    window.open_existing_source_editor();
    window.finish_source_editor(ModalResult::Accepted(SourceEditorResult {
        lines: vec!["NEW".to_owned()],
    }));
    assert_eq!(window.assembly_sources(), ["NEW"]);

    window.start_new_source_editor();
    window.finish_source_editor(ModalResult::Cancelled);
    assert_eq!(window.current_name(), "existing.asm");
    assert_eq!(window.assembly_sources(), ["NEW"]);
}

#[test]
fn accept_validates_hex_and_inserts_blank_listing_placeholder() {
    let mut window = window(McuFamily::Other);
    window.select_input_mode(1);
    window.select_hex_file(Some(Path::new("firmware.hex")));
    let mut parent = McuInputModel::default();

    window
        .validate_and_commit(&mut parent)
        .expect("HEX input must be valid");

    assert_eq!(parent.mode, Some(InputMode::HexAndList));
    assert_eq!(parent.hex_files, ["firmware.hex"]);
    assert_eq!(parent.listing_files, [""]);
    assert_eq!(window.close_permission(), ClosePermission::Permitted);
    assert!(parent.c_project_data.is_empty());
}

#[test]
fn validation_failure_blocks_close_and_does_not_update_parent() {
    let mut window = window(McuFamily::Other);
    window.assembly_name.clear();
    let mut parent = McuInputModel {
        assembly_name: "parent.asm".to_owned(),
        ..McuInputModel::default()
    };

    let result = window.validate_and_commit(&mut parent);

    assert_eq!(result, Err(AcceptError::AssemblyNameRequired));
    assert_eq!(window.close_permission(), ClosePermission::Blocked);
    assert_eq!(parent.assembly_name, "parent.asm");
}

#[test]
fn cancel_permits_close_without_rolling_back_staging() {
    let mut window = window(McuFamily::Other);
    window.select_hex_file(Some(Path::new("draft.hex")));

    window.cancel();

    assert_eq!(window.close_permission(), ClosePermission::Permitted);
    assert_eq!(window.hex_files(), ["draft.hex"]);
}

#[test]
fn flowchart_and_c_project_results_copy_only_accepted_outputs() {
    let mut window = window(McuFamily::Other);
    window.open_flowchart_editor();
    assert_eq!(window.current_name(), NEW_FLOWCHART_NAME);
    window.finish_flowchart_editor(ModalResult::Accepted(FlowchartResult {
        file_name: "diagram.tfc".to_owned(),
        source_lines: vec!["generated".to_owned()],
        session_data: vec![1, 2],
    }));
    assert_eq!(window.mode(), InputMode::Flowchart);
    assert_eq!(window.assembly_sources(), ["generated"]);

    window.open_c_project_editor();
    window.finish_c_project_editor(ModalResult::Accepted(CProjectResult {
        status_bytes: [4, 5],
        copy_back_status: 0,
        hex_outputs: vec!["ide.hex".to_owned()],
        listing_outputs: vec!["ide.lst".to_owned()],
        project_data: vec![3],
    }));
    assert_eq!(window.hex_files(), ["ide.hex"]);
    assert_eq!(window.listing_files(), ["ide.lst"]);
    assert_eq!(window.c_project_status(), [4, 5]);

    window.finish_c_project_editor(ModalResult::Accepted(CProjectResult {
        status_bytes: [6, 7],
        copy_back_status: 1,
        hex_outputs: vec!["ignored.hex".to_owned()],
        listing_outputs: vec!["ignored.lst".to_owned()],
        project_data: vec![8],
    }));
    assert_eq!(window.hex_files(), ["ide.hex"]);
    assert_eq!(window.listing_files(), ["ide.lst"]);
    assert_eq!(window.c_project_status(), [6, 7]);
}

#[test]
fn c_project_status_bytes_control_parent_list_copy_policy() {
    let mut window = window(McuFamily::Other);
    window.c_project_status = [1, 0];
    window.hex_files = vec!["new.hex".to_owned()];
    let mut parent = McuInputModel {
        assembly_sources: vec!["parent asm".to_owned()],
        hex_files: vec!["parent.hex".to_owned()],
        listing_files: vec!["parent.lst".to_owned()],
        ..McuInputModel::default()
    };

    window
        .validate_and_commit(&mut parent)
        .expect("assembly mode has a name");
    assert_eq!(parent.hex_files, ["parent.hex"]);

    window.c_project_status = [1, 1];
    window
        .validate_and_commit(&mut parent)
        .expect("assembly mode has a name");
    assert_eq!(parent.assembly_sources, ["parent asm"]);
    assert_eq!(parent.listing_files, ["parent.lst"]);
    assert_eq!(parent.hex_files, ["new.hex"]);
}

#[test]
fn kernel_image_applies_only_nonempty_fields_after_acceptance() {
    let mut window = window(McuFamily::Other);
    window.kernel_image.values[0] = "keep.bin".to_owned();
    window.finish_kernel_image_editor(ModalResult::Accepted(KernelImageFields {
        values: [
            String::new(),
            "replace.bin".to_owned(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
        ],
    }));

    assert_eq!(window.kernel_image.values[0], "keep.bin");
    assert_eq!(window.kernel_image.values[1], "replace.bin");
}

#[test]
fn update_routes_every_selector_message() {
    let mut window = window(McuFamily::Other);

    drop(window.update(Message::ModeSelected(1)));
    assert_eq!(window.mode(), InputMode::HexAndList);

    drop(window.update(Message::EditSource));
    assert!(matches!(
        window.child_request(),
        Some(ChildRequest::SourceEditor(_))
    ));
    drop(window.update(Message::SourceEditorClosed(ModalResult::Cancelled)));

    drop(window.update(Message::NewSource));
    assert_eq!(window.current_name(), NEW_ASSEMBLY_NAME);
    drop(window.update(Message::SourceEditorClosed(ModalResult::Cancelled)));

    drop(window.update(Message::FlowchartClosed(ModalResult::Cancelled)));
    drop(window.update(Message::CProjectClosed(ModalResult::Cancelled)));
    drop(window.update(Message::KernelImageClosed(ModalResult::Cancelled)));
    drop(window.update(Message::Cancel));

    assert_eq!(window.close_permission(), ClosePermission::Permitted);
}

fn window(family: McuFamily) -> Window {
    Window::new(
        SelectorContext {
            family,
            mcu_identifier: "PIC16F84".to_owned(),
            working_directory: PathBuf::from("work"),
            temporary_directory: PathBuf::from("temp"),
        },
        McuInputModel {
            mode: Some(InputMode::Assembly),
            assembly_name: "existing.asm".to_owned(),
            assembly_sources: vec!["OLD".to_owned()],
            ..McuInputModel::default()
        },
    )
}
