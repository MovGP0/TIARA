use super::*;

fn open(state: &mut SteadyStateState) -> SteadyStateInfo {
    state
        .handle(SteadyStateAction::Open {})
        .unwrap()
        .info
        .unwrap()
}

fn valid() -> SteadyStateDraft {
    SteadyStateDraft {
        values: ["0.25", "2", "4", "0.5"].map(str::to_owned),
        ..SteadyStateDraft::default()
    }
}

fn accept(state: &mut SteadyStateState, session: &str, main: SteadyStateDraft) -> SteadyStateReply {
    state
        .handle(SteadyStateAction::Accept {
            session: session.into(),
            main,
        })
        .unwrap()
}

#[test]
fn creation_uses_backing_values_percentages_and_order_two_in_both_integration_modes() {
    let mut state = SteadyStateState::default();
    let info = open(&mut state);
    assert_eq!(info.main.values, ["0", "0", "0", "0"]);
    assert_eq!(info.orders, [1, 2]);
    assert!(!info.main.draw_excitation);
    let mut state = SteadyStateState::from_backing(
        Record {
            start: 1.1e30,
            control: TransientControl::UseInitialConditions,
            excitation: true,
            integration: IntegrationMethod::Gear,
        },
        Shared {
            searching: 3.0,
            checking: 5.0,
            accuracy: 0.025,
            method: Method::FiniteDifferenceJacobian,
            ..Shared::default()
        },
    );
    let info = open(&mut state);
    assert_eq!(info.main.values, ["0", "3", "5", "2.5"]);
    assert_eq!(info.orders, [1, 2, 3, 4, 5, 6]);
    assert_eq!(info.main.integration_order, 2);
    assert_eq!(
        info.main.transient_control,
        TransientControl::UseInitialConditions
    );
    assert_eq!(info.main.method, Method::FiniteDifferenceJacobian);
    assert!(info.main.draw_excitation);
}

#[test]
fn valid_main_commits_the_record_but_order_has_no_backing_field_or_solver_directive() {
    let mut state = SteadyStateState::default();
    let session = open(&mut state).session;
    let main = SteadyStateDraft {
        integration_method: IntegrationMethod::Gear,
        integration_order: 6,
        transient_control: TransientControl::ZeroInitialValues,
        draw_excitation: true,
        ..valid()
    };
    let reply = accept(&mut state, &session, main.clone());
    assert_eq!(reply.request, Some(main));
    assert_eq!(state.record.start.to_bits(), 0.25_f64.to_bits());
    assert_eq!(state.record.control, TransientControl::ZeroInitialValues);
    assert_eq!(state.record.integration, IntegrationMethod::Gear);
    assert!(state.record.excitation);
    assert!((state.shared.accuracy - 0.005).abs() < 1e-12);
    assert_eq!(state.main.integration_order, 6);
}

#[test]
fn invalid_range_retains_shared_writes_and_first_error_but_does_not_replace_record() {
    let mut state = SteadyStateState::default();
    let session = open(&mut state).session;
    let reply = accept(
        &mut state,
        &session,
        SteadyStateDraft {
            values: ["1", "5", "5", "2"].map(str::to_owned),
            method: Method::BroydenUpdateJacobian,
            ..valid()
        },
    );
    assert!(reply.request.is_none());
    assert_eq!(reply.info.unwrap().error.as_deref(), Some(TIME_RANGE_ERROR));
    assert_eq!(state.record.start.to_bits(), 0.0_f64.to_bits());
    assert_eq!(state.shared.searching.to_bits(), 5.0_f64.to_bits());
    assert_eq!(state.shared.checking.to_bits(), 5.0_f64.to_bits());
    assert_eq!(state.shared.method, Method::BroydenUpdateJacobian);
    assert!((state.shared.accuracy - 0.02).abs() < 1e-12);
    assert!(state.guard.first.is_none());
    assert!(accept(&mut state, &session, valid()).request.is_some());
}

#[test]
fn numeric_errors_stop_in_control_order_and_cancel_retains_raw_edits_across_reopen() {
    let mut state = SteadyStateState::default();
    let session = open(&mut state).session;
    let main = SteadyStateDraft {
        values: ["1", "3", "bad", "bad"].map(str::to_owned),
        ..valid()
    };
    let reply = accept(&mut state, &session, main.clone());
    assert_eq!(
        reply.info.unwrap().error.as_deref(),
        Some("Final checking time must be a number.")
    );
    assert_eq!(state.shared.searching.to_bits(), 3.0_f64.to_bits());
    assert_eq!(state.shared.checking.to_bits(), 0.0_f64.to_bits());
    assert_eq!(state.record.start.to_bits(), 0.0_f64.to_bits());
    assert!(
        state
            .handle(SteadyStateAction::Cancel {
                session,
                main: main.clone()
            })
            .unwrap()
            .info
            .is_none()
    );
    assert_eq!(open(&mut state).main, main);
}

#[test]
fn first_error_guard_keeps_the_first_message_and_vetoes_exactly_one_close() {
    let mut guard = ErrorGuard::default();
    guard.report("first".into());
    guard.report("second".into());
    assert_eq!(guard.last.as_deref(), Some("first"));
    assert!(!guard.close());
    assert!(guard.close());
    guard.report("third".into());
    assert_eq!(guard.last.as_deref(), Some("third"));
    assert!(!guard.close());
}

#[test]
fn options_commit_percentages_and_partial_writes_survive_child_and_parent_cancel() {
    let mut state = SteadyStateState::default();
    let session = open(&mut state).session;
    state
        .handle(SteadyStateAction::OpenOptions {
            session: session.clone(),
            main: valid(),
        })
        .unwrap();
    let reply = state
        .handle(SteadyStateAction::AcceptOptions {
            session: session.clone(),
            options: OptionsDraft {
                values: ["2", "3", "4", "bad", "6", "7", "8"].map(str::to_owned),
            },
        })
        .unwrap();
    assert_eq!(
        reply.info.unwrap().error.as_deref(),
        Some("Max. abs. current increment must be a number.")
    );
    assert!((state.shared.options.floats[0] - 0.02).abs() < 1e-12);
    assert!((state.shared.options.floats[1] - 0.03).abs() < 1e-12);
    assert_eq!(state.shared.options.floats[2].to_bits(), 4.0_f64.to_bits());
    assert_eq!(state.shared.options.floats[3].to_bits(), 0.0_f64.to_bits());
    state
        .handle(SteadyStateAction::CancelOptions {
            session: session.clone(),
        })
        .unwrap();
    state
        .handle(SteadyStateAction::Cancel {
            session,
            main: valid(),
        })
        .unwrap();
    let session = open(&mut state).session;
    let reply = state
        .handle(SteadyStateAction::OpenOptions {
            session,
            main: valid(),
        })
        .unwrap();
    assert_eq!(
        reply.info.unwrap().options.unwrap().values,
        ["2", "3", "4", "0", "0", "0", "0"]
    );
}

#[test]
fn steady_state_iteration_limit_follows_the_accepted_options_into_repeat() {
    let mut state = SteadyStateState::default();
    let session = open(&mut state).session;
    state
        .handle(SteadyStateAction::OpenOptions {
            session: session.clone(),
            main: valid(),
        })
        .unwrap();
    state
        .handle(SteadyStateAction::AcceptOptions {
            session: session.clone(),
            options: OptionsDraft {
                values: ["0", "0", "0", "0", "0", "0", "7"].map(str::to_owned),
            },
        })
        .unwrap();
    let accepted = accept(&mut state, &session, valid()).request.unwrap();
    let encoded = serde_json::to_value(accepted).unwrap();
    let decoded: SteadyStateDraft = serde_json::from_value(encoded).unwrap();
    assert_eq!(decoded.request().unwrap().iteration_limit, 7);
}

#[test]
fn options_require_an_integer_and_keep_earlier_floats_on_integer_failure() {
    let mut model = options::Model::new(options::Values::default());
    let mut values = options::Values::default();
    model.draft.values = ["2", "3", "4", "5", "6", "7", "8.5"].map(str::to_owned);
    assert!(!model.accept(&mut values));
    assert_eq!(values.floats[5].to_bits(), 7.0_f64.to_bits());
    assert_eq!(values.iterations, 0);
    assert_eq!(
        model.guard.last.as_deref(),
        Some("Iteration limit must be an integer.")
    );
    model.draft.values[6] = "-8".into();
    assert!(model.accept(&mut values));
    assert_eq!(values.iterations, -8);
    assert!(model.guard.last.is_none());
}

#[test]
fn stale_sessions_and_wrong_panel_actions_cannot_mutate_retained_settings() {
    let mut state = SteadyStateState::default();
    let first = open(&mut state);
    let second = open(&mut state);
    assert_ne!(first.session, second.session);
    assert!(
        state
            .handle(SteadyStateAction::Accept {
                session: first.session,
                main: valid()
            })
            .is_err()
    );
    assert_eq!(state.main, second.main);
    assert!(
        state
            .handle(SteadyStateAction::AcceptOptions {
                session: second.session.clone(),
                options: OptionsDraft {
                    values: std::array::from_fn(|_| "1".into())
                }
            })
            .is_err()
    );
    state
        .handle(SteadyStateAction::OpenOptions {
            session: second.session.clone(),
            main: valid(),
        })
        .unwrap();
    assert!(
        state
            .handle(SteadyStateAction::Accept {
                session: second.session,
                main: valid()
            })
            .is_err()
    );
    assert_eq!(state.record.start.to_bits(), 0.0_f64.to_bits());
}

#[test]
fn real_edits_apply_prefixes_before_checking_the_numeric_limit() {
    for value in ["-1e50", "1e50", "1meg", "20u"] {
        assert!(parse_number(value, "Start display").is_ok());
    }
    for value in ["1e51", "-1e51", "inf"] {
        assert_eq!(
            parse_number(value, "Start display").unwrap_err(),
            "Start display must be between -1e50 and 1e50."
        );
    }
}

#[test]
fn steady_state_methods_check_ranges_before_selecting_the_engine() {
    let main = valid();
    for (method, name) in [
        (Method::Transient, "Steady State Transient"),
        (
            Method::FiniteDifferenceJacobian,
            "Finite-difference Jacobian",
        ),
        (Method::BroydenUpdateJacobian, "Broyden update Jacobian"),
    ] {
        let mut draft = SteadyStateDraft {
            method,
            ..main.clone()
        };
        for (search, check) in [("-1", "4"), ("2", "2"), ("3", "2")] {
            draft.values = ["0", search, check, "0.5"].map(str::to_owned);
            assert_eq!(draft.request().unwrap_err(), TIME_RANGE_ERROR);
        }
        let mut state = SteadyStateState::default();
        let session = open(&mut state).session;
        draft.values = ["0", "2m", "5m", "0.5"].map(str::to_owned);
        let accepted = accept(&mut state, &session, draft).request.unwrap();
        assert_eq!(state.shared.method, method);
        assert!((state.shared.searching - 0.002).abs() < 1e-12);
        assert!((state.shared.checking - 0.005).abs() < 1e-12);
        assert!((state.shared.accuracy - 0.005).abs() < 1e-12);
        if method == Method::Transient {
            let settings = accepted.request().unwrap();
            assert!((settings.accuracy - 0.005).abs() < 1e-12);
            assert!((settings.search_until - 0.002).abs() < 1e-12);
            assert!((settings.check_until - 0.005).abs() < 1e-12);
            continue;
        }
        let why = accepted.request().unwrap_err();
        assert!(why.starts_with(name) && why.contains("unavailable"));
        assert!(!why.contains(".TRAN"));
    }
    assert!(
        SteadyStateDraft {
            integration_order: 3,
            ..main.clone()
        }
        .request()
        .unwrap_err()
        .contains("integration order")
    );
    assert!(
        SteadyStateDraft {
            values: ["NaN", "2", "4", "0.5"].map(str::to_owned),
            ..main
        }
        .request()
        .unwrap_err()
        .contains("finite")
    );
}

#[test]
fn transport_refuses_unknown_controls_and_wrong_array_lengths() {
    let mut value = serde_json::to_value(valid()).unwrap();
    value["method"] = "newton".into();
    assert!(serde_json::from_value::<SteadyStateDraft>(value).is_err());
    assert!(
        serde_json::from_value::<SteadyStateAction>(
            serde_json::json!({"type":"open","owner":"forged"})
        )
        .is_err()
    );
    assert!(
        serde_json::from_value::<OptionsDraft>(serde_json::json!({"values":["1","2"]})).is_err()
    );
}

#[test]
fn nonfinite_edits_round_trip_as_text_but_cannot_start_a_solver() {
    let mut state = SteadyStateState::default();
    let session = open(&mut state).session;
    let mut main = valid();
    main.values[0] = "NaN".into();
    let reply = accept(&mut state, &session, main);
    let request = reply.request.as_ref().unwrap();
    assert_eq!(request.values[0], "NaN");
    assert!(request.request().unwrap_err().contains("finite"));
    assert!(state.record.start.is_nan());
    assert_eq!(
        serde_json::to_value(reply).unwrap()["info"]["main"]["values"][0],
        "NaN"
    );
}

#[test]
fn a_range_error_stays_first_when_final_accuracy_is_also_invalid() {
    let mut state = SteadyStateState::default();
    let session = open(&mut state).session;
    let main = SteadyStateDraft {
        values: ["1", "5", "5", "bad"].map(str::to_owned),
        method: Method::FiniteDifferenceJacobian,
        ..valid()
    };
    let reply = accept(&mut state, &session, main);
    assert!(reply.request.is_none());
    assert_eq!(reply.info.unwrap().error.as_deref(), Some(TIME_RANGE_ERROR));
    assert_eq!(state.shared.method, Method::FiniteDifferenceJacobian);
    assert_eq!(state.shared.accuracy.to_bits(), 0.0_f64.to_bits());
    assert_eq!(state.record.start.to_bits(), 0.0_f64.to_bits());
    assert!(state.guard.first.is_none());
}

#[test]
fn opening_options_keeps_unparsed_parent_edits_and_cancel_discards_child_edits() {
    let mut state = SteadyStateState::default();
    let session = open(&mut state).session;
    let mut main = valid();
    main.values[0] = "unparsed".into();
    state
        .handle(SteadyStateAction::OpenOptions {
            session: session.clone(),
            main: main.clone(),
        })
        .unwrap();
    state.child.as_mut().unwrap().draft.values[0] = "42".into();
    let reply = state
        .handle(SteadyStateAction::CancelOptions {
            session: session.clone(),
        })
        .unwrap();
    assert_eq!(reply.info.unwrap().main, main);
    assert_eq!(state.record.start.to_bits(), 0.0_f64.to_bits());
    let reply = state
        .handle(SteadyStateAction::OpenOptions { session, main })
        .unwrap();
    assert_eq!(reply.info.unwrap().options.unwrap().values[0], "0");
}
