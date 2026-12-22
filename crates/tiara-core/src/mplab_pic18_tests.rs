use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};

use super::*;

#[test]
fn every_pic18_download_error_has_specific_text() {
    let cases = [
        (
            Pic18DownloadError::MissingProgramSettings,
            "PIC18 program settings are missing.",
        ),
        (
            Pic18DownloadError::ClockMustBe48Mhz,
            "The PIC18 clock must be 48 MHz.",
        ),
        (
            Pic18DownloadError::UnsupportedBackend(7),
            "Unsupported PIC18 backend: 7",
        ),
        (
            Pic18DownloadError::EmptyHexImage,
            "The PIC18 Intel HEX image is empty.",
        ),
        (
            Pic18DownloadError::Adapter("adapter failed".to_owned()),
            "adapter failed",
        ),
    ];

    for (error, expected) in cases {
        assert_eq!(error.to_string(), expected);
    }
}

#[derive(Default)]
struct TestRegistry {
    keys: HashSet<String>,
    values: HashMap<(String, String), String>,
    queries: RefCell<Vec<String>>,
}

impl RegistryView for TestRegistry {
    fn key_exists(&self, path: &str) -> bool {
        self.queries.borrow_mut().push(path.to_owned());
        self.keys.contains(path)
    }

    fn string_value(&self, path: &str, name: &str) -> Option<String> {
        self.values
            .get(&(path.to_owned(), name.to_owned()))
            .cloned()
    }
}

#[test]
fn registry_selection_install_and_configured_gate_preserve_order() {
    let mut registry = TestRegistry::default();
    registry.keys.insert(MPLAB_WOW6432_KEY.to_owned());
    registry.values.insert(
        (MPLAB_WOW6432_KEY.to_owned(), MPLAB_INSTALL_VALUE.to_owned()),
        "MPLAB".to_owned(),
    );
    assert_eq!(select_mplab_registry_path(&registry), MPLAB_WOW6432_KEY);
    assert_eq!(
        resolve_mplab_install_dir(&registry).as_deref(),
        Some("MPLAB")
    );
    registry.queries.borrow_mut().clear();
    assert_eq!(select_mplab_compiler_mode(false, &registry), 0);
    assert!(registry.queries.borrow().is_empty());
    assert_eq!(select_mplab_compiler_mode(true, &registry), 1);

    let fallback = TestRegistry::default();
    assert_eq!(select_mplab_registry_path(&fallback), MPLAB_NATIVE_KEY);
    assert_eq!(&*fallback.queries.borrow(), &[MPLAB_WOW6432_KEY]);
}

struct Matcher {
    ids: Vec<u64>,
    calls: RefCell<Vec<u64>>,
}

impl ComponentCompatibility for Matcher {
    fn is_compatible(
        &self,
        _circuit: &Circuit,
        component: &CircuitComponent,
        selector: u32,
        project: &ProjectContext,
    ) -> bool {
        assert_eq!(selector, PIC18_SELECTOR);
        assert_eq!(project.path, PathBuf::from("project"));
        self.calls.borrow_mut().push(component.id);
        self.ids.contains(&component.id)
    }
}

#[test]
fn hierarchy_search_skips_categories_and_returns_outer_container() {
    let circuit = Circuit {
        components: vec![
            component(1, 2, None),
            component(
                2,
                COMPONENT_CATEGORY,
                Some(Circuit {
                    components: vec![component(3, COMPONENT_CATEGORY, None)],
                }),
            ),
        ],
    };
    let matcher = Matcher {
        ids: vec![1, 3],
        calls: RefCell::new(Vec::new()),
    };
    let found = find_compatible_component(
        &circuit,
        PIC18_SELECTOR,
        &ProjectContext {
            path: "project".into(),
        },
        &matcher,
    )
    .unwrap_or_else(|| panic!("component missing"));
    assert_eq!(found.id, 2);
    assert_eq!(&*matcher.calls.borrow(), &[2, 3]);
}

#[test]
fn trailer_replaces_unchecked_final_line_exactly() {
    let mut lines = vec!["data".to_owned(), "unchecked".to_owned()];
    append_pic18_hex_trailer(&mut lines).unwrap_or_else(|error| panic!("trailer failed: {error}"));
    assert_eq!(
        lines,
        [
            "data",
            EXTENDED_ADDRESS_TRAILER,
            CONFIGURATION_TRAILER,
            EOF_TRAILER
        ]
    );
}

#[derive(Default)]
struct TestAdapter {
    calls: Vec<String>,
    lines: Vec<String>,
}

impl Pic18DownloadAdapter for TestAdapter {
    fn prepare_simulator(&mut self, _: &CircuitComponent) -> Result<(), String> {
        self.calls.push("prepare".into());
        Ok(())
    }
    fn build_compiler_image(&mut self, _: &CircuitComponent, path: &Path) -> Result<(), String> {
        self.calls.push(format!("build:{}", path.display()));
        Ok(())
    }
    fn export_backend_image(&mut self, _: &CircuitComponent, path: &Path) -> Result<(), String> {
        self.calls.push(format!("export:{}", path.display()));
        Ok(())
    }
    fn load_hex_lines(&mut self, path: &Path) -> Result<Vec<String>, String> {
        self.calls.push(format!("load:{}", path.display()));
        Ok(self.lines.clone())
    }
    fn save_hex_lines(&mut self, path: &Path, lines: &[String]) -> Result<(), String> {
        self.calls.push(format!("save:{}", path.display()));
        self.lines = lines.to_vec();
        Ok(())
    }
    fn clear_compiler_state(&mut self) {
        self.calls.push("clear".into());
    }
    fn report_host_event(&mut self, event: Pic18HostEvent) {
        self.calls.push(format!("event:{event:?}"));
    }
}

#[test]
fn simulator_workflow_preserves_build_trailer_cleanup_and_event_order() {
    let component = pic18(Pic18Backend::SimulatorCompiler, true, PIC18_CLOCK_HZ);
    let mut adapter = TestAdapter {
        lines: vec!["data".into(), EOF_TRAILER.into()],
        ..TestAdapter::default()
    };
    download_pic18_program(
        Pic18DownloadRequest {
            component: &component,
            application_root: Path::new("root"),
        },
        &mut adapter,
    )
    .unwrap_or_else(|error| panic!("download failed: {error}"));
    assert_eq!(adapter.calls[0], "prepare");
    assert!(adapter.calls[1].starts_with("build:"));
    assert!(adapter.calls[2].starts_with("load:"));
    assert!(adapter.calls[3].starts_with("save:"));
    assert_eq!(adapter.calls[4], "clear");
    assert!(adapter.calls[5].starts_with("event:ImageReady"));
    assert_eq!(adapter.calls[6], "event:Complete");
    assert_eq!(adapter.lines.last().map(String::as_str), Some(EOF_TRAILER));
}

#[test]
fn mode_one_skips_rewrite_and_errors_stop_later_actions() {
    let mode_one = pic18(Pic18Backend::BackendImageWithTrailer, false, PIC18_CLOCK_HZ);
    let mut adapter = TestAdapter::default();
    download_pic18_program(
        Pic18DownloadRequest {
            component: &mode_one,
            application_root: Path::new("root"),
        },
        &mut adapter,
    )
    .unwrap_or_else(|error| panic!("download failed: {error}"));
    assert!(adapter.calls[0].starts_with("export:"));
    assert_eq!(adapter.calls[1], "clear");
    assert!(!adapter.calls.iter().any(|call| call.starts_with("load:")));

    adapter.calls.clear();
    let wrong_clock = pic18(Pic18Backend::Compiler, false, 1.0);
    assert_eq!(
        download_pic18_program(
            Pic18DownloadRequest {
                component: &wrong_clock,
                application_root: Path::new("root"),
            },
            &mut adapter,
        ),
        Err(Pic18DownloadError::ClockMustBe48Mhz)
    );
    assert!(adapter.calls.is_empty());

    let unsupported = pic18(Pic18Backend::Unsupported(9), false, PIC18_CLOCK_HZ);
    assert_eq!(
        download_pic18_program(
            Pic18DownloadRequest {
                component: &unsupported,
                application_root: Path::new("root"),
            },
            &mut adapter,
        ),
        Err(Pic18DownloadError::UnsupportedBackend(9))
    );

    let compiler = pic18(Pic18Backend::Compiler, false, PIC18_CLOCK_HZ);
    assert_eq!(
        download_pic18_program(
            Pic18DownloadRequest {
                component: &compiler,
                application_root: Path::new("root"),
            },
            &mut adapter,
        ),
        Err(Pic18DownloadError::EmptyHexImage)
    );
    assert!(!adapter.calls.iter().any(|call| call == "clear"));
}

#[derive(Default)]
struct Messages(Cell<usize>);
impl Pic18MessageSink for Messages {
    fn report_missing_pic18(&mut self) {
        self.0.set(self.0.get() + 1);
    }
}

#[test]
fn gate_keeps_no_circuit_and_missing_component_as_no_ops() {
    let project = ProjectContext {
        path: "project".into(),
    };
    let matcher = Matcher {
        ids: Vec::new(),
        calls: RefCell::new(Vec::new()),
    };
    let mut adapter = TestAdapter::default();
    let mut messages = Messages::default();
    let gate = Pic18DownloadGate {
        supplied_circuit: None,
        current_circuit: None,
        project: &project,
        suppress_missing_message: false,
        application_root: Path::new("root"),
    };
    assert_eq!(
        start_pic18_download(gate, &matcher, &mut adapter, &mut messages),
        Ok(Pic18GateOutcome::NoCircuit)
    );
    let circuit = Circuit {
        components: vec![component(1, COMPONENT_CATEGORY, None)],
    };
    let gate = Pic18DownloadGate {
        supplied_circuit: Some(&circuit),
        current_circuit: None,
        project: &project,
        suppress_missing_message: false,
        application_root: Path::new("root"),
    };
    assert_eq!(
        start_pic18_download(gate, &matcher, &mut adapter, &mut messages),
        Ok(Pic18GateOutcome::MissingComponent)
    );
    assert_eq!(messages.0.get(), 1);

    let gate = Pic18DownloadGate {
        supplied_circuit: Some(&circuit),
        current_circuit: None,
        project: &project,
        suppress_missing_message: true,
        application_root: Path::new("root"),
    };
    assert_eq!(
        start_pic18_download(gate, &matcher, &mut adapter, &mut messages),
        Ok(Pic18GateOutcome::MissingComponent)
    );
    assert_eq!(messages.0.get(), 1);
}

fn component(id: u64, category: u8, child: Option<Circuit>) -> CircuitComponent {
    CircuitComponent {
        id,
        category,
        component_type: if child.is_some() { HIERARCHY_TYPE } else { 0 },
        hierarchy_enabled: child.is_some(),
        child_circuit: child.map(Box::new),
        pic18_program: None,
    }
}

fn pic18(backend: Pic18Backend, prepare: bool, clock_hz: f64) -> CircuitComponent {
    CircuitComponent {
        id: 1,
        category: COMPONENT_CATEGORY,
        component_type: 0,
        hierarchy_enabled: false,
        child_circuit: None,
        pic18_program: Some(Pic18ProgramConfig {
            clock_hz,
            backend,
            simulator_preparation_required: prepare,
        }),
    }
}
