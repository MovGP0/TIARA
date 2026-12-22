use super::*;
use std::time::SystemTime;

#[derive(Default)]
struct Store(Vec<PcbSetup>);

impl SettingsStore for Store {
    fn persist(&mut self, setup: &PcbSetup) -> Result<(), WizardError> {
        self.0.push(setup.clone());
        Ok(())
    }
}

struct Templates {
    existing_path: Option<PathBuf>,
    dimensions: Option<BoardDimensions>,
}

impl TemplateAccess for Templates {
    fn is_file(&self, path: &Path) -> bool {
        self.existing_path.as_deref() == Some(path)
    }

    fn read_board_dimensions(&self, path: &Path) -> Option<BoardDimensions> {
        self.is_file(path).then_some(self.dimensions).flatten()
    }
}

struct Dialog {
    selection: Option<TemplateSelection>,
    initial_directory: Option<PathBuf>,
}

impl TemplateDialog for Dialog {
    fn select_template(&mut self, initial_directory: &Path) -> Option<TemplateSelection> {
        self.initial_directory = Some(initial_directory.to_owned());
        self.selection.take()
    }
}

fn project(name: &str) -> ProjectEntry {
    ProjectEntry {
        file_name: name.to_owned(),
        path: PathBuf::from(name),
        modified: SystemTime::UNIX_EPOCH,
    }
}

fn valid_window() -> Window {
    let mut window = Window::new(PathBuf::from("circuit.tsc"), DisplayUnit::Inch);
    window.board_width = "2.5".to_owned();
    window.board_height = "1.25".to_owned();
    window
}

#[test]
fn project_mode_handlers_change_enablement_without_clearing_values() {
    let mut window = valid_window();
    window.auto_placement = true;
    window.template_path = Some(PathBuf::from("board.tpt"));
    window.select_existing_project_mode();
    assert_eq!(
        window.controls(),
        ControlState {
            project_inputs: true,
            new_project_inputs: false,
            template_inputs: false,
            dimension_inputs: false,
        }
    );
    window.select_new_project_mode();
    assert_eq!(
        window.controls(),
        ControlState {
            project_inputs: false,
            new_project_inputs: true,
            template_inputs: true,
            dimension_inputs: true,
        }
    );
    assert!(window.auto_placement);
    assert_eq!(window.template_path(), Some(Path::new("board.tpt")));
}

#[test]
fn rebuilt_project_list_selects_the_newest_first_entry() {
    let mut window = valid_window();
    window.replace_projects(vec![project("newest.tpc"), project("older.tpc")]);
    assert_eq!(window.selected_project.as_deref(), Some("newest.tpc"));
}

#[test]
fn template_mode_uses_fallback_or_recovered_dimensions() -> Result<(), ValidationError> {
    let mut window = valid_window();
    window.template_path = Some(PathBuf::from("board.tpt"));
    let missing = Templates {
        existing_path: None,
        dimensions: None,
    };
    window.select_template_mode(&missing)?;
    assert_eq!(window.board_dimensions_text(), ("2.5", "1.25"));

    let parsed = Templates {
        existing_path: Some(PathBuf::from("board.tpt")),
        dimensions: Some(BoardDimensions {
            width: 4_000.0,
            height: 2_000.0,
        }),
    };
    window.select_template_mode(&parsed)?;
    assert_eq!(window.board_dimensions_text(), ("4", "2"));
    Ok(())
}

#[test]
fn browse_cancel_is_noop_and_accept_stores_full_and_display_paths() -> Result<(), ValidationError> {
    let mut window = valid_window();
    let templates = Templates {
        existing_path: Some(PathBuf::from("full/board.tpt")),
        dimensions: Some(BoardDimensions {
            width: 3_000.0,
            height: 2_000.0,
        }),
    };
    let mut cancelled = Dialog {
        selection: None,
        initial_directory: None,
    };
    window.browse_template(Path::new("app"), &mut cancelled, &templates)?;
    assert!(window.template_path().is_none());

    let mut accepted = Dialog {
        selection: Some(TemplateSelection {
            full_path: PathBuf::from("full/board.tpt"),
            display_text: ".../board.tpt".to_owned(),
        }),
        initial_directory: None,
    };
    window.browse_template(Path::new("app"), &mut accepted, &templates)?;
    assert_eq!(
        accepted.initial_directory,
        Some(PathBuf::from("app/Templates"))
    );
    assert_eq!(window.template_path(), Some(Path::new("full/board.tpt")));
    assert_eq!(window.template_label(), ".../board.tpt");
    assert_eq!(window.board_dimensions_text(), ("3", "2"));
    Ok(())
}

#[test]
fn manual_size_mode_disables_template_input_and_retains_values() {
    let mut window = valid_window();
    window.template_path = Some(PathBuf::from("board.tpt"));
    window.select_manual_size_mode();
    assert!(!window.controls().template_inputs);
    assert_eq!(window.template_path(), Some(Path::new("board.tpt")));
    assert_eq!(window.board_dimensions_text(), ("2.5", "1.25"));
}

#[test]
fn numeric_and_existing_project_validation_gate_only_accept_close() {
    let mut window = valid_window();
    window.board_width = "invalid".to_owned();
    window.reset_and_validate_dimensions();
    assert!(!window.can_accept());
    assert!(!window.can_close(true));
    assert!(window.can_close(false));

    window.board_width = "2.5".to_owned();
    window.reset_and_validate_dimensions();
    window.select_existing_project_mode();
    assert!(!window.can_accept());
    window.replace_projects(vec![project("board.tpc")]);
    assert!(window.can_accept());
}

#[test]
fn blocked_accept_does_not_persist_or_prepare_a_request() -> Result<(), WizardError> {
    let mut window = valid_window();
    window.select_existing_project_mode();
    let mut store = Store::default();
    let templates = Templates {
        existing_path: None,
        dimensions: None,
    };
    assert_eq!(
        window.accept(&mut store, &templates)?,
        AcceptOutcome::Blocked(ValidationError::MissingExistingProject)
    );
    assert!(store.0.is_empty());
    assert!(window.launch_request.is_none());
    Ok(())
}

#[test]
fn existing_project_accept_persists_setup_and_prepares_selected_project() -> Result<(), WizardError>
{
    let mut window = valid_window();
    window.select_existing_project_mode();
    window.replace_projects(vec![project("board.tpc")]);
    let mut store = Store::default();
    let templates = Templates {
        existing_path: None,
        dimensions: None,
    };
    assert_eq!(
        window.accept(&mut store, &templates)?,
        AcceptOutcome::Prepared(PcbLaunchRequest::ExistingProject {
            project: PathBuf::from("board.tpc"),
            unit: DisplayUnit::Inch,
        })
    );
    assert_eq!(store.0.len(), 1);
    assert_eq!(
        store.0[0].board_dimensions_mils,
        BoardDimensions {
            width: 2_500.0,
            height: 1_250.0,
        }
    );
    Ok(())
}

#[test]
fn new_project_accept_omits_missing_template_but_keeps_dimensions() -> Result<(), WizardError> {
    let mut window = valid_window();
    window.auto_placement = true;
    window.auto_route = true;
    window.template_path = Some(PathBuf::from("missing.tpt"));
    let mut store = Store::default();
    let templates = Templates {
        existing_path: None,
        dimensions: None,
    };
    assert_eq!(
        window.accept(&mut store, &templates)?,
        AcceptOutcome::Prepared(PcbLaunchRequest::NewProject {
            active_input: PathBuf::from("circuit.tsc"),
            auto_placement: true,
            auto_route: true,
            template: None,
            board_dimensions_mils: BoardDimensions {
                width: 2_500.0,
                height: 1_250.0,
            },
            unit: DisplayUnit::Inch,
        })
    );
    assert_eq!(store.0[0].template, Some(PathBuf::from("missing.tpt")));
    assert!(store.0[0].use_template);
    Ok(())
}

#[test]
fn update_routes_every_pcb_component_wizard_message() {
    let mut window = valid_window();

    window.update(Message::ProjectModeSelected(ProjectMode::Existing));
    window.update(Message::ShowAllChanged(true));
    assert_eq!(window.take_action(), Some(Action::ReloadProjects));
    window.update(Message::ProjectSelected("board.tpc".to_owned()));
    window.update(Message::AutoPlacementChanged(true));
    window.update(Message::AutoRouteChanged(true));
    window.update(Message::BoardWidthChanged("ignored".to_owned()));
    window.update(Message::BoardHeightChanged("ignored".to_owned()));
    window.update(Message::BrowseTemplate);
    assert!(!window.auto_placement);
    assert!(!window.auto_route);
    assert_eq!(window.board_dimensions_text(), ("2.5", "1.25"));

    window.update(Message::ProjectModeSelected(ProjectMode::New));
    window.update(Message::ShowAllChanged(false));
    window.update(Message::ProjectSelected("ignored.tpc".to_owned()));
    window.update(Message::AutoPlacementChanged(true));
    window.update(Message::AutoRouteChanged(true));
    window.update(Message::TemplateModeSelected(TemplateMode::Template));
    assert_eq!(window.take_action(), Some(Action::RefreshTemplate));
    window.update(Message::BrowseTemplate);
    assert_eq!(window.take_action(), Some(Action::BrowseTemplate));
    window.update(Message::BoardWidthChanged("3".to_owned()));
    window.update(Message::BoardHeightChanged("2".to_owned()));
    window.update(Message::TemplateModeSelected(TemplateMode::ManualSize));
    window.update(Message::TemplateModeSelected(TemplateMode::Template));
    window.update(Message::NoOp);

    assert!(window.auto_placement);
    assert!(window.auto_route);
    assert_eq!(window.board_dimensions_text(), ("3", "2"));

    window.update(Message::Accept);
    assert_eq!(window.take_action(), Some(Action::Accept));
    window.update(Message::Cancel);
    assert_eq!(window.take_action(), Some(Action::Cancel));
}
