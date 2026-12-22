use super::*;

mod tests {
    use super::*;

    const SEPARATORS: IbisSeparators = IbisSeparators {
        entry: '|',
        display: ' ',
    };

    fn signal(name: &str, reference: &str) -> IbisSignal {
        IbisSignal {
            name: name.to_owned(),
            model_reference: reference.to_owned(),
        }
    }

    fn file() -> IbisFile {
        IbisFile {
            components: vec![
                IbisComponent {
                    name: "U1".to_owned(),
                    signals: vec![signal("A0", "DRV"), signal("A1", "SEL")],
                },
                IbisComponent {
                    name: "U2".to_owned(),
                    signals: vec![signal("B0", "MISSING")],
                },
            ],
            models: vec![
                IbisModel {
                    name: "DRV".to_owned(),
                    model_type: "Output".to_owned(),
                },
                IbisModel {
                    name: "FAST".to_owned(),
                    model_type: "3-state".to_owned(),
                },
                IbisModel {
                    name: "SLOW".to_owned(),
                    model_type: "Input".to_owned(),
                },
            ],
            selectors: vec![IbisModelSelector {
                name: "SEL".to_owned(),
                entries: vec!["FAST|quick edge".to_owned(), "SLOW|slow edge".to_owned()],
            }],
        }
    }

    fn shown() -> IbisImportDialog {
        let mut dialog = IbisImportDialog::default();
        dialog.create();
        dialog.show(&file(), SEPARATORS);
        dialog
    }

    #[test]
    fn create_clears_the_veto_and_the_corner_choice() {
        let mut dialog = IbisImportDialog {
            close_veto: true,
            corner_index: 2,
            ..IbisImportDialog::default()
        };

        dialog.create();

        assert!(!dialog.close_veto());
        assert_eq!(dialog.corner_index(), 0);
    }

    #[test]
    fn the_close_query_consumes_one_raised_veto() {
        let mut dialog = IbisImportDialog::default();
        dialog.raise_close_veto();

        assert!(!dialog.query_close());
        assert!(dialog.query_close());
        assert!(dialog.query_close());
    }

    #[test]
    fn showing_the_dialog_builds_all_three_lists_from_the_first_rows() {
        let dialog = shown();

        assert_eq!(dialog.components(), ["U1".to_owned(), "U2".to_owned()]);
        assert_eq!(dialog.signals(), ["A0".to_owned(), "A1".to_owned()]);
        assert_eq!(dialog.models(), ["DRV".to_owned()]);
        assert_eq!(dialog.model_type(), "Output");
        assert_eq!(dialog.staged_model(), "DRV");
    }

    #[test]
    fn a_selector_reference_lists_one_line_per_entry_and_resolves_the_first() {
        let mut dialog = shown();
        dialog.select_signal_row(1);

        dialog.signal_row_activated(&file(), SEPARATORS);

        assert_eq!(
            dialog.models(),
            ["FAST quick edge".to_owned(), "SLOW slow edge".to_owned()]
        );
        assert_eq!(dialog.staged_model(), "FAST");
        assert_eq!(dialog.model_type(), "3-state");
    }

    #[test]
    fn moving_the_model_row_resolves_from_the_selector_not_the_displayed_line() {
        let mut dialog = shown();
        dialog.select_signal_row(1);
        dialog.signal_row_activated(&file(), SEPARATORS);

        dialog.select_model_row(1);
        dialog.model_row_activated(&file(), SEPARATORS);

        assert_eq!(dialog.staged_model(), "SLOW");
        assert_eq!(dialog.model_type(), "Input");
        assert_eq!(dialog.models().len(), 2);
    }

    #[test]
    fn a_reference_that_names_neither_a_model_nor_a_selector_clears_both() {
        let mut dialog = shown();
        dialog.select_component_row(1);

        dialog.component_clicked(&file(), SEPARATORS);

        assert_eq!(dialog.signals(), ["B0".to_owned()]);
        assert!(dialog.models().is_empty());
        assert_eq!(dialog.model_type(), "");
        assert_eq!(dialog.staged_model(), "MISSING");
    }

    #[test]
    fn a_file_without_components_leaves_every_list_empty() {
        let mut dialog = IbisImportDialog::default();

        dialog.show(&IbisFile::default(), SEPARATORS);

        assert!(dialog.components().is_empty());
        assert!(dialog.signals().is_empty());
        assert!(dialog.models().is_empty());
        assert_eq!(dialog.model_type(), "");
    }

    #[test]
    fn an_entry_without_the_separator_is_taken_whole_as_the_model_name() {
        assert_eq!(
            split_selector_entry("FAST|quick", '|'),
            ("FAST".to_owned(), "quick".to_owned())
        );
        assert_eq!(
            split_selector_entry("FAST", '|'),
            ("FAST".to_owned(), String::new())
        );
        assert_eq!(
            split_selector_entry("|tail", '|'),
            (String::new(), "tail".to_owned())
        );
    }

    #[test]
    fn destroy_releases_nothing_of_its_own() {
        let dialog = shown();

        dialog.destroy();

        assert_eq!(dialog.components().len(), 2);
    }
}

mod accept_tests {
    use super::*;

    fn file() -> IbisFile {
        IbisFile {
            components: vec![IbisComponent {
                name: "PART".to_owned(),
                signals: vec![
                    IbisSignal {
                        name: "(none)".to_owned(),
                        model_reference: "OUT".to_owned(),
                    },
                    IbisSignal {
                        name: "A1".to_owned(),
                        model_reference: "OUT".to_owned(),
                    },
                    IbisSignal {
                        name: "VCC".to_owned(),
                        model_reference: "POWER".to_owned(),
                    },
                    IbisSignal {
                        name: "VSS".to_owned(),
                        model_reference: "GND".to_owned(),
                    },
                    IbisSignal {
                        name: "SPARE".to_owned(),
                        model_reference: "NC".to_owned(),
                    },
                ],
            }],
            ..IbisFile::default()
        }
    }

    fn dialog() -> IbisImportDialog {
        IbisImportDialog {
            components: vec!["PART".to_owned()],
            signals: vec![
                "(none)".to_owned(),
                "A1".to_owned(),
                "VCC".to_owned(),
                "VSS".to_owned(),
                "SPARE".to_owned(),
            ],
            ..IbisImportDialog::default()
        }
    }

    #[test]
    fn a_good_choice_is_accepted_and_takes_the_corner() {
        let mut dialog = dialog();
        dialog.select_signal_row(1);

        assert_eq!(
            dialog.accept(&file(), 2),
            AcceptOutcome::Accepted { corner_index: 2 }
        );
        assert_eq!(dialog.corner_index(), 2);
        assert!(!dialog.close_veto());
    }

    #[test]
    fn the_first_row_stands_for_no_signal_at_all() {
        let mut dialog = dialog();
        dialog.select_signal_row(SIGNAL_PLACEHOLDER_ROW);

        assert_eq!(
            dialog.accept(&file(), 2),
            AcceptOutcome::Refused(NO_SIGNAL_MESSAGE.to_owned())
        );
        assert!(dialog.close_veto());
    }

    #[test]
    fn a_refused_dialog_keeps_the_corner_it_had() {
        let mut dialog = dialog();
        dialog.select_signal_row(1);
        dialog.accept(&file(), 1);

        dialog.select_signal_row(2);
        dialog.accept(&file(), 2);

        assert_eq!(dialog.corner_index(), 1);
    }

    #[test]
    fn each_of_the_three_special_models_is_refused() {
        for (row, signal) in [(2, "VCC"), (3, "VSS"), (4, "SPARE")] {
            let mut dialog = dialog();
            dialog.select_signal_row(row);

            assert_eq!(
                dialog.accept(&file(), 0),
                AcceptOutcome::Refused(format!("{signal}{SPECIAL_MODEL_MESSAGE}"))
            );
            assert!(dialog.close_veto());
        }
    }

    #[test]
    fn the_refusal_is_by_the_model_not_by_the_signals_own_name() {
        let mut file = file();
        // A signal named like an ordinary one that resolves to a supply.
        file.components[0].signals[1].model_reference = "GND".to_owned();

        let mut dialog = dialog();
        dialog.select_signal_row(1);

        assert_eq!(
            dialog.accept(&file, 0),
            AcceptOutcome::Refused(format!("A1{SPECIAL_MODEL_MESSAGE}"))
        );
    }

    #[test]
    fn a_signal_merely_named_after_a_supply_is_still_importable() {
        let mut file = file();
        file.components[0].signals[2].model_reference = "OUT".to_owned();

        let mut dialog = dialog();
        dialog.select_signal_row(2);

        assert_eq!(
            dialog.accept(&file, 0),
            AcceptOutcome::Accepted { corner_index: 0 }
        );
    }

    #[test]
    fn both_checks_run_and_the_later_message_wins() {
        // Row zero is both the placeholder and, here, a special model, so both
        // checks fail on the same accept.
        let mut file = file();
        file.components[0].signals[0].model_reference = "NC".to_owned();

        let mut dialog = dialog();
        dialog.select_signal_row(SIGNAL_PLACEHOLDER_ROW);

        assert_eq!(
            dialog.accept(&file, 0),
            AcceptOutcome::Refused(format!("(none){SPECIAL_MODEL_MESSAGE}"))
        );
    }

    #[test]
    fn the_signal_is_staged_even_when_the_choice_is_refused() {
        let mut dialog = dialog();
        dialog.select_signal_row(2);
        dialog.accept(&file(), 0);

        assert_eq!(dialog.staged_signal(), "VCC");
        assert_eq!(
            dialog.message(),
            format!("VCC{SPECIAL_MODEL_MESSAGE}").as_str()
        );
    }

    #[test]
    fn a_signal_the_file_does_not_know_is_accepted() {
        // The lookup yields no model, and no model is not one of the three.
        let mut dialog = dialog();
        dialog.signals.push("UNKNOWN".to_owned());
        dialog.select_signal_row(5);

        assert_eq!(
            dialog.accept(&file(), 0),
            AcceptOutcome::Accepted { corner_index: 0 }
        );
    }
}
