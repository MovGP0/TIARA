use super::*;

#[derive(Default)]
struct Service {
    libraries: Vec<String>,
    compiled: Vec<PathBuf>,
    fail_on: Option<PathBuf>,
    cancel_after_first: Option<Arc<AtomicBool>>,
}
impl VhdlDll2 for Service {
    fn library_list(&mut self) -> Result<Vec<String>, ManagerError> {
        Ok(self.libraries.clone())
    }
    fn create_library(&mut self, name: &str) -> Result<(), ManagerError> {
        self.libraries.push(name.to_owned());
        Ok(())
    }
    fn delete_library(&mut self, name: &str) -> Result<(), ManagerError> {
        self.libraries.retain(|item| item != name);
        Ok(())
    }
    fn compile_package(
        &mut self,
        request: &CompilerRequest,
    ) -> Result<CompilerReport, ManagerError> {
        self.compiled.push(request.source.clone());
        if self.compiled.len() == 1
            && let Some(cancellation) = &self.cancel_after_first
        {
            cancellation.store(true, Ordering::Release);
        }
        let success = self.fail_on.as_ref() != Some(&request.source);
        Ok(CompilerReport {
            success,
            message: if success { "ok" } else { "failed" }.to_owned(),
        })
    }
}
struct Generator;
impl PrimitiveGenerator for Generator {
    fn generate(
        &mut self,
        _request: &PrimitiveGenerationRequest,
        cancellation: &AtomicBool,
        progress: &mut dyn FnMut(u8),
    ) -> Result<GeneratedPrimitiveSources, ManagerError> {
        progress(50);
        if cancellation.load(Ordering::Acquire) {
            return Ok(GeneratedPrimitiveSources::default());
        }
        progress(100);
        Ok(GeneratedPrimitiveSources {
            packages: vec![PathBuf::from("a.vhd"), PathBuf::from("b.vhd")],
            ignored_components: vec!["unsupported".to_owned()],
        })
    }
}

#[derive(Default)]
struct RecordingGenerator {
    request: Option<PrimitiveGenerationRequest>,
}

impl PrimitiveGenerator for RecordingGenerator {
    fn generate(
        &mut self,
        request: &PrimitiveGenerationRequest,
        _cancellation: &AtomicBool,
        _progress: &mut dyn FnMut(u8),
    ) -> Result<GeneratedPrimitiveSources, ManagerError> {
        self.request = Some(request.clone());
        Ok(GeneratedPrimitiveSources::default())
    }
}

#[derive(Default)]
struct Settings {
    loaded: Option<PathBuf>,
    stored: Option<PathBuf>,
}

impl CompilePackageSettings for Settings {
    fn load_xilinx_home(&mut self) -> Option<PathBuf> {
        self.loaded.clone()
    }

    fn store_xilinx_home(&mut self, path: &Path) {
        self.stored = Some(path.to_path_buf());
    }
}

#[derive(Default)]
struct Popup {
    opened_at: Option<Point>,
}

impl MemoPopupAdapter for Popup {
    fn memo_screen_origin(&mut self) -> Point {
        Point { x: 100, y: 200 }
    }

    fn open_popup(&mut self, position: Point) {
        self.opened_at = Some(position);
    }
}

#[test]
fn form_lifecycle_loads_defaults_and_persists_xilinx_home() {
    let mut settings = Settings::default();
    let mut window = Window::default();

    window.form_create(&mut settings, 91);

    assert_eq!(window.xilinx_home(), Path::new(DEFAULT_XILINX_HOME));
    assert_eq!(window.advanced_panel_height(), 91);
    assert_eq!(window.source_dialog_filter_index(), 1);
    assert!(window.expanded());
    window.form_close(&mut settings);
    assert_eq!(
        settings.stored.as_deref(),
        Some(Path::new(DEFAULT_XILINX_HOME))
    );
}

#[test]
fn memo_popup_uses_screen_coordinates_only_for_right_button() {
    let window = Window::default();
    let mut popup = Popup::default();

    window.memo_mouse_down(MouseButton::Left, Point { x: 7, y: 11 }, &mut popup);
    assert_eq!(popup.opened_at, None);
    window.memo_mouse_down(MouseButton::Right, Point { x: 7, y: 11 }, &mut popup);
    assert_eq!(popup.opened_at, Some(Point { x: 107, y: 211 }));
}

#[test]
fn initialize_create_delete_and_refresh_select_the_last_library() -> Result<(), ManagerError> {
    let mut service = Service {
        libraries: vec!["work".to_owned()],
        ..Service::default()
    };
    let mut window = Window::default();
    window.initialize(&mut service)?;
    window.create_library(&mut service, "vendor")?;
    assert_eq!(
        window.selected_library().map(String::as_str),
        Some("vendor")
    );
    window.delete_selected_library(&mut service, true)?;
    assert_eq!(window.libraries(), ["work"]);
    Ok(())
}

#[test]
fn source_list_compilation_stops_at_first_failure() -> Result<(), ManagerError> {
    let mut service = Service {
        libraries: vec!["work".to_owned()],
        fail_on: Some(PathBuf::from("src/b.vhd")),
        ..Service::default()
    };
    let mut window = Window::default();
    window.initialize(&mut service)?;
    window.compile_selection(
        &mut service,
        SourceSelection::SourceList {
            list_path: PathBuf::from("src/files.do"),
            lines: vec![
                "a.vhd".to_owned(),
                String::new(),
                "b.vhd".to_owned(),
                "c.vhd".to_owned(),
            ],
        },
    )?;
    assert_eq!(
        service.compiled,
        [PathBuf::from("src/a.vhd"), PathBuf::from("src/b.vhd")]
    );
    assert_eq!(window.status(), OperationStatus::Failed);
    Ok(())
}

#[test]
fn abort_is_cooperative_and_does_not_clear_output() {
    let mut window = Window::default();
    window.output.push("existing".to_owned());
    window.request_cancellation();
    assert!(window.cancellation.load(Ordering::Acquire));
    assert_eq!(window.output(), ["existing"]);
    window.clear_output();
    assert!(window.output().is_empty());
}

#[test]
fn primitive_generation_reports_progress_and_compiles_in_order() -> Result<(), ManagerError> {
    let mut service = Service {
        libraries: vec!["work".to_owned()],
        ..Service::default()
    };
    let mut window = Window::default();
    let mut generator = Generator;
    window.initialize(&mut service)?;
    window.generate_and_compile_primitives(&mut service, &mut generator)?;
    assert_eq!(window.progress(), 100);
    assert_eq!(
        service.compiled,
        [PathBuf::from("a.vhd"), PathBuf::from("b.vhd")]
    );
    Ok(())
}

#[test]
fn every_manager_error_has_a_specific_message() {
    let cases = [
        (
            ManagerError::NoTargetLibrary,
            "Select a target VHDL library.",
        ),
        (ManagerError::EmptyLibraryName, "Enter a VHDL library name."),
        (
            ManagerError::DuplicateLibrary("work".to_owned()),
            "VHDL library work already exists.",
        ),
        (
            ManagerError::Service("service failed".to_owned()),
            "service failed",
        ),
    ];

    for (error, expected) in cases {
        assert_eq!(error.to_string(), expected);
    }
}

#[test]
fn update_routes_every_library_manager_message() {
    let mut window = Window::default();
    window.output.push("old output".to_owned());

    window.update(Message::LibrarySelected("work".to_owned()));
    window.update(Message::SearchListChanged("src".to_owned()));
    window.update(Message::ClearOutput);
    window.update(Message::ToggleExpanded);
    window.update(Message::Abort);

    assert_eq!(window.selected_library().map(String::as_str), Some("work"));
    assert_eq!(window.search_list, "src");
    assert!(window.output().is_empty());
    assert!(window.expanded());
    assert!(window.cancellation.load(Ordering::Acquire));
}

#[test]
fn a_worker_cancellation_signal_stops_the_list_before_the_next_source() -> Result<(), ManagerError>
{
    let mut window = Window::default();
    let mut service = Service {
        libraries: vec!["work".into()],
        cancel_after_first: Some(window.cancellation_signal()),
        ..Service::default()
    };
    window.initialize(&mut service)?;
    window.compile_selection(
        &mut service,
        SourceSelection::SourceList {
            list_path: PathBuf::from("src/packages.lst"),
            lines: vec!["a.vhd".into(), "b.v".into(), "c.vhd".into()],
        },
    )?;
    let first = Path::new("src").join("a.vhd");
    assert_eq!(service.compiled.as_slice(), std::slice::from_ref(&first));
    assert_eq!(window.status(), OperationStatus::Cancelled);
    assert_eq!(window.output(), [format!("{}: ok", first.display())]);
    Ok(())
}

#[test]
fn abort_after_preparation_is_kept_before_the_worker_starts() -> Result<(), ManagerError> {
    let mut window = Window::default();
    let mut service = Service {
        libraries: vec!["work".into()],
        ..Service::default()
    };
    window.initialize(&mut service)?;
    window.output.push("Previous output".into());
    window.begin_compilation();
    let signal = window.cancellation_signal();
    signal.store(true, Ordering::Release);
    window.compile_generated_sources(&mut service, &[PathBuf::from("src/a.vhd")])?;
    assert!(service.compiled.is_empty());
    assert_eq!(window.status(), OperationStatus::Cancelled);
    assert_eq!(window.output(), ["Previous output"]);
    Ok(())
}

#[test]
fn xilinx_home_binding_initializes_generation_from_the_displayed_home() -> Result<(), ManagerError>
{
    for loaded in [None, Some(PathBuf::new()), Some(PathBuf::from("tool root"))] {
        let mut settings = Settings {
            loaded,
            ..Settings::default()
        };
        let mut window = Window::default();
        window.form_create(&mut settings, 91);
        let displayed = window.xilinx_home().to_path_buf();
        let mut generator = RecordingGenerator::default();
        window.generate_primitive_sources(&mut generator)?;
        assert_eq!(generator.request.unwrap().source_root, displayed);
    }
    Ok(())
}

#[test]
fn xilinx_home_binding_selection_is_displayed_generated_and_saved_and_cancel_keeps_it()
-> Result<(), ManagerError> {
    let mut settings = Settings {
        loaded: Some(PathBuf::from("old root")),
        ..Settings::default()
    };
    let mut window = Window::default();
    window.form_create(&mut settings, 91);
    let selected = PathBuf::from("new root with spaces");
    window.select_source_root(Some(selected.clone()));
    window.select_source_root(None);
    window.form_close(&mut settings);
    let mut generator = RecordingGenerator::default();
    window.generate_primitive_sources(&mut generator)?;
    assert_eq!(
        (
            window.xilinx_home(),
            settings.stored.as_deref(),
            generator
                .request
                .as_ref()
                .map(|request| request.source_root.as_path())
        ),
        (
            selected.as_path(),
            Some(selected.as_path()),
            Some(selected.as_path())
        )
    );
    Ok(())
}

#[test]
fn xilinx_home_binding_edits_and_small_library_choice_reach_generation() -> Result<(), ManagerError>
{
    let mut window = Window::default();
    let mut settings = Settings::default();
    window.form_create(&mut settings, 91);
    window.update(Message::SourceRootChanged("edited root".into()));
    let mut generator = RecordingGenerator::default();
    for small_libraries in [true, false] {
        window.update(Message::SmallLibrariesToggled(small_libraries));
        window.generate_primitive_sources(&mut generator)?;
        assert_eq!(
            generator.request.as_ref(),
            Some(&PrimitiveGenerationRequest {
                source_root: PathBuf::from("edited root"),
                small_libraries,
            })
        );
        assert_eq!(window.small_libraries(), small_libraries);
    }
    window.form_close(&mut settings);
    assert_eq!(window.xilinx_home(), Path::new("edited root"));
    assert_eq!(window.source_root(), Path::new("edited root"));
    assert_eq!(settings.stored.as_deref(), Some(Path::new("edited root")));
    Ok(())
}
