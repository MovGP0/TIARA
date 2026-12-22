use super::*;
use tiara_core::analysis_mode::{Stepping, WorstCaseMethod};

fn open(state: &mut AnalysisModeState) -> AnalysisModeInfo {
    state
        .handle(AnalysisModeAction::Open {}, true)
        .unwrap()
        .unwrap()
}
fn temp() -> Settings {
    Settings {
        mode: Mode::TemperatureStepping,
        temperature_start: "2".into(),
        temperature_end: "6".into(),
        temperature_cases: "10".into(),
        ..Settings::default()
    }
}
fn accept(
    state: &mut AnalysisModeState,
    info: &AnalysisModeInfo,
    settings: Settings,
) -> Result<Option<AnalysisModeInfo>, String> {
    state.handle(
        AnalysisModeAction::Accept {
            session: info.session.clone(),
            revision: info.revision,
            settings,
        },
        true,
    )
}
fn list(
    state: &mut AnalysisModeState,
    info: &AnalysisModeInfo,
    command: ListCommand,
    edits: Vec<String>,
) -> Result<AnalysisModeInfo, String> {
    state
        .handle(
            AnalysisModeAction::List {
                session: info.session.clone(),
                revision: info.revision,
                command,
                edits,
            },
            true,
        )
        .map(Option::unwrap)
}
fn list_open(
    state: &mut AnalysisModeState,
    info: &AnalysisModeInfo,
    settings: Settings,
) -> AnalysisModeInfo {
    state
        .handle(
            AnalysisModeAction::ListOpen {
                session: info.session.clone(),
                revision: info.revision,
                settings,
            },
            true,
        )
        .unwrap()
        .unwrap()
}

#[test]
fn each_mode_commits_only_its_selected_page_and_leaves_schematic_data_alone() {
    let editor = crate::Editor::default();
    let sheet = serde_json::to_value(editor.snapshot()).unwrap();
    for mode in Mode::ALL {
        let mut state = AnalysisModeState::default();
        let before = state.stored.clone();
        let info = open(&mut state);
        let settings = Settings {
            mode,
            temperature_start: "-100".into(),
            temperature_end: "500".into(),
            temperature_cases: "7".into(),
            temperature_separate_views: true,
            sweep_type: SweepType::Logarithmic,
            stepping: Stepping::Parallel,
            parameter_separate_views: true,
            worst_case_cases: "16".into(),
            worst_case_draw_nominal: true,
            worst_case_method: WorstCaseMethod::Analytic,
            monte_carlo_population: "100".into(),
            monte_carlo_cases: "50".into(),
            monte_carlo_draw_nominal: true,
        };
        assert!(
            accept(&mut state, &info, settings.clone())
                .unwrap()
                .is_none()
        );
        let result = open(&mut state).settings;
        assert_eq!(result.mode, mode);
        assert_eq!(
            &result.temperature_start,
            if mode == Mode::TemperatureStepping {
                &settings.temperature_start
            } else {
                &before.settings.temperature_start
            }
        );
        assert_eq!(
            &result.worst_case_cases,
            if mode == Mode::WorstCase {
                &settings.worst_case_cases
            } else {
                &before.settings.worst_case_cases
            }
        );
        assert_eq!(
            &result.monte_carlo_population,
            if mode == Mode::MonteCarlo {
                &settings.monte_carlo_population
            } else {
                &before.settings.monte_carlo_population
            }
        );
        assert_eq!(
            result.stepping,
            if mode == Mode::ParameterStepping {
                Stepping::Parallel
            } else {
                Stepping::Combinational
            }
        );
    }
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), sheet);
}

#[test]
fn validation_failure_keeps_the_owner_and_all_accepted_settings_for_correction() {
    for (start, end, cases) in [
        ("-100.01", "500", "2"),
        ("0", "500.01", "2"),
        ("0", "0", "2"),
        ("NaN", "2", "2"),
        ("0", "2", "2.5"),
        ("0", "2", "32768"),
    ] {
        let mut state = AnalysisModeState::default();
        let info = open(&mut state);
        let before = state.stored.clone();
        let settings = Settings {
            temperature_start: start.into(),
            temperature_end: end.into(),
            temperature_cases: cases.into(),
            ..temp()
        };
        assert!(accept(&mut state, &info, settings).is_err());
        assert_eq!(state.stored, before);
        assert_eq!(state.info(true).unwrap().revision, info.revision);
        assert!(accept(&mut state, &info, temp()).unwrap().is_none());
    }
    for population in ["-0.01", "100.01", "NaN", "inf", ""] {
        let mut state = AnalysisModeState::default();
        let info = open(&mut state);
        let settings = Settings {
            mode: Mode::MonteCarlo,
            monte_carlo_population: population.into(),
            monte_carlo_cases: "10".into(),
            ..Settings::default()
        };
        assert!(accept(&mut state, &info, settings).is_err());
        assert_eq!(state.stored, Stored::default());
    }
    for population in ["0", "100"] {
        let mut state = AnalysisModeState::default();
        let info = open(&mut state);
        assert!(
            accept(
                &mut state,
                &info,
                Settings {
                    mode: Mode::MonteCarlo,
                    monte_carlo_population: population.into(),
                    monte_carlo_cases: "10".into(),
                    ..Settings::default()
                }
            )
            .unwrap()
            .is_none()
        );
    }
}

#[test]
fn list_uses_backing_bounds_commits_active_cells_and_preserves_the_recovered_old_count_write() {
    let mut state = AnalysisModeState::default();
    let info = open(&mut state);
    accept(&mut state, &info, temp()).unwrap();
    let info = open(&mut state);
    let settings = Settings {
        temperature_start: "100".into(),
        temperature_end: "200".into(),
        temperature_cases: "20".into(),
        sweep_type: SweepType::List,
        ..temp()
    };
    let info = list_open(&mut state, &info, settings.clone());
    assert_eq!(info.list.as_ref().unwrap(), &["2", "4", "6"]);
    let info = list(
        &mut state,
        &info,
        ListCommand::Add,
        vec!["2".into(), "4".into(), "9".into()],
    )
    .unwrap();
    let values = state
        .session
        .as_ref()
        .unwrap()
        .list
        .as_ref()
        .unwrap()
        .values();
    assert_eq!(values.len(), 4);
    let expected = 9.0 * 1.2;
    assert!((values[3] - expected).abs() <= f64::EPSILON);
    let info = list(
        &mut state,
        &info,
        ListCommand::Accept,
        info.list.clone().unwrap(),
    )
    .unwrap();
    assert!(info.list.is_none());
    assert_eq!(info.settings.temperature_cases, "10");
    assert_eq!(state.stored.temperatures, Vec::<f64>::new());
    accept(
        &mut state,
        &info,
        Settings {
            temperature_cases: info.settings.temperature_cases.clone(),
            ..settings
        },
    )
    .unwrap();
    let info = open(&mut state);
    assert_eq!(info.settings.temperature_cases, "4");
    let list_info = list_open(&mut state, &info, info.settings.clone());
    assert_eq!(list_info.list.unwrap().len(), 4);
}

#[test]
fn parent_cancel_discards_an_accepted_child_list_and_all_unsubmitted_page_fields() {
    let mut state = AnalysisModeState::default();
    let info = open(&mut state);
    let before = state.stored.clone();
    let info = list_open(
        &mut state,
        &info,
        Settings {
            sweep_type: SweepType::List,
            ..temp()
        },
    );
    let info = list(
        &mut state,
        &info,
        ListCommand::Accept,
        vec!["-999".into(), "bad".into(), "1001".into()],
    )
    .unwrap();
    assert_eq!(
        state.session.as_ref().unwrap().draft.temperatures,
        [-999.0, 0.0, 1001.0]
    );
    assert!(
        state
            .handle(
                AnalysisModeAction::Cancel {
                    session: info.session,
                    revision: info.revision
                },
                true
            )
            .unwrap()
            .is_none()
    );
    assert_eq!(state.stored, before);
    assert_eq!(open(&mut state).settings, Settings::default());
}

#[test]
fn list_close_requires_two_rows_for_both_accept_and_cancel_and_recovers_through_add() {
    let mut state = AnalysisModeState::default();
    let info = open(&mut state);
    let info = list_open(
        &mut state,
        &info,
        Settings {
            sweep_type: SweepType::List,
            ..temp()
        },
    );
    let mut info = list(
        &mut state,
        &info,
        ListCommand::Clear,
        info.list.clone().unwrap(),
    )
    .unwrap();
    for length in 0..2 {
        assert_eq!(info.list.as_ref().unwrap().len(), length);
        for command in [ListCommand::Accept, ListCommand::Cancel] {
            assert!(list(&mut state, &info, command, info.list.clone().unwrap()).is_err());
        }
        info = list(
            &mut state,
            &info,
            ListCommand::Add,
            info.list.clone().unwrap(),
        )
        .unwrap();
    }
    assert_eq!(info.list.as_ref().unwrap(), &["1", "1.2"]);
    let info = list(
        &mut state,
        &info,
        ListCommand::Remove,
        info.list.clone().unwrap(),
    )
    .unwrap();
    assert_eq!(info.list.as_ref().unwrap().len(), 2);
    assert!(
        list(
            &mut state,
            &info,
            ListCommand::Cancel,
            info.list.clone().unwrap()
        )
        .unwrap()
        .list
        .is_none()
    );
    assert!(
        state
            .session
            .as_ref()
            .unwrap()
            .draft
            .temperatures
            .is_empty()
    );
}

#[test]
fn list_capacity_and_stale_parent_child_and_help_ownership_are_enforced() {
    let mut state = AnalysisModeState::default();
    state.stored.temperatures = vec![1.0; MAXIMUM_VALUES];
    let info = open(&mut state);
    assert_eq!(
        state.help_context(&info.session, info.revision).unwrap(),
        0x43f
    );
    assert!(state.handle(AnalysisModeAction::Open {}, true).is_err());
    let child = list_open(
        &mut state,
        &info,
        Settings {
            sweep_type: SweepType::List,
            ..temp()
        },
    );
    assert!(state.help_context(&child.session, child.revision).is_err());
    assert!(
        state
            .handle(
                AnalysisModeAction::Cancel {
                    session: child.session.clone(),
                    revision: child.revision
                },
                true
            )
            .is_err()
    );
    assert!(accept(&mut state, &child, temp()).is_err());
    assert!(list(&mut state, &info, ListCommand::Clear, vec![]).is_err());
    let next = list(
        &mut state,
        &child,
        ListCommand::Add,
        child.list.clone().unwrap(),
    )
    .unwrap();
    assert_eq!(next.list.as_ref().unwrap().len(), MAXIMUM_VALUES);
    assert!(
        list(
            &mut state,
            &child,
            ListCommand::Clear,
            child.list.clone().unwrap()
        )
        .is_err()
    );
    let parent = list(
        &mut state,
        &next,
        ListCommand::Cancel,
        next.list.clone().unwrap(),
    )
    .unwrap();
    assert!(state.help_context("obsolete", parent.revision).is_err());
    assert!(
        state
            .help_context(&parent.session, parent.revision - 1)
            .is_err()
    );
    assert_eq!(
        state
            .help_context(&parent.session, parent.revision)
            .unwrap(),
        HELP_CONTEXT
    );
}

#[test]
fn an_accepted_child_list_is_in_the_private_record_even_when_the_parent_accepts_single() {
    let mut state = AnalysisModeState::default();
    let info = open(&mut state);
    accept(&mut state, &info, temp()).unwrap();
    let info = open(&mut state);
    let child = list_open(
        &mut state,
        &info,
        Settings {
            sweep_type: SweepType::List,
            ..temp()
        },
    );
    let child = list(
        &mut state,
        &child,
        ListCommand::Add,
        child.list.clone().unwrap(),
    )
    .unwrap();
    let parent = list(
        &mut state,
        &child,
        ListCommand::Accept,
        child.list.clone().unwrap(),
    )
    .unwrap();
    assert_eq!(parent.settings.temperature_cases, "10");
    accept(
        &mut state,
        &parent,
        Settings {
            mode: Mode::Single,
            temperature_start: "unsubmitted".into(),
            ..temp()
        },
    )
    .unwrap();
    assert_eq!(state.stored.temperatures.len(), 4);
    assert_eq!(state.stored.settings.temperature_cases, "4");
    assert_eq!(state.stored.settings.temperature_start, "2");
    assert_eq!(state.stored.settings.mode, Mode::Single);
}

#[test]
fn actual_wire_actions_use_the_owned_service_without_accepting_unknown_controls() {
    let mut state = AnalysisModeState::default();
    let info = open(&mut state);
    let action: AnalysisModeAction = serde_json::from_value(serde_json::json!({
        "type": "accept", "session": info.session, "revision": info.revision, "settings": temp()
    }))
    .unwrap();
    assert!(state.handle(action, true).unwrap().is_none());
    assert_eq!(open(&mut state).settings.mode, Mode::TemperatureStepping);
    assert!(
        serde_json::from_value::<AnalysisModeAction>(
            serde_json::json!({"type": "open", "extra": true})
        )
        .is_err()
    );
}

#[test]
fn generated_nonfinite_rows_keep_the_child_open_and_can_be_corrected_without_changing_accepted_data()
 {
    let mut state = AnalysisModeState::default();
    let info = open(&mut state);
    let child = list_open(
        &mut state,
        &info,
        Settings {
            sweep_type: SweepType::List,
            ..temp()
        },
    );
    let edits = vec!["1".into(), "2".into(), f64::MAX.to_string()];
    let child = list(&mut state, &child, ListCommand::Add, edits).unwrap();
    assert!(
        list(
            &mut state,
            &child,
            ListCommand::Accept,
            child.list.clone().unwrap()
        )
        .is_err()
    );
    assert_eq!(state.stored, Stored::default());
    assert_eq!(state.info(true).unwrap().revision, child.revision);
    let fixed = vec!["1".into(), "2".into(), "3".into(), "4".into()];
    let parent = list(&mut state, &child, ListCommand::Accept, fixed).unwrap();
    assert!(parent.list.is_none());
    assert_eq!(
        state.session.as_ref().unwrap().draft.temperatures,
        [1.0, 2.0, 3.0, 4.0]
    );
}
