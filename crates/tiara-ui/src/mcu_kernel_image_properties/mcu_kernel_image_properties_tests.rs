use std::collections::BTreeSet;

use super::*;

type FileSelector = fn(&mut Window, Option<PathBuf>);

#[derive(Debug, Default)]
struct TestFileAccess {
    accessible: BTreeSet<PathBuf>,
}

impl FileAccess for TestFileAccess {
    fn is_accessible(&self, path: &Path) -> bool {
        self.accessible.contains(path)
    }
}

#[derive(Debug, Clone, Copy)]
struct TestAddressFormatter;

impl AddressFormatter for TestAddressFormatter {
    fn format_address(&self, value: Option<u32>) -> String {
        value.map_or_else(|| "0x".to_owned(), |value| format!("0x{value:X}"))
    }
}

#[test]
fn lifecycle_resets_capabilities_and_shows_assigned_groups() {
    let mut window = Window::default();
    window.configure_assigned_inputs(true, true);
    window.create();
    assert_eq!(window.lifecycle(), LifecycleState::Created);

    window.configure_assigned_inputs(true, false);
    window.show(&TestAddressFormatter);

    assert_eq!(window.lifecycle(), LifecycleState::Visible);
    assert!(!window.linux_configuration_selector_enabled());
    assert_eq!(
        window.selected_path(InputKind::TextSegment),
        Some(Path::new(ASSIGNED_MARKER))
    );
    assert_eq!(
        window.selected_path(InputKind::ReadelfReport),
        Some(Path::new(ASSIGNED_MARKER))
    );
    assert_eq!(
        window.selected_path(InputKind::UserFileSystemExecutable),
        None
    );
    assert_eq!(window.frame_buffer.start, "0x1300000");
    assert_eq!(window.frame_buffer.end, "0x");
    assert_eq!(window.frame_buffer_editors_enabled(), (true, true));
    assert!(window.close_query());
}

fn select_required(window: &mut Window) {
    window.select_text_file(Some(PathBuf::from("linux.text")));
    window.select_data_file(Some(PathBuf::from("linux.data")));
    window.select_romfs_file(Some(PathBuf::from("romfs.img")));
    window.select_readelf_report(Some(PathBuf::from("readelf.txt")));
    window.select_linux_configuration(Some(PathBuf::from("config.linux")));
}

#[test]
fn each_selector_stages_an_accepted_path_and_cancel_preserves_it() {
    let mut window = Window::default();
    let selections: [(InputKind, FileSelector); 7] = [
        (InputKind::TextSegment, Window::select_text_file),
        (InputKind::DataSegment, Window::select_data_file),
        (InputKind::RomFileSystem, Window::select_romfs_file),
        (InputKind::ReadelfReport, Window::select_readelf_report),
        (
            InputKind::LinuxConfiguration,
            Window::select_linux_configuration,
        ),
        (
            InputKind::UserFileSystemExecutable,
            Window::select_user_fs_executable,
        ),
        (
            InputKind::UserFileSystemConfiguration,
            Window::select_user_fs_config_file,
        ),
    ];

    for (kind, select) in selections {
        let path = PathBuf::from(format!("{kind:?}.bin"));
        select(&mut window, Some(path.clone()));
        assert_eq!(window.selected_path(kind), Some(path.as_path()));
        select(&mut window, None);
        assert_eq!(window.selected_path(kind), Some(path.as_path()));
    }
}

#[test]
fn fixed_discovery_updates_each_accessible_standard_file_independently() {
    let directory = PathBuf::from(FIXED_IMAGE_DIRECTORY);
    let access = TestFileAccess {
        accessible: [directory.join("linux.text"), directory.join("romfs.img")]
            .into_iter()
            .collect(),
    };
    let mut window = Window::default();
    window.select_data_file(Some(PathBuf::from("old.data")));
    window.select_user_fs_executable(Some(PathBuf::from("optional.bin")));

    assert_eq!(window.discover_standard_files(&access), 2);
    assert_eq!(
        window.selected_path(InputKind::TextSegment),
        Some(directory.join("linux.text").as_path())
    );
    assert_eq!(
        window.selected_path(InputKind::DataSegment),
        Some(Path::new("old.data"))
    );
    assert_eq!(
        window.selected_path(InputKind::UserFileSystemExecutable),
        Some(Path::new("optional.bin"))
    );
}

#[test]
fn first_accept_without_linux_flag_only_primes_that_flag() {
    let mut window = Window::default();

    assert_eq!(window.accept(), AcceptOutcome::LinuxConfigurationPrimed);
    assert!(window.selection(InputKind::LinuxConfiguration).selected);
    assert!(window.generation_request().is_none());
    assert!(window.close_query());
}

#[test]
fn validation_reports_required_inputs_and_optional_pair_overrides_them() {
    let mut window = Window::default();
    window.selection_mut(InputKind::LinuxConfiguration).selected = true;

    assert_eq!(
        window.accept(),
        AcceptOutcome::Blocked(ValidationError::MissingTextSegment)
    );
    window.select_user_fs_executable(Some(PathBuf::from("userfs")));
    assert_eq!(
        window.accept(),
        AcceptOutcome::Blocked(ValidationError::IncompleteUserFileSystemPair)
    );
    assert!(!window.close_query());
}

#[test]
fn valid_inputs_create_typed_generation_request() {
    let mut window = Window::new(PathBuf::from("app"));
    select_required(&mut window);
    window.select_user_fs_executable(Some(PathBuf::from("userfs")));
    window.select_user_fs_config_file(Some(PathBuf::from("userfs.cfg")));
    window.frame_buffer.start = "1000".to_owned();
    window.frame_buffer.end = "1fff".to_owned();

    let AcceptOutcome::Generate(request) = window.accept() else {
        panic!("generation request expected");
    };
    assert_eq!(request.output_file, PathBuf::from("app").join("config.txt"));
    assert_eq!(
        request.user_file_system,
        Some((PathBuf::from("userfs"), PathBuf::from("userfs.cfg")))
    );
    assert_eq!(
        request.frame_buffer,
        Some(FrameBufferRangeText {
            start: "1000".to_owned(),
            end: "1fff".to_owned(),
        })
    );
    assert_eq!(window.generation_request(), Some(request.as_ref()));
    assert!(window.close_query());
}

#[test]
fn frame_buffer_toggle_changes_both_editor_states_and_preserves_text() {
    let mut window = Window::default();
    window.frame_buffer.start = "start".to_owned();
    window.frame_buffer.end = "end".to_owned();

    window.set_use_frame_buffer(false);
    assert_eq!(window.frame_buffer_editors_enabled(), (false, false));
    assert_eq!(window.frame_buffer.start, "start");
    assert_eq!(window.frame_buffer.end, "end");

    window.set_use_frame_buffer(true);
    assert_eq!(window.frame_buffer_editors_enabled(), (true, true));
    assert_eq!(window.frame_buffer.start, "start");
    assert_eq!(window.frame_buffer.end, "end");
}

#[test]
fn cancel_clears_error_without_changing_inputs_or_frame_buffer() {
    let mut window = Window::default();
    window.selection_mut(InputKind::LinuxConfiguration).selected = true;
    window.frame_buffer.start = "unchanged".to_owned();
    assert!(matches!(window.accept(), AcceptOutcome::Blocked(_)));

    window.cancel();

    assert!(window.validation_error().is_none());
    assert!(window.close_query());
    assert!(window.was_cancelled());
    assert!(window.selection(InputKind::LinuxConfiguration).selected);
    assert_eq!(window.frame_buffer.start, "unchanged");
}

#[test]
fn generation_error_blocks_close_until_cancel_or_later_success() {
    let mut window = Window::default();

    window.generation_finished(Err("Error during processing the config file".to_owned()));
    assert_eq!(
        window.validation_error(),
        Some(&ValidationError::Processing(
            "Error during processing the config file".to_owned()
        ))
    );
    assert!(!window.close_query());

    window.generation_finished(Ok(()));
    assert!(window.validation_error().is_none());
    assert!(window.close_query());
}

#[test]
fn update_routes_every_kernel_image_message() {
    let mut window = Window::default();

    let browse = window.update(Message::Browse(InputKind::TextSegment));
    drop(browse);
    let _ = window.update(Message::FileSelected(
        InputKind::TextSegment,
        Some(PathBuf::from("linux.text")),
    ));
    let _ = window.update(Message::FileSelected(InputKind::DataSegment, None));
    let _ = window.update(Message::DiscoverAll);

    let _ = window.update(Message::UseFrameBufferChanged(false));
    let _ = window.update(Message::FrameBufferStartChanged("ignored".to_owned()));
    let _ = window.update(Message::FrameBufferEndChanged("ignored".to_owned()));
    let _ = window.update(Message::UseFrameBufferChanged(true));
    let _ = window.update(Message::FrameBufferStartChanged("1000".to_owned()));
    let _ = window.update(Message::FrameBufferEndChanged("1fff".to_owned()));

    let _ = window.update(Message::Accept);
    let _ = window.update(Message::GenerationFinished(Err("failed".to_owned())));
    let _ = window.update(Message::GenerationFinished(Ok(())));
    let _ = window.update(Message::Cancel);

    let view = window.view();
    drop(view);
    assert_eq!(window.frame_buffer.start, "1000");
    assert_eq!(window.frame_buffer.end, "1fff");
    assert!(window.was_cancelled());
}

#[test]
fn every_validation_error_has_user_facing_text() {
    let errors = [
        ValidationError::MissingTextSegment,
        ValidationError::MissingDataSegment,
        ValidationError::MissingRomFileSystem,
        ValidationError::MissingReadelfReport,
        ValidationError::MissingLinuxConfiguration,
        ValidationError::IncompleteUserFileSystemPair,
        ValidationError::Processing("processing failed".to_owned()),
    ];

    let messages = errors.map(|error| error.to_string());

    assert!(messages.iter().all(|message| !message.is_empty()));
    assert_eq!(messages[6], "processing failed");
}
