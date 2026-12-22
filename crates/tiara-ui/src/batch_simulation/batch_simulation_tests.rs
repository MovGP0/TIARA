use super::*;

mod tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum RunnerEvent {
        Preflight(AnalysisKind),
        Run(AnalysisKind),
    }

    #[derive(Default)]
    struct Runner {
        skip: Option<AnalysisKind>,
        events: Vec<RunnerEvent>,
    }

    impl BatchAnalysisRunner for Runner {
        fn preflight(&mut self, kind: AnalysisKind) -> PreflightOutcome {
            self.events.push(RunnerEvent::Preflight(kind));
            if self.skip == Some(kind) {
                PreflightOutcome::Skip
            } else {
                PreflightOutcome::Ready
            }
        }

        fn run(&mut self, kind: AnalysisKind) {
            self.events.push(RunnerEvent::Run(kind));
        }
    }

    #[test]
    fn first_error_latch_reports_once_until_cleared() {
        let mut latch = FirstErrorLatch::default();
        assert_eq!(latch.report_first("first"), Some("first"));
        assert_eq!(latch.report_first("second"), None);
        latch.clear();
        assert_eq!(latch.report_first("retry"), Some("retry"));
    }

    #[test]
    fn validation_ignores_include_flags_and_commits_valid_frames_independently() {
        let mut window = Window::default();
        for kind in AnalysisKind::ALL {
            window.update(Message::FrameValueChanged(kind, kind.caption().to_owned()));
        }
        window.set_frame_validation(
            AnalysisKind::AcTransfer,
            FrameValidation::CrossField("invalid AC range".to_owned()),
        );
        window.update(Message::IncludeChanged(AnalysisKind::Noise, true));

        assert_eq!(window.validate_and_commit(), Ok(()));

        assert_eq!(
            window.settings().frame_value(AnalysisKind::Transient),
            "Transient"
        );
        assert_eq!(window.settings().frame_value(AnalysisKind::AcTransfer), "");
        assert_eq!(
            window.settings().frame_value(AnalysisKind::DcTransfer),
            "DC Transfer"
        );
        assert_eq!(window.settings().frame_value(AnalysisKind::Noise), "Noise");
        assert!(window.settings().include().contains(AnalysisKind::Noise));
    }

    #[test]
    fn parser_error_stops_later_collection_and_include_commit() {
        let mut window = Window::default();
        window.update(Message::FrameValueChanged(
            AnalysisKind::Transient,
            "transient".to_owned(),
        ));
        window.set_frame_validation(
            AnalysisKind::AcTransfer,
            FrameValidation::Parser("not a number".to_owned()),
        );
        window.update(Message::FrameValueChanged(
            AnalysisKind::DcTransfer,
            "dc".to_owned(),
        ));
        window.update(Message::IncludeChanged(AnalysisKind::Noise, true));

        assert!(window.validate_and_commit().is_err());
        assert_eq!(
            window.settings().frame_value(AnalysisKind::Transient),
            "transient"
        );
        assert_eq!(window.settings().frame_value(AnalysisKind::DcTransfer), "");
        assert!(!window.settings().include().contains(AnalysisKind::Noise));
    }

    #[test]
    fn close_query_vetoes_any_error_and_resets_all_latches() {
        let mut window = Window::default();
        window.set_frame_validation(
            AnalysisKind::Transient,
            FrameValidation::CrossField("range".to_owned()),
        );
        assert_eq!(window.validate_and_commit(), Ok(()));
        assert!(!window.query_close());
        assert!(window.query_close());
    }

    #[test]
    fn dispatcher_uses_fixed_order_and_continues_after_skip() {
        let mut settings = BatchSettings::default();
        for kind in AnalysisKind::ALL {
            settings.include.set(kind, true);
        }
        let mut runner = Runner {
            skip: Some(AnalysisKind::AcTransfer),
            ..Runner::default()
        };

        dispatch_enabled_analyses(&settings, &mut runner);

        assert_eq!(
            runner.events,
            vec![
                RunnerEvent::Preflight(AnalysisKind::Transient),
                RunnerEvent::Run(AnalysisKind::Transient),
                RunnerEvent::Preflight(AnalysisKind::AcTransfer),
                RunnerEvent::Preflight(AnalysisKind::DcTransfer),
                RunnerEvent::Run(AnalysisKind::DcTransfer),
                RunnerEvent::Preflight(AnalysisKind::Noise),
                RunnerEvent::Run(AnalysisKind::Noise),
            ]
        );
    }

    #[test]
    fn launcher_destroys_each_dialog_and_dispatches_only_result_one() {
        let mut settings = BatchSettings::default();
        settings.include.set(AnalysisKind::Transient, true);
        let mut launcher = DialogLauncher::default();
        let mut runner = Runner::default();

        launcher.open_dialog();
        launcher.finish_modal_dialog(2, &settings, &mut runner);
        assert!(!launcher.is_open());
        assert!(runner.events.is_empty());

        launcher.open_dialog();
        launcher.finish_modal_dialog(1, &settings, &mut runner);
        assert_eq!(launcher.generation(), 2);
        assert_eq!(launcher.destroyed_count(), 2);
        assert_eq!(
            runner.events,
            vec![
                RunnerEvent::Preflight(AnalysisKind::Transient),
                RunnerEvent::Run(AnalysisKind::Transient),
            ]
        );
    }

    #[test]
    fn iced_accept_message_validates_without_a_live_window() {
        let mut window = Window::default();
        window.update(Message::IncludeChanged(AnalysisKind::Transient, true));
        window.update(Message::Accept);

        assert_eq!(window.modal_result(), Some(1));
        assert!(
            window
                .settings()
                .include()
                .contains(AnalysisKind::Transient)
        );
    }
}

mod batch_create_tests {
    use super::*;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Step {
        BindFiles(CircuitHandle),
        RestoreSettings,
        BindResults(CircuitHandle),
        ClearProgress,
        Options(BatchOptions),
        HideUnavailable,
        Help(u32),
    }

    #[derive(Debug, Default)]
    struct Dialog {
        circuit: CircuitHandle,
        circuit_reads: usize,
        saved: [bool; 4],
        steps: Vec<Step>,
    }

    impl BatchSimulationCreateHost for Dialog {
        fn current_circuit(&mut self) -> CircuitHandle {
            self.circuit_reads += 1;
            self.circuit
        }

        fn bind_file_list(&mut self, circuit: CircuitHandle) {
            self.steps.push(Step::BindFiles(circuit));
        }

        fn bind_results_list(&mut self, circuit: CircuitHandle) {
            self.steps.push(Step::BindResults(circuit));
        }

        fn restore_analysis_settings(&mut self) {
            self.steps.push(Step::RestoreSettings);
        }

        fn clear_progress(&mut self) {
            self.steps.push(Step::ClearProgress);
        }

        fn saved_options(&mut self) -> [bool; 4] {
            self.saved
        }

        fn apply_options(&mut self, options: BatchOptions) {
            self.steps.push(Step::Options(options));
        }

        fn hide_unavailable_control(&mut self) {
            self.steps.push(Step::HideUnavailable);
        }

        fn set_help_context(&mut self, context: u32) {
            self.steps.push(Step::Help(context));
        }
    }

    #[test]
    fn both_lists_bind_to_the_same_circuit_read_twice() {
        let mut host = Dialog {
            circuit: CircuitHandle(7),
            ..Dialog::default()
        };

        create_batch_simulation(&mut host);

        assert_eq!(host.circuit_reads, 2);
        assert!(host.steps.contains(&Step::BindFiles(CircuitHandle(7))));
        assert!(host.steps.contains(&Step::BindResults(CircuitHandle(7))));
    }

    #[test]
    fn the_four_options_are_restored_in_the_saved_order() {
        let mut host = Dialog {
            saved: [true, false, true, true],
            ..Dialog::default()
        };

        let options = create_batch_simulation(&mut host);

        assert_eq!(options.as_array(), [true, false, true, true]);
        assert!(host.steps.contains(&Step::Options(options)));
    }

    #[test]
    fn the_options_survive_a_round_trip_through_the_saved_bytes() {
        let options = BatchOptions::from_array([false, true, true, false]);
        assert_eq!(BatchOptions::from_array(options.as_array()), options);
    }

    #[test]
    fn the_dialog_hides_its_unavailable_control_and_registers_its_help_topic() {
        let mut host = Dialog::default();
        create_batch_simulation(&mut host);

        assert!(host.steps.contains(&Step::HideUnavailable));
        assert_eq!(host.steps.last(), Some(&Step::Help(0x04b1)));
    }
}
