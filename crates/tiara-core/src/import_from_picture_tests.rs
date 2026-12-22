use super::*;
use serde_json::json;
use std::collections::HashMap;

#[test]
fn scaler_changes_positions_and_only_pins_that_contain_x() {
    let graph = json!({"nodes": [{"x": 90, "y": 80}]});
    let wires = json!([{"x": 70, "y": 60}]);
    let mut circuit = json!({
        "components": [{
            "label": "R1",
            "position": {"x": 10, "y": -5, "angle": 90},
            "pins": [
                {"x": 2, "y": 3, "name": "1"},
                {"y": 8, "name": "unplaced"}
            ]
        }],
        "graph": graph,
        "wires": wires,
        "custom": true
    });

    scale_circuit_coordinates(&mut circuit, 1.5).expect("scale");

    assert_eq!(circuit["components"][0]["position"]["x"], 15);
    assert_eq!(circuit["components"][0]["position"]["y"], -7);
    assert_eq!(circuit["components"][0]["position"]["angle"], 90);
    assert_eq!(circuit["components"][0]["pins"][0]["x"], 3);
    assert_eq!(circuit["components"][0]["pins"][0]["y"], 4);
    assert_eq!(circuit["components"][0]["pins"][1]["y"], 8);
    assert_eq!(circuit["graph"], graph);
    assert_eq!(circuit["wires"], wires);
    assert_eq!(circuit["custom"], true);
}

#[test]
fn scaler_accepts_zero_and_negative_factors_and_truncates_toward_zero() {
    let mut negative = json!({
        "components": [{"position": {"x": 3, "y": -3}}]
    });
    scale_circuit_coordinates(&mut negative, -0.5).expect("negative scale");
    assert_eq!(
        negative["components"][0]["position"],
        json!({"x": -1, "y": 1})
    );

    let mut zero = json!({
        "components": [{"position": {"x": 3, "y": -3}}]
    });
    scale_circuit_coordinates(&mut zero, 0.0).expect("zero scale");
    assert_eq!(zero["components"][0]["position"], json!({"x": 0, "y": 0}));
}

#[test]
fn missing_or_non_array_components_is_a_noop() {
    for mut circuit in [json!({"graph": {"kept": true}}), json!({"components": {}})] {
        let before = circuit.clone();
        scale_circuit_coordinates(&mut circuit, 2.0).expect("no-op");
        assert_eq!(circuit, before);
    }
}

#[test]
fn scaler_reports_eligible_pin_schema_error_without_replacing_components() {
    let mut circuit = json!({
        "components": [{
            "position": {"x": 1, "y": 2},
            "pins": [{"x": 3}]
        }]
    });
    let before = circuit.clone();
    let error = scale_circuit_coordinates(&mut circuit, 2.0).expect_err("missing pin y");
    assert!(error.to_string().contains("pins[0].y"));
    assert_eq!(circuit, before);
}

#[test]
fn merge_uses_backup_as_base_and_replaces_only_components() {
    let current = json!({
        "fresh": true,
        "circuit": {
            "components": [{"label": "new"}],
            "graph": {"source": "current"},
            "wires": ["current"]
        }
    });
    let mut backup = json!({
        "backup": true,
        "circuit": {
            "components": [{"label": "old"}],
            "graph": {"source": "backup"},
            "wires": ["backup"],
            "other": 7
        }
    });

    merge_backup_components_value(&current, &mut backup).expect("merge");

    assert_eq!(backup["backup"], true);
    assert_eq!(backup["circuit"]["components"], json!([{"label": "new"}]));
    assert_eq!(backup["circuit"]["graph"], json!({"source": "backup"}));
    assert_eq!(backup["circuit"]["wires"], json!(["backup"]));
    assert_eq!(backup["circuit"]["other"], 7);
    assert!(backup.get("fresh").is_none());
}

#[test]
fn merge_accepts_backup_without_graph() {
    let current = json!({"circuit": {"components": [1, 2]}});
    let mut backup = json!({"circuit": {"components": [], "wires": [3]}});
    merge_backup_components_value(&current, &mut backup).expect("merge without graph");
    assert_eq!(
        backup,
        json!({"circuit": {"components": [1, 2], "wires": [3]}})
    );
}

#[test]
fn file_merge_writes_result_only_after_both_inputs_are_valid() {
    let folder = std::env::current_dir()
        .expect("current directory")
        .join(".temp")
        .join(format!("import_picture_{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("temporary directory");
    let current_path = folder.join("current.json");
    let backup_path = folder.join("backup.json");
    let result_path = folder.join("result.json");
    std::fs::write(&current_path, r#"{"circuit":{"components":[{"id":2}]}}"#)
        .expect("current JSON");
    std::fs::write(
        &backup_path,
        r#"{"circuit":{"components":[{"id":1}],"wires":[9]}}"#,
    )
    .expect("backup JSON");

    merge_backup_components(&current_path, &backup_path, &result_path).expect("file merge");
    let result: Value =
        serde_json::from_slice(&std::fs::read(&result_path).expect("result JSON bytes"))
            .expect("result JSON");
    assert_eq!(result["circuit"]["components"][0]["id"], 2);
    assert_eq!(result["circuit"]["wires"], json!([9]));

    std::fs::write(&backup_path, "invalid").expect("invalid backup");
    std::fs::write(&result_path, "sentinel").expect("sentinel result");
    assert!(merge_backup_components(&current_path, &backup_path, &result_path).is_err());
    assert_eq!(
        std::fs::read_to_string(&result_path).expect("sentinel"),
        "sentinel"
    );
    std::fs::remove_dir_all(&folder).expect("temporary cleanup");
}

#[test]
fn session_path_uses_current_circuit_stem_and_status_append_preserves_order() {
    let mut workflow = ImportFromPictureWorkflow::new(
        PathBuf::from(r"C:\session"),
        PathBuf::from(r"C:\circuits\example.tsc"),
    );

    assert_eq!(
        workflow.session_temp_path("%s-json-saved.json"),
        PathBuf::from(r"C:\session")
            .join("VhdlSession0")
            .join("Temp")
            .join("example-json-saved.json")
    );
    workflow.append_status_lines(["one".to_owned(), "two".to_owned()]);
    workflow.append_status_line("");
    assert_eq!(workflow.status_lines(), ["one", "two", ""]);
}

#[test]
fn load_cancel_clears_path_and_status_but_does_not_call_backend() {
    let mut workflow =
        ImportFromPictureWorkflow::new(PathBuf::from("session"), PathBuf::from("circuit.tsc"));
    workflow.selected_json_path = Some(PathBuf::from("old.json"));
    workflow.status_lines.push("old".to_owned());
    let mut backend = Backend::default();

    assert!(!workflow.load_json(None, &mut backend).expect("cancel"));
    assert!(workflow.selected_json_path().is_none());
    assert!(workflow.status_lines().is_empty());
    assert!(backend.prepared.is_empty());
    assert!(backend.rebuilt.is_empty());
}

#[test]
fn load_remembers_path_before_conversion_and_appends_both_log_sets() {
    let folder = temporary_folder("load");
    let input = folder.join("input.json");
    std::fs::write(&input, r#"{"circuit":{"components":[]}}"#).expect("input");
    let mut workflow = ImportFromPictureWorkflow::new(folder.clone(), folder.join("original.tsc"));
    let mut backend = Backend::default();

    assert!(
        workflow
            .load_json(Some(input.clone()), &mut backend)
            .expect("load")
    );
    assert_eq!(workflow.selected_json_path(), Some(input.as_path()));
    assert_eq!(workflow.status_lines(), ["imported", "routed", ""]);
    assert!(
        workflow
            .current_circuit_path()
            .ends_with("source_conv_1.tsc")
    );
    assert_eq!(backend.refreshed, 1);
    std::fs::remove_dir_all(folder).expect("temporary cleanup");
}

#[test]
fn remove_then_autoroute_merges_current_components_with_saved_wires() {
    let folder = temporary_folder("autoroute");
    let mut workflow = ImportFromPictureWorkflow::new(folder.clone(), folder.join("example.tsc"));
    let mut backend = Backend::default();

    workflow.remove_wires(&mut backend).expect("remove wires");
    assert_eq!(workflow.stage(), WorkflowStage::WiresRemoved);
    assert_eq!(backend.removed, 1);

    let result_path = workflow.autoroute(&mut backend).expect("autoroute");
    let result: Value =
        serde_json::from_slice(&std::fs::read(&result_path).expect("merged result bytes"))
            .expect("merged result JSON");
    assert_eq!(result["circuit"]["components"][0]["id"], 2);
    assert_eq!(result["circuit"]["wires"], json!([1]));
    assert_eq!(result["circuit"]["graph"], json!({"saved": 1}));
    assert_eq!(workflow.stage(), WorkflowStage::AutoRouted);
    assert_eq!(workflow.status_lines(), ["imported", "routed", ""]);
    std::fs::remove_dir_all(folder).expect("temporary cleanup");
}

#[test]
fn scale_requires_a_loaded_path_then_writes_scaled_json_and_stage_three() {
    let folder = temporary_folder("scale");
    let input = folder.join("input.json");
    std::fs::write(
        &input,
        r#"{"circuit":{"components":[{"position":{"x":3,"y":-3}}]}}"#,
    )
    .expect("input");
    let mut workflow = ImportFromPictureWorkflow::new(folder.clone(), folder.join("example.tsc"));
    let mut backend = Backend::default();
    std::fs::create_dir_all(folder.join("VhdlSession0").join("Temp"))
        .expect("session temporary folder");
    assert!(
        workflow
            .scale_loaded_circuit(2.0, &mut backend)
            .expect("missing input")
            .is_none()
    );

    workflow.selected_json_path = Some(input);
    let scaled = workflow
        .scale_loaded_circuit(0.5, &mut backend)
        .expect("scale")
        .expect("scaled path");
    let root: Value =
        serde_json::from_slice(&std::fs::read(scaled).expect("scaled bytes")).expect("scaled JSON");
    assert_eq!(
        root["circuit"]["components"][0]["position"],
        json!({"x": 1, "y": -1})
    );
    assert_eq!(workflow.stage(), WorkflowStage::Scaled);
    assert_eq!(workflow.status_lines(), ["routed", ""]);
    std::fs::remove_dir_all(folder).expect("temporary cleanup");
}

#[test]
fn training_export_uses_all_recovered_codes_and_names() {
    let mut renderer = Renderer::default();
    export_training_symbols(Path::new("symbols"), &mut renderer).expect("render symbols");

    assert_eq!(renderer.outputs.len(), 21);
    assert_eq!(
        renderer.outputs[0],
        (5, PathBuf::from("symbols/voltmet.jpg"))
    );
    assert_eq!(
        renderer.outputs[20],
        (31, PathBuf::from("symbols/pjfet.jpg"))
    );
}

#[test]
fn external_picker_cancel_preserves_state_and_accept_persists_recovered_values() {
    let mut settings = Settings::default();
    settings.strings.insert(
        ("ImportPicExt".to_owned(), "InitialDir".to_owned()),
        r"C:\images".to_owned(),
    );
    settings
        .integers
        .insert(("ImportPicExt".to_owned(), "FilterIndex".to_owned()), 2);
    let mut selection = ExternalImportSelection::default();

    let picture_config = selection
        .select_picture(None, &mut settings)
        .expect("picture cancel");
    assert_eq!(picture_config.filter_index, 2);
    assert!(selection.picture_path.is_none());
    assert!(settings.writes.is_empty());

    selection
        .select_picture(
            Some(FileDialogSelection {
                path: PathBuf::from(r"C:\images\board.png"),
                initial_directory: PathBuf::from(r"C:\images"),
                filter_index: 1,
            }),
            &mut settings,
        )
        .expect("picture selection");
    selection
        .select_netlist(
            Some(FileDialogSelection {
                path: PathBuf::from(r"C:\circuits\board.cir"),
                initial_directory: PathBuf::from(r"C:\circuits"),
                filter_index: 1,
            }),
            &mut settings,
        )
        .expect("netlist selection");

    assert_eq!(selection.picture_display_name, "board.png");
    assert_eq!(selection.netlist_display_name, "board.cir");
    assert!(settings.writes.iter().any(|write| write == "PicFileName"));
    assert!(settings.writes.iter().any(|write| write == "CIRFileName"));
}

#[derive(Default)]
struct Backend {
    prepared: Vec<PathBuf>,
    exported: usize,
    rebuilt: Vec<PathBuf>,
    removed: usize,
    refreshed: usize,
}

impl ImportBackend for Backend {
    fn prepare_json(&mut self, selected_path: &Path) -> Result<PreparedCircuit, String> {
        self.prepared.push(selected_path.to_path_buf());
        Ok(PreparedCircuit {
            adjusted_json_path: selected_path.to_path_buf(),
            referenced_circuit_path: selected_path.with_file_name("source.tsc"),
        })
    }

    fn export_active_circuit(
        &mut self,
        target_path: &Path,
        graph_path: &Path,
    ) -> Result<(), String> {
        self.exported += 1;
        if let Some(parent) = target_path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        if let Some(parent) = graph_path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        let document = json!({
            "circuit": {
                "components": [{"id": self.exported}],
                "graph": {"saved": self.exported},
                "wires": [self.exported]
            }
        });
        std::fs::write(
            target_path,
            serde_json::to_vec(&document).expect("target JSON"),
        )
        .map_err(|error| error.to_string())?;
        std::fs::write(graph_path, b"{}").map_err(|error| error.to_string())?;
        Ok(())
    }

    fn rebuild_workspace(
        &mut self,
        json_path: &Path,
        converted_circuit_path: &Path,
    ) -> Result<WorkspaceLogs, String> {
        self.rebuilt.push(json_path.to_path_buf());
        self.rebuilt.push(converted_circuit_path.to_path_buf());
        Ok(WorkspaceLogs {
            importer: vec!["imported".to_owned()],
            router: vec!["routed".to_owned()],
        })
    }

    fn remove_router_wires(&mut self) -> Result<(), String> {
        self.removed += 1;
        Ok(())
    }

    fn refresh_design(&mut self) -> Result<(), String> {
        self.refreshed += 1;
        Ok(())
    }
}

#[derive(Default)]
struct Renderer {
    outputs: Vec<(u8, PathBuf)>,
}

impl TrainingSymbolRenderer for Renderer {
    fn render_symbol(&mut self, component_code: u8, target_path: &Path) -> Result<(), String> {
        self.outputs
            .push((component_code, target_path.to_path_buf()));
        Ok(())
    }
}

#[derive(Default)]
struct Settings {
    strings: HashMap<(String, String), String>,
    integers: HashMap<(String, String), i32>,
    writes: Vec<String>,
}

impl SettingStore for Settings {
    fn read_string(&self, section: &str, name: &str) -> Option<String> {
        self.strings
            .get(&(section.to_owned(), name.to_owned()))
            .cloned()
    }

    fn read_integer(&self, section: &str, name: &str, default: i32) -> i32 {
        self.integers
            .get(&(section.to_owned(), name.to_owned()))
            .copied()
            .unwrap_or(default)
    }

    fn write_string(&mut self, section: &str, name: &str, value: &str) -> Result<(), String> {
        self.strings
            .insert((section.to_owned(), name.to_owned()), value.to_owned());
        self.writes.push(name.to_owned());
        Ok(())
    }

    fn write_integer(&mut self, section: &str, name: &str, value: i32) -> Result<(), String> {
        self.integers
            .insert((section.to_owned(), name.to_owned()), value);
        self.writes.push(name.to_owned());
        Ok(())
    }
}

fn temporary_folder(name: &str) -> PathBuf {
    let folder = std::env::current_dir()
        .expect("current directory")
        .join(".temp")
        .join(format!("import_picture_{name}_{}", std::process::id()));
    if folder.exists() {
        std::fs::remove_dir_all(&folder).expect("remove previous temporary folder");
    }
    std::fs::create_dir_all(&folder).expect("temporary folder");
    folder
}
