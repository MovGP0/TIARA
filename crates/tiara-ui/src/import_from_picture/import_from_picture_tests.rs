use super::*;

#[derive(Debug, Default, PartialEq, Eq)]
struct RecordingScaleStore {
    writes: Vec<(String, String, String)>,
    fail: bool,
}

#[derive(Debug, Default)]
struct ScaleReader {
    value: Option<String>,
}

impl ScaleSettingsReader for ScaleReader {
    fn read_string(&self, name: &str, section: &str) -> Option<String> {
        assert_eq!(name, "ScaleComps");
        assert_eq!(section, "LLMLocalv3");
        self.value.clone()
    }
}

impl ScaleSettingsStore for RecordingScaleStore {
    type Error = &'static str;

    fn write_string(&mut self, name: &str, section: &str, value: &str) -> Result<(), Self::Error> {
        self.writes
            .push((name.to_owned(), section.to_owned(), value.to_owned()));
        if self.fail {
            Err("write failed")
        } else {
            Ok(())
        }
    }
}

#[test]
fn workflow_result_replaces_visible_stage_path_and_status() {
    let mut state = State::default();
    drop(state.update(Message::WorkflowChanged {
        selected_json_path: Some(PathBuf::from("input.json")),
        stage: WorkflowStage::AutoRouted,
        status_lines: vec!["converted".to_owned(), String::new()],
    }));

    assert_eq!(
        state.selected_json_path(),
        Some(PathBuf::from("input.json").as_path())
    );
    assert_eq!(state.stage(), WorkflowStage::AutoRouted);
    assert_eq!(state.status_lines(), ["converted", ""]);
}

#[test]
fn scale_input_is_parsed_only_when_the_command_adapter_requests_it() {
    let mut state = State::default();
    drop(state.update(Message::ScaleValueChanged("1.25".to_owned())));
    assert!((state.scale_factor().expect("scale") - 1.25).abs() <= f64::EPSILON);

    drop(state.update(Message::ScaleValueChanged("invalid".to_owned())));
    assert!(state.scale_factor().is_err());
}

#[test]
fn canceled_external_picker_preserves_no_selected_path() {
    let mut state = State::default();
    drop(state.update(Message::PictureSelectionChanged(None)));
    drop(state.update(Message::NetlistSelectionChanged(None)));
    assert!(state.picture_path.is_none());
    assert!(state.netlist_path.is_none());
}

#[test]
fn form_close_frees_window_and_persists_exact_scale_text() {
    let mut state = State::default();
    drop(state.update(Message::ScaleValueChanged(" invalid scale ".to_owned())));
    let mut action = CloseAction::Hide;
    let mut store = RecordingScaleStore::default();

    state
        .on_close(&mut action, &mut store)
        .expect("persist scale value");

    assert_eq!(action, CloseAction::Free);
    assert_eq!(
        store.writes,
        [(
            "ScaleComps".to_owned(),
            "LLMLocalv3".to_owned(),
            " invalid scale ".to_owned(),
        )]
    );
}

#[test]
fn form_close_keeps_free_action_when_scale_persistence_fails() {
    let state = State::default();
    let mut action = CloseAction::Hide;
    let mut store = RecordingScaleStore {
        fail: true,
        ..RecordingScaleStore::default()
    };

    assert_eq!(state.on_close(&mut action, &mut store), Err("write failed"));
    assert_eq!(action, CloseAction::Free);
}

#[test]
fn form_create_resets_working_state_and_restores_exact_scale_text() {
    let mut state = State {
        scale_value: "old".to_owned(),
        selected_json_path: Some(PathBuf::from("circuit.json")),
        picture_path: Some(PathBuf::from("picture.png")),
        netlist_path: Some(PathBuf::from("circuit.net")),
        stage: WorkflowStage::Scaled,
        status_lines: vec!["old status".to_owned()],
        training_export_presentation: TrainingExportPresentation::VisibleEnabled,
    };
    let reader = ScaleReader {
        value: Some(" invalid stored scale ".to_owned()),
    };

    state.on_create(&reader);

    assert_eq!(state.scale_value, " invalid stored scale ");
    assert!(state.selected_json_path.is_none());
    assert!(state.picture_path.is_none());
    assert!(state.netlist_path.is_none());
    assert_eq!(state.stage, WorkflowStage::Loaded);
    assert!(state.status_lines.is_empty());
}

#[test]
fn form_create_uses_neutral_scale_when_setting_is_missing() {
    let mut state = State {
        scale_value: "old".to_owned(),
        ..State::default()
    };

    state.on_create(&ScaleReader::default());

    assert_eq!(state.scale_value, "1");
}

#[test]
fn form_destroy_releases_status_list_only() {
    let mut state = State {
        scale_value: "2".to_owned(),
        selected_json_path: Some(PathBuf::from("circuit.json")),
        stage: WorkflowStage::AutoRouted,
        status_lines: vec!["one".to_owned(), "two".to_owned()],
        ..State::default()
    };

    state.on_destroy();

    assert!(state.status_lines.is_empty());
    assert_eq!(state.status_lines.capacity(), 0);
    assert_eq!(state.scale_value, "2");
    assert_eq!(
        state.selected_json_path(),
        Some(PathBuf::from("circuit.json").as_path())
    );
    assert_eq!(state.stage(), WorkflowStage::AutoRouted);
}

#[test]
fn form_show_hides_and_disables_training_export_only() {
    let mut state = State {
        scale_value: "2".to_owned(),
        selected_json_path: Some(PathBuf::from("circuit.json")),
        training_export_presentation: TrainingExportPresentation::VisibleEnabled,
        ..State::default()
    };

    drop(state.update(Message::Shown));

    assert_eq!(
        state.training_export_presentation,
        TrainingExportPresentation::HiddenDisabled
    );
    assert_eq!(state.scale_value, "2");
    assert_eq!(
        state.selected_json_path(),
        Some(PathBuf::from("circuit.json").as_path())
    );
}
