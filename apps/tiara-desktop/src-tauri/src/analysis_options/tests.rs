use super::*;
use crate::{Edit, Editor, Workspace};
use tiara_circuit::schematic_document::Point;
use tiara_core::analysis_options::ErcRule;

fn open(state: &mut AnalysisOptionsState) -> AnalysisOptionsInfo {
    state
        .handle(AnalysisOptionsAction::Open, false)
        .unwrap()
        .info
        .unwrap()
}

fn change(
    state: &mut AnalysisOptionsState,
    session: &str,
    message: Message,
) -> AnalysisOptionsInfo {
    state
        .handle(
            AnalysisOptionsAction::Change {
                session: session.into(),
                message,
            },
            false,
        )
        .unwrap()
        .info
        .unwrap()
}

fn accept(state: &mut AnalysisOptionsState, session: &str, glitch: &str) -> AnalysisOptionsReply {
    state
        .handle(
            AnalysisOptionsAction::Accept {
                session: session.into(),
                glitch: glitch.into(),
                precision: None,
            },
            false,
        )
        .unwrap()
}

fn advanced(state: &mut AnalysisOptionsState, parent: &str) -> AdvancedOptionsInfo {
    state
        .handle(
            AnalysisOptionsAction::AdvancedOpen {
                session: parent.into(),
            },
            false,
        )
        .unwrap()
        .info
        .unwrap()
        .advanced
        .unwrap()
}

#[test]
fn arduino_validation_and_runtime_tool_lookup_wait_for_parent_acceptance() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let mut state = AnalysisOptionsState::default();
    let parent = open(&mut state);
    let child = advanced(&mut state, &parent.session);
    let request = state
        .prepare_folder(&child.session, Folder::Arduino)
        .unwrap();
    let reply = state
        .finish_atmel_folder(request, Some(root.to_owned()), false)
        .unwrap();
    let invalid = reply.info.unwrap().advanced.unwrap();
    assert!(invalid.error.unwrap().contains("Arduino AVR"));
    assert_eq!(invalid.options.arduino_path, child.options.arduino_path);
    let arduino = root.join("hardware/tools/avr/bin");
    let studio = root.join(
        tiara_core::avr_toolchain::TOOLCHAIN_PATH
            .split('\\')
            .collect::<std::path::PathBuf>(),
    );
    for bin in [&arduino, &studio] {
        std::fs::create_dir_all(bin).unwrap();
        for tool in tiara_core::avr_toolchain::TOOLS {
            std::fs::write(bin.join(tool), []).unwrap();
        }
    }
    for folder in [Folder::Arduino, Folder::Atmel] {
        let request = state.prepare_folder(&child.session, folder).unwrap();
        state
            .finish_atmel_folder(request, Some(root.to_owned()), false)
            .unwrap();
    }
    state
        .handle(
            AnalysisOptionsAction::AdvancedAccept {
                session: child.session,
                libraries: String::new(),
                subdivision: "1".into(),
            },
            false,
        )
        .unwrap();
    assert!(state.arduino_bin().is_err() && state.atmel_bin().is_err());
    assert!(accept(&mut state, &parent.session, "50").committed);
    assert_eq!(state.arduino_bin().unwrap(), arduino);
    assert_eq!(state.atmel_bin().unwrap(), studio);
    std::fs::remove_file(studio.join("avr-size.exe")).unwrap();
    assert!(state.atmel_bin().unwrap_err().contains("avr-size.exe"));
}

#[test]
fn hdl_manager_rebuild_and_cancel_keep_library_ownership_at_each_level() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("counter.vhd");
    std::fs::write(&source, "entity counter is end counter;").unwrap();
    let mut state = AnalysisOptionsState::default();
    state.stored.advanced.library_search_list = "work".into();
    let parent = open(&mut state);
    let child = advanced(&mut state, &parent.session);
    let manage = |state: &mut AnalysisOptionsState, libraries: &str| {
        let start = AnalysisOptionsAction::ManageLibraries {
            session: child.session.clone(),
            libraries: libraries.into(),
        };
        state
            .handle(start, false)
            .unwrap()
            .info
            .unwrap()
            .advanced
            .unwrap()
            .manager
            .unwrap()
    };
    let manager = manage(&mut state, "work");
    let id = &manager.session;
    let request = state.prepare_folder(id, Folder::Library).unwrap();
    assert!(state.library_action(id, LibraryAction::Cancel).is_err());
    state
        .finish_atmel_folder(request, Some(temp.path().to_owned()), false)
        .unwrap();
    let rebuild = |state: &mut AnalysisOptionsState| {
        state.library_action(id, LibraryAction::Rebuild).unwrap();
        state
            .manager_mut(id)
            .unwrap()
            .manager
            .as_ref()
            .unwrap()
            .info()
    };
    let result = rebuild(&mut state);
    assert_eq!(result.paths.len(), 2);
    assert!(result.error.is_none());
    assert!(result.output[0].contains("entity counter"));
    std::fs::write(&source, "entity missing_end is").unwrap();
    assert!(rebuild(&mut state).error.unwrap().contains("incomplete"));
    state.library_action(id, LibraryAction::Remove).unwrap();
    assert!(source.exists());
    state.library_action(id, LibraryAction::Remove).unwrap();
    state.library_action(id, LibraryAction::Cancel).unwrap();
    assert!(state.library_action(id, LibraryAction::Remove).is_err());
    assert_eq!(
        state
            .child_mut(&child.session)
            .unwrap()
            .dialog
            .working()
            .library_search_list,
        "work"
    );
    let next = manage(&mut state, "work;common");
    state
        .library_action(&next.session, LibraryAction::Accept)
        .unwrap();
    let staged = state
        .child_mut(&child.session)
        .unwrap()
        .dialog
        .working()
        .library_search_list
        .clone();
    assert_eq!(staged, "work;common");
    state
        .handle(
            AnalysisOptionsAction::AdvancedAccept {
                session: child.session,
                libraries: staged,
                subdivision: "1".into(),
            },
            false,
        )
        .unwrap();
    state
        .handle(
            AnalysisOptionsAction::Cancel {
                session: parent.session,
            },
            false,
        )
        .unwrap();
    assert_eq!(state.stored.advanced.library_search_list, "work");
}

#[test]
fn atmel_folder_picker_cancel_keeps_the_path_and_releases_the_child() {
    let mut state = AnalysisOptionsState::default();
    state.stored.advanced.atmel_studio_path = "old studio".into();
    let parent = open(&mut state);
    let child = advanced(&mut state, &parent.session);
    let request = state.prepare_folder(&child.session, Folder::Atmel).unwrap();
    assert_eq!(request.initial, std::path::Path::new("old studio"));
    assert!(state.prepare_folder(&child.session, Folder::Atmel).is_err());
    for action in [
        AnalysisOptionsAction::AdvancedCancel {
            session: child.session.clone(),
        },
        AnalysisOptionsAction::AdvancedAccept {
            session: child.session.clone(),
            libraries: "work".into(),
            subdivision: "1".into(),
        },
        AnalysisOptionsAction::AdvancedChange {
            session: child.session.clone(),
            message: AdvancedMessage::RollbackToggled(true),
        },
    ] {
        assert!(state.handle(action, false).is_err());
    }
    let reply = state.finish_atmel_folder(request, None, false).unwrap();
    assert_eq!(reply.info.unwrap().advanced.unwrap().options, child.options);
    assert!(!reply.committed);
    assert!(state.preferences.get(SETTINGS_KEY).is_none());
    state
        .handle(
            AnalysisOptionsAction::AdvancedCancel {
                session: child.session,
            },
            false,
        )
        .unwrap();
    assert!(accept(&mut state, &parent.session, "50").committed);
    assert_eq!(
        state.stored.advanced.atmel_studio_path,
        std::path::Path::new("old studio")
    );
}

#[test]
fn atmel_folder_selection_is_saved_only_after_child_and_parent_accept() {
    for child_accept in [false, true] {
        for parent_accept in [false, true] {
            let mut state = AnalysisOptionsState::default();
            let parent = open(&mut state);
            let child = advanced(&mut state, &parent.session);
            let request = state.prepare_folder(&child.session, Folder::Atmel).unwrap();
            // No existence test: main's folder handler does not validate the installation.
            let path = std::path::PathBuf::from("unverified studio folder with spaces");
            let reply = state
                .finish_atmel_folder(request, Some(path.clone()), false)
                .unwrap();
            assert_eq!(
                reply
                    .info
                    .unwrap()
                    .advanced
                    .unwrap()
                    .options
                    .atmel_studio_path,
                path
            );
            assert!(!reply.committed);
            assert!(state.preferences.get(SETTINGS_KEY).is_none());
            let action = if child_accept {
                AnalysisOptionsAction::AdvancedAccept {
                    session: child.session,
                    libraries: String::new(),
                    subdivision: "1".into(),
                }
            } else {
                AnalysisOptionsAction::AdvancedCancel {
                    session: child.session,
                }
            };
            state.handle(action, false).unwrap();
            assert!(
                state
                    .stored
                    .advanced
                    .atmel_studio_path
                    .as_os_str()
                    .is_empty()
            );
            if parent_accept {
                assert!(accept(&mut state, &parent.session, "50").committed);
                let saved: Stored =
                    serde_json::from_str(state.preferences.get(SETTINGS_KEY).unwrap()).unwrap();
                assert_eq!(saved.advanced, state.stored.advanced);
            } else {
                state
                    .handle(
                        AnalysisOptionsAction::Cancel {
                            session: parent.session,
                        },
                        false,
                    )
                    .unwrap();
                assert!(state.preferences.get(SETTINGS_KEY).is_none());
            }
            assert_eq!(
                state.stored.advanced.atmel_studio_path,
                if child_accept && parent_accept {
                    path
                } else {
                    std::path::PathBuf::new()
                }
            );
        }
    }
}

#[test]
fn atmel_folder_late_results_cannot_change_a_replacement_dialog() {
    let mut state = AnalysisOptionsState::default();
    let parent = open(&mut state);
    let child = advanced(&mut state, &parent.session);
    let request = state.prepare_folder(&child.session, Folder::Atmel).unwrap();
    let replacement = open(&mut state);
    let current = advanced(&mut state, &replacement.session);
    assert!(
        state
            .finish_atmel_folder(request, Some("late path".into()), false)
            .is_err()
    );
    assert!(state.prepare_folder(&child.session, Folder::Atmel).is_err());
    let request = state
        .prepare_folder(&current.session, Folder::Atmel)
        .unwrap();
    let reply = state.finish_atmel_folder(request, None, false).unwrap();
    assert_eq!(
        reply.info.unwrap().advanced.unwrap().options,
        current.options
    );
    assert!(state.preferences.get(SETTINGS_KEY).is_none());
}

#[test]
fn staging_and_cancel_do_not_write_preferences_or_apply_rules() {
    let mut state = AnalysisOptionsState::default();
    let integration = state.transient_integration().unwrap();
    let initial = state.stored.clone();
    let info = open(&mut state);
    assert_eq!(info.pages.len(), 5);
    change(
        &mut state,
        &info.session,
        Message::NumericPrecisionChanged(4),
    );
    change(
        &mut state,
        &info.session,
        Message::IntegrationMethodChanged(IntegrationMethod::Gear),
    );
    change(
        &mut state,
        &info.session,
        Message::IntegrationOrderChanged(6),
    );
    change(
        &mut state,
        &info.session,
        Message::ErcCellChanged {
            row: 4,
            column: 4,
            marker: 'E',
        },
    );
    assert_eq!(state.stored, initial);
    assert!(state.preferences.get(SETTINGS_KEY).is_none());
    state
        .handle(
            AnalysisOptionsAction::Cancel {
                session: info.session.clone(),
            },
            false,
        )
        .unwrap();
    assert_eq!(state.stored, initial);
    assert_eq!(state.numeric_precision(), DEFAULT_NUMERIC_PRECISION);
    assert!(state.effects.is_empty());
    assert!(state.help_context(&info.session).is_err());
    assert_eq!(state.transient_integration().unwrap(), integration);
}

#[test]
fn invalid_percent_keeps_the_dialog_and_corrected_accept_keeps_symmetric_preferences() {
    let mut state = AnalysisOptionsState::default();
    let info = open(&mut state);
    let before = state.stored.clone();
    let failed = state
        .handle(
            AnalysisOptionsAction::Accept {
                session: info.session.clone(),
                glitch: "50%%".into(),
                precision: Some(4),
            },
            false,
        )
        .unwrap();
    assert!(!failed.committed);
    assert!(
        failed
            .info
            .unwrap()
            .error
            .unwrap()
            .contains("Glitch control")
    );
    assert_eq!(state.stored, before);
    assert_eq!(state.numeric_precision(), 4);
    assert!(state.preferences.get(SETTINGS_KEY).is_none());
    change(
        &mut state,
        &info.session,
        Message::ErcCellChanged {
            row: 4,
            column: 1,
            marker: 'W',
        },
    );
    let accepted = accept(&mut state, &info.session, " +1.25e1%");
    assert!(accepted.committed && accepted.info.is_none());
    assert!((state.stored.options.digital.glitch_control_percent - 12.5).abs() < f64::EPSILON);
    assert_eq!(
        state.erc_options().matrix.rule(4, 1),
        Some(ErcRule::Warning)
    );
    assert_eq!(
        state.erc_options().matrix.rule(1, 4),
        Some(ErcRule::Warning)
    );
    assert_eq!(state.effects, [CommitEvent::Persisted]);
    let reopened = AnalysisOptionsState::new(state.preferences.clone());
    assert_eq!(reopened.stored, state.stored);
    assert_eq!(reopened.numeric_precision(), 4);
}

#[test]
fn legacy_digital_timing_changes_only_after_accept() {
    let mut state = AnalysisOptionsState::default();
    assert!(!state.old_digital_engine());
    let session = open(&mut state).session;
    let toggle: Message =
        serde_json::from_str(r#"{"type":"oldDigitalEngineToggled","value":true}"#).unwrap();
    let draft = change(&mut state, &session, toggle.clone());
    assert!(draft.options.digital.old_digital_engine);
    assert!(!draft.options.digital.generate_synthesizable_code);
    assert!(!state.old_digital_engine());
    assert!(!accept(&mut state, &session, "50%%").committed);
    assert!(!state.old_digital_engine());
    state
        .handle(AnalysisOptionsAction::Cancel { session }, false)
        .unwrap();
    let info = open(&mut state);
    assert!(!info.options.digital.old_digital_engine);
    change(&mut state, &info.session, toggle);
    assert!(accept(&mut state, &info.session, "50").committed);
    assert!(state.old_digital_engine());
    let mut state = AnalysisOptionsState::new(state.preferences.clone());
    assert!(state.old_digital_engine());
    let info = open(&mut state);
    assert!(info.options.digital.old_digital_engine);
    change(
        &mut state,
        &info.session,
        Message::OldDigitalEngineToggled(false),
    );
    assert!(accept(&mut state, &info.session, "50").committed);
    assert!(!state.old_digital_engine());
}

#[test]
fn matrix_compilation_applies_only_after_accept_and_survives_reload() {
    let mut state = AnalysisOptionsState::default();
    assert!(state.matrix_compilation());
    let session = open(&mut state).session;
    let staged = change(
        &mut state,
        &session,
        Message::MatrixCompilationToggled(false),
    );
    assert!(!staged.options.performance.matrix_compilation);
    assert!(state.matrix_compilation());
    state
        .handle(AnalysisOptionsAction::Cancel { session }, false)
        .unwrap();
    let info = open(&mut state);
    assert!(info.options.performance.matrix_compilation);
    change(
        &mut state,
        &info.session,
        Message::MatrixCompilationToggled(false),
    );
    assert!(accept(&mut state, &info.session, "50").committed);
    let mut state = AnalysisOptionsState::new(state.preferences.clone());
    assert!(!state.matrix_compilation());
    assert!(!open(&mut state).options.performance.matrix_compilation);
}

#[test]
fn matrix_compilation_pauses_while_acceleration_is_off_and_rejects_disabled_edits() {
    let mut state = AnalysisOptionsState::default();
    let session = open(&mut state).session;
    change(&mut state, &session, Message::AccelerationToggled(false));
    assert!(state.matrix_compilation());
    let request = serde_json::from_value(serde_json::json!({
        "type": "change", "session": session,
        "message": { "type": "matrixCompilationToggled", "value": false },
    }))
    .unwrap();
    assert!(state.handle(request, false).is_err());
    assert!(accept(&mut state, &session, "50").committed);
    let mut state = AnalysisOptionsState::new(state.preferences.clone());
    assert!(!state.matrix_compilation());
    let info = open(&mut state);
    assert!(info.options.performance.matrix_compilation);
    change(
        &mut state,
        &info.session,
        Message::AccelerationToggled(true),
    );
    assert!(!state.matrix_compilation());
    assert!(accept(&mut state, &info.session, "50").committed);
    assert!(state.matrix_compilation());
}

#[test]
fn analysis_threads_commit_only_after_ok_and_preserve_explicit_choices() {
    let mut state = AnalysisOptionsState::default();
    let initial = open(&mut state);
    let available = available_threads();
    assert_eq!(state.parallelism(), 0);
    assert_eq!(initial.options.performance.maximum_threads, 0);
    let values: Vec<_> = initial
        .thread_choices
        .iter()
        .map(|item| item.value)
        .collect();
    assert_eq!(&values[..2], &[0, u16::MAX]);
    assert!(values[2..].iter().copied().eq(1..=available));

    let id = initial.session;
    change(&mut state, &id, Message::MaximumThreadsChanged(1));
    assert_eq!(state.parallelism(), 0);
    assert!(accept(&mut state, &id, "50").committed);
    let mut state = AnalysisOptionsState::new(state.preferences.clone());
    assert_eq!(state.parallelism(), 1);
    let id = open(&mut state).session;
    let staged = change(&mut state, &id, Message::MaximumThreadsChanged(u16::MAX));
    assert_eq!(staged.options.performance.maximum_threads, u16::MAX);
    assert_eq!(state.parallelism(), 1);
    state
        .handle(AnalysisOptionsAction::Cancel { session: id }, false)
        .unwrap();
    let id = open(&mut state).session;
    assert_eq!(state.parallelism(), 1);
    change(&mut state, &id, Message::MaximumThreadsChanged(u16::MAX));
    assert!(accept(&mut state, &id, "50").committed);
    let mut state = AnalysisOptionsState::new(state.preferences.clone());
    assert_eq!(state.parallelism(), u16::MAX);
    let id = open(&mut state).session;
    change(&mut state, &id, Message::AccelerationToggled(false));
    assert!(accept(&mut state, &id, "50").committed);
    assert_eq!(state.parallelism(), 1);
    let info = open(&mut state);
    assert_eq!(info.options.performance.maximum_threads, u16::MAX);
    change(
        &mut state,
        &info.session,
        Message::AccelerationToggled(true),
    );
    assert!(accept(&mut state, &info.session, "50").committed);
    assert_eq!(state.parallelism(), u16::MAX);
}

#[test]
fn analysis_threads_reject_disabled_and_invalid_requests_and_limit_saved_counts() {
    let mut state = AnalysisOptionsState::default();
    let session = open(&mut state).session;
    let request = |value| {
        serde_json::from_value::<AnalysisOptionsAction>(serde_json::json!({
            "type": "change", "session": session,
            "message": { "type": "maximumThreadsChanged", "value": value },
        }))
    };
    for bad in [-1, 65_536] {
        assert!(request(bad).is_err());
    }
    let available = i32::from(available_threads());
    if available < i32::from(u16::MAX) - 1 {
        assert!(
            state
                .handle(request(available + 1).unwrap(), false)
                .is_err()
        );
    }
    change(&mut state, &session, Message::AccelerationToggled(false));
    assert!(state.handle(request(1).unwrap(), false).is_err());
    let info = change(&mut state, &session, Message::AccelerationToggled(true));
    assert_eq!(info.options.performance.maximum_threads, 0);
    let info = state
        .handle(request(available).unwrap(), false)
        .unwrap()
        .info
        .unwrap();
    let current = info.options.performance;
    assert_eq!(i32::from(current.maximum_threads), available);
    assert!(accept(&mut state, &session, "50").committed);
    assert_eq!(i32::from(state.parallelism()), available);

    let saved = PerformanceOptions {
        maximum_threads: 7,
        ..current
    };
    assert_eq!(saved.parallelism(3), 3);
    assert_eq!(saved.parallelism(8), 7);
    assert!(
        thread_choices(7, 3)
            .iter()
            .any(|entry| entry.value == 7 && entry.label.contains("limited to 3"))
    );
}

#[test]
fn dependent_controls_order_reset_and_help_context_come_from_the_shared_model() {
    let mut state = AnalysisOptionsState::default();
    let info = open(&mut state);
    assert_eq!(state.help_context(&info.session).unwrap(), 0x461);
    let info = change(
        &mut state,
        &info.session,
        Message::PageChanged(OptionsPage::Erc),
    );
    assert_eq!(state.help_context(&info.session).unwrap(), 0x96);
    let info = change(
        &mut state,
        &info.session,
        Message::IntegrationMethodChanged(IntegrationMethod::Gear),
    );
    assert_eq!(info.integration_orders, [1, 2, 3, 4, 5, 6]);
    change(
        &mut state,
        &info.session,
        Message::IntegrationOrderChanged(6),
    );
    let info = change(
        &mut state,
        &info.session,
        Message::IntegrationMethodChanged(IntegrationMethod::Trapezoidal),
    );
    assert_eq!(info.integration_order, Some(2));
    assert_eq!(info.integration_orders, [1, 2]);
    let info = change(
        &mut state,
        &info.session,
        Message::DelayModeChanged(DelayMode::Ideal),
    );
    assert!(!info.glitch_toggle_enabled && !info.options.digital.glitch_control_enabled);
    assert!(info.glitch_editor_enabled);
    let info = change(
        &mut state,
        &info.session,
        Message::NonlinearSolverChanged(NonlinearSolver::PwlSearch),
    );
    assert!(info.nonlinear_pwl_enabled);
    let info = change(
        &mut state,
        &info.session,
        Message::AccelerationToggled(false),
    );
    assert!(!info.acceleration_controls_enabled);
}

#[test]
fn advanced_validation_and_nested_cancel_do_not_leak_into_preferences() {
    let mut state = AnalysisOptionsState::default();
    let info = open(&mut state);
    let reply = state
        .handle(
            AnalysisOptionsAction::AdvancedOpen {
                session: info.session.clone(),
            },
            false,
        )
        .unwrap();
    let child = reply.info.unwrap().advanced.unwrap();
    assert_eq!(state.help_context(&child.session).unwrap(), 0x49c);
    assert!(
        state
            .handle(
                AnalysisOptionsAction::Cancel {
                    session: info.session.clone()
                },
                false
            )
            .is_err()
    );
    let reply = state
        .handle(
            AnalysisOptionsAction::AdvancedAccept {
                session: child.session.clone(),
                libraries: "work".into(),
                subdivision: "0".into(),
            },
            false,
        )
        .unwrap();
    assert!(
        reply
            .info
            .unwrap()
            .advanced
            .unwrap()
            .error
            .unwrap()
            .contains("at least one")
    );
    let reply = state
        .handle(
            AnalysisOptionsAction::AdvancedAccept {
                session: child.session,
                libraries: "work".into(),
                subdivision: "2".into(),
            },
            false,
        )
        .unwrap();
    assert!(reply.info.unwrap().advanced.is_none());
    assert_eq!(state.stored.advanced, AdvancedOptions::default());
    state
        .handle(
            AnalysisOptionsAction::Cancel {
                session: info.session,
            },
            false,
        )
        .unwrap();
    assert!(state.preferences.get(SETTINGS_KEY).is_none());
}

#[test]
fn nested_accept_commits_only_with_parent_accept_and_tokens_are_one_shot() {
    let mut state = AnalysisOptionsState::default();
    let info = open(&mut state);
    let child = state
        .handle(
            AnalysisOptionsAction::AdvancedOpen {
                session: info.session.clone(),
            },
            false,
        )
        .unwrap()
        .info
        .unwrap()
        .advanced
        .unwrap();
    state
        .handle(
            AnalysisOptionsAction::AdvancedChange {
                session: child.session.clone(),
                message: AdvancedMessage::RollbackToggled(true),
            },
            false,
        )
        .unwrap();
    state
        .handle(
            AnalysisOptionsAction::AdvancedAccept {
                session: child.session.clone(),
                libraries: "work;models".into(),
                subdivision: "4".into(),
            },
            false,
        )
        .unwrap();
    assert!(state.help_context(&child.session).is_err());
    assert!(accept(&mut state, &info.session, "50").committed);
    assert!(state.stored.advanced.rollback_enabled);
    assert_eq!(state.stored.advanced.rollback_subdivision, 4);
    assert_eq!(state.stored.advanced.library_search_list, "work;models");
    assert!(
        state
            .handle(
                AnalysisOptionsAction::Accept {
                    session: info.session,
                    glitch: "50".into(),
                    precision: None,
                },
                false
            )
            .is_err()
    );
}

#[test]
fn stale_and_forged_actions_cannot_commit_and_new_open_replaces_old_tokens() {
    let mut state = AnalysisOptionsState::default();
    let old = open(&mut state);
    let current = open(&mut state);
    assert!(
        state
            .handle(
                AnalysisOptionsAction::Cancel {
                    session: old.session
                },
                false
            )
            .is_err()
    );
    for message in [
        Message::Accept,
        Message::Cancel,
        Message::RequestAdvancedOptions,
    ] {
        assert!(
            state
                .handle(
                    AnalysisOptionsAction::Change {
                        session: current.session.clone(),
                        message
                    },
                    false
                )
                .is_err()
        );
    }
    assert!(serde_json::from_str::<AnalysisOptionsAction>(r#"{"type":"change","session":"x","message":{"type":"delayModeChanged","value":"unknown"}}"#).is_err());
    assert!(state.preferences.get(SETTINGS_KEY).is_none());
}

fn resistor(editor: &mut Editor) {
    editor
        .edit(Edit::Place {
            kind: "R".into(),
            at: Point::new(0, 0),
        })
        .unwrap();
}

#[test]
fn accepted_pin_warning_settings_reach_existing_and_future_tabs_without_history_changes() {
    let mut workspace = Workspace::default();
    resistor(workspace.active_mut());
    assert!(
        workspace
            .active_mut()
            .check_rules()
            .rows
            .iter()
            .any(|row| row.message.ends_with("is joined to nothing"))
    );
    let before = workspace.snapshot();
    let mut state = AnalysisOptionsState::default();
    let info = open(&mut state);
    change(
        &mut state,
        &info.session,
        Message::ErcOptionsChanged {
            apply_rules: true,
            warn_unconnected_pins: false,
            check_unconnected_wires: true,
        },
    );
    assert!(accept(&mut state, &info.session, "50").committed);
    workspace.configure_analysis_erc(state.erc_options().clone());
    let after = workspace.snapshot();
    assert_eq!(before.parts, after.parts);
    assert_eq!(before.can_undo, after.can_undo);
    assert_eq!(before.modified, after.modified);
    assert!(
        !workspace
            .active_mut()
            .check_rules()
            .rows
            .iter()
            .any(|row| row.message.ends_with("is joined to nothing"))
    );
    workspace.new_document(false);
    resistor(workspace.active_mut());
    assert!(
        !workspace
            .active_mut()
            .check_rules()
            .rows
            .iter()
            .any(|row| row.message.ends_with("is joined to nothing"))
    );
}

#[test]
fn accepted_matrix_changes_the_actual_passive_pin_pair_rule() {
    let mut editor = Editor::default();
    resistor(&mut editor);
    editor
        .edit(Edit::Place {
            kind: "C".into(),
            at: Point::new(0, 6),
        })
        .unwrap();
    editor
        .edit(Edit::Wire {
            from: Point::new(-3, 0),
            to: Point::new(-3, 6),
        })
        .unwrap();
    assert!(
        !editor
            .check_rules()
            .rows
            .iter()
            .any(|row| row.message.starts_with("Incompatible pins:"))
    );
    let mut state = AnalysisOptionsState::default();
    let info = open(&mut state);
    change(
        &mut state,
        &info.session,
        Message::ErcCellDoubleClicked { row: 4, column: 4 },
    );
    change(
        &mut state,
        &info.session,
        Message::ErcKeyPressed {
            row: 4,
            column: 4,
            key: ' ',
        },
    );
    accept(&mut state, &info.session, "50");
    assert_eq!(state.erc_options().matrix.rule(4, 4), Some(ErcRule::Error));
    editor.configure_analysis_erc(state.erc_options().clone());
    let report = editor.check_rules();
    let row = report
        .rows
        .iter()
        .find(|row| row.message.starts_with("Incompatible pins:"))
        .unwrap();
    assert_eq!(row.kind, "error");
    assert_eq!(row.ids.len(), 2);
    let info = open(&mut state);
    change(
        &mut state,
        &info.session,
        Message::ErcOptionsChanged {
            apply_rules: false,
            warn_unconnected_pins: true,
            check_unconnected_wires: true,
        },
    );
    accept(&mut state, &info.session, "50");
    editor.configure_analysis_erc(state.erc_options().clone());
    assert!(
        !editor
            .check_rules()
            .rows
            .iter()
            .any(|row| row.message.starts_with("Incompatible pins:"))
    );
}

#[test]
fn matrix_transport_includes_the_first_and_last_data_cells_and_rejects_overflow() {
    let mut state = AnalysisOptionsState::default();
    let info = open(&mut state);
    let info = change(
        &mut state,
        &info.session,
        Message::ErcCellDoubleClicked { row: 0, column: 0 },
    );
    assert_eq!(info.erc_grid[0][0], 'W');
    let info = change(
        &mut state,
        &info.session,
        Message::ErcKeyPressed {
            row: 8,
            column: 8,
            key: ' ',
        },
    );
    assert_eq!(info.erc_grid[8][8], 'W');
    let info = change(
        &mut state,
        &info.session,
        Message::ErcCellDoubleClicked { row: 0, column: 1 },
    );
    assert_eq!(info.erc_grid[0][1], '.');
    assert!(
        state
            .handle(
                AnalysisOptionsAction::Change {
                    session: info.session,
                    message: Message::ErcCellDoubleClicked {
                        row: usize::MAX,
                        column: 0
                    }
                },
                false
            )
            .is_err()
    );
}

#[test]
fn cancelling_the_child_discards_its_draft_and_keeps_parent_changes() {
    let mut state = AnalysisOptionsState::default();
    let info = open(&mut state);
    change(
        &mut state,
        &info.session,
        Message::IntegrationMethodChanged(IntegrationMethod::Gear),
    );
    let child = state
        .handle(
            AnalysisOptionsAction::AdvancedOpen {
                session: info.session.clone(),
            },
            false,
        )
        .unwrap()
        .info
        .unwrap()
        .advanced
        .unwrap();
    state
        .handle(
            AnalysisOptionsAction::AdvancedChange {
                session: child.session.clone(),
                message: AdvancedMessage::LibrarySearchChanged("discard".into()),
            },
            false,
        )
        .unwrap();
    let info = state
        .handle(
            AnalysisOptionsAction::AdvancedCancel {
                session: child.session,
            },
            false,
        )
        .unwrap()
        .info
        .unwrap();
    assert!(info.advanced.is_none());
    assert_eq!(info.integration_method, IntegrationMethod::Gear);
    accept(&mut state, &info.session, "50");
    assert!(state.stored.advanced.library_search_list.is_empty());
}

#[test]
fn accepted_options_survive_the_application_settings_file_round_trip() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../.temp");
    std::fs::create_dir_all(&folder).unwrap();
    let id = NEXT_SESSION.fetch_add(1, Ordering::Relaxed);
    let path = folder.join(format!("analysis-options-{}-{id}.json", std::process::id()));
    let created = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .unwrap();
    drop(created);
    let mut preferences = UserSettings::read(&path);
    let mut legacy = Stored::default();
    legacy.options.numeric_precision = 0;
    legacy.options.performance.matrix_compilation = false;
    legacy.advanced.library_search_list = "device models".into();
    preferences.set(
        LEGACY_SETTINGS_KEY,
        &serde_json::to_string(&legacy).unwrap(),
    );
    let mut state = AnalysisOptionsState::new(preferences);
    let info = open(&mut state);
    assert_eq!(info.options.numeric_precision, DEFAULT_NUMERIC_PRECISION);
    assert!(!state.matrix_compilation());
    assert_eq!(state.stored.advanced.library_search_list, "device models");
    change(
        &mut state,
        &info.session,
        Message::IntegrationMethodChanged(IntegrationMethod::Gear),
    );
    change(
        &mut state,
        &info.session,
        Message::IntegrationOrderChanged(4),
    );
    change(
        &mut state,
        &info.session,
        Message::ErcOptionsChanged {
            apply_rules: true,
            warn_unconnected_pins: false,
            check_unconnected_wires: true,
        },
    );
    assert!(
        state
            .handle(
                AnalysisOptionsAction::Accept {
                    session: info.session,
                    glitch: "25%".into(),
                    precision: Some(0),
                },
                false,
            )
            .unwrap()
            .committed
    );
    let reopened = AnalysisOptionsState::new(UserSettings::read(&path));
    assert_eq!(reopened.numeric_precision(), 0);
    assert_eq!(reopened.stored, state.stored);
    assert_eq!(reopened.stored.options.transient.integration_order, 4);
    assert_eq!(
        reopened.transient_integration().unwrap(),
        tiara_circuit::schematic_file::TransientIntegration {
            method: tiara_circuit::schematic_file::TransientIntegrationMethod::Gear,
            order: 4,
        }
    );
    assert!((reopened.stored.options.digital.glitch_control_percent - 25.0).abs() < f64::EPSILON);
    let circuit = path.with_extension("tsm");
    assert!(!circuit.exists());
    let mut editor = Editor::default();
    resistor(&mut editor);
    editor.save(&circuit).unwrap();
    let mut workspace = Workspace::default();
    workspace.configure_analysis_erc(reopened.erc_options().clone());
    workspace.open(&circuit).unwrap();
    assert!(
        !workspace
            .active_mut()
            .check_rules()
            .rows
            .iter()
            .any(|row| row.message.ends_with("is joined to nothing"))
    );
    std::fs::remove_file(circuit).unwrap();
    std::fs::remove_file(path).unwrap();
}
