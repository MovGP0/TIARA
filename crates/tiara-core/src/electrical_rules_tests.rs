use super::*;

mod tests {
    use super::*;

    fn target(page: u64, object: u64) -> ResultTarget {
        ResultTarget {
            page: PageId(page),
            object: ObjectId(object),
            text_identifier: None,
        }
    }

    fn pin(name: &str, electrical_type: PinElectricalType, object: u64) -> ErcPin {
        ErcPin {
            name: name.to_owned(),
            electrical_type,
            target: target(1, object),
        }
    }

    #[test]
    fn automatic_check_requires_every_gate() {
        assert!(should_run_automatic_check(1, 0, false, true, false));
        assert!(should_run_automatic_check(1, 1, false, true, false));
        assert!(!should_run_automatic_check(
            MANUAL_RECHECK_MODE,
            0,
            false,
            true,
            false
        ));
        assert!(!should_run_automatic_check(1, 2, false, true, false));
        assert!(!should_run_automatic_check(1, 0, true, true, false));
        assert!(!should_run_automatic_check(1, 0, false, false, false));
        assert!(!should_run_automatic_check(1, 0, false, true, true));
    }

    #[test]
    fn presentation_policy_preserves_broad_and_narrow_paths() {
        assert!(should_present_automatic_result(100, 0, true));
        assert!(should_present_automatic_result(0, 100, true));
        assert!(!should_present_automatic_result(100, 0, false));
        assert!(should_present_automatic_result(101, 0, false));
        assert!(!should_present_automatic_result(0, 100, false));
    }

    #[test]
    fn encoded_issue_count_uses_the_recovered_threshold() {
        assert!(
            !CheckReport {
                packed_result: 99,
                rows: Vec::new(),
            }
            .has_issue_counts()
        );
        assert!(
            CheckReport {
                packed_result: 100,
                rows: Vec::new(),
            }
            .has_issue_counts()
        );
    }

    #[test]
    fn recovered_engine_rebuilds_connectivity_and_runs_all_proven_passes() {
        let settings = ElectricalRulesSettings {
            rules: ErcOptions {
                matrix: crate::analysis_options::ErcMatrix::built_in_defaults(),
                apply_rules: true,
                warn_unconnected_pins: true,
                check_unconnected_wires: true,
            },
            presentation: PresentationOptions::default(),
        };
        let duplicate_one = ErcComponent {
            identifier: "R1".to_owned(),
            single_jumper: true,
            target: target(1, 20),
        };
        let duplicate_two = ErcComponent {
            identifier: "R1".to_owned(),
            single_jumper: false,
            target: target(1, 21),
        };
        let mut schematic = ErcSchematic {
            detailed_checks_available: true,
            connectivity_source: vec![
                ErcNode {
                    name: "N1".to_owned(),
                    pins: vec![
                        pin("U1.OUT", PinElectricalType::Output, 1),
                        pin("U2.OUT", PinElectricalType::Output, 2),
                    ],
                    ..ErcNode::default()
                },
                ErcNode {
                    name: "N2".to_owned(),
                    pins: vec![pin("U3.IN", PinElectricalType::Input, 3)],
                    ..ErcNode::default()
                },
            ],
            connectivity_cache: vec![ErcNode {
                name: "stale".to_owned(),
                ..ErcNode::default()
            }],
            wires: vec![ErcWire {
                name: "W1".to_owned(),
                connected: false,
                target: target(1, 10),
            }],
            components: vec![duplicate_one, duplicate_two],
            ..ErcSchematic::default()
        };

        let report = run_electrical_rules_check(&mut schematic, &settings, MANUAL_RECHECK_MODE);

        assert_eq!(schematic.connectivity_cache, schematic.connectivity_source);
        assert_eq!(report.packed_result, 400_100);
        assert!(
            report
                .rows
                .iter()
                .any(|row| { row.metadata.as_deref() == Some("error") && row.targets.len() == 2 })
        );
        assert!(
            report
                .rows
                .iter()
                .any(|row| { row.message == "Duplicate identifier: R1" && row.targets.len() == 2 })
        );
        assert_eq!(schematic.engine_messages, report.rows);
    }

    #[test]
    fn recovered_engine_honors_rule_wire_and_recursion_switches() {
        let settings = ElectricalRulesSettings {
            rules: ErcOptions {
                matrix: crate::analysis_options::ErcMatrix::default(),
                apply_rules: false,
                warn_unconnected_pins: false,
                check_unconnected_wires: true,
            },
            presentation: PresentationOptions::default(),
        };
        let nested = ErcSchematic {
            detailed_checks_available: true,
            wires: vec![ErcWire {
                name: "nested".to_owned(),
                connected: false,
                target: target(2, 30),
            }],
            ..ErcSchematic::default()
        };
        let mut schematic = ErcSchematic {
            detailed_checks_available: true,
            connectivity_source: vec![ErcNode {
                name: "N1".to_owned(),
                pins: vec![pin("U1.IN", PinElectricalType::Input, 1)],
                ..ErcNode::default()
            }],
            wires: vec![ErcWire {
                name: "top".to_owned(),
                connected: true,
                target: target(1, 10),
            }],
            nested_schematics: vec![nested],
            ..ErcSchematic::default()
        };

        let report = run_electrical_rules_check(&mut schematic, &settings, 1);

        assert_eq!(report.packed_result, 0);
        assert!(!report.rows.iter().any(|row| row.message.contains("nested")));

        let mut recursive_settings = settings;
        recursive_settings.presentation.recurse = true;
        let report = run_electrical_rules_check(&mut schematic, &recursive_settings, 1);
        assert_eq!(report.packed_result, 100_000);
        assert!(
            report
                .rows
                .iter()
                .any(|row| row.message == "Unconnected wire: nested")
        );
    }

    #[test]
    fn initialization_failure_skips_details_and_keeps_packed_status() {
        let mut schematic = ErcSchematic {
            initialization_status: -3,
            detailed_checks_available: false,
            connectivity_source: vec![ErcNode {
                name: "not-checked".to_owned(),
                floating: true,
                ..ErcNode::default()
            }],
            ..ErcSchematic::default()
        };

        let report = run_electrical_rules_check(
            &mut schematic,
            &ElectricalRulesSettings::default(),
            MANUAL_RECHECK_MODE,
        );

        assert_eq!(report.packed_result, 3);
        assert_eq!(schematic.connectivity_cache, schematic.connectivity_source);
        assert!(
            report
                .rows
                .iter()
                .any(|row| { row.message == "Connectivity initialization status: -3" })
        );
        assert!(
            !report
                .rows
                .iter()
                .any(|row| row.message.contains("not-checked"))
        );
    }
}

mod built_in_matrix_tests {
    use super::*;

    #[test]
    fn only_two_letters_mean_anything_and_both_cases_are_read() {
        assert_eq!(matrix_rule_for('W'), ErcRule::Warning);
        assert_eq!(matrix_rule_for('w'), ErcRule::Warning);
        assert_eq!(matrix_rule_for('E'), ErcRule::Error);
        assert_eq!(matrix_rule_for('e'), ErcRule::Error);

        for character in ['-', 'X', '0', ' '] {
            assert_eq!(matrix_rule_for(character), ErcRule::Blank);
        }
    }

    #[test]
    fn the_table_is_a_triangle_with_one_more_skip_in_each_column() {
        for (column, encoded) in BUILT_IN_MATRIX_COLUMNS.iter().enumerate() {
            assert_eq!(encoded.chars().count(), 9, "column {column}");
            assert_eq!(
                encoded.chars().take_while(|c| *c == MATRIX_SKIP).count(),
                column,
                "column {column}"
            );
        }
    }

    #[test]
    fn the_encoded_table_reproduces_the_built_in_defaults_exactly() {
        // The defaults were recovered from the checker that reads the matrix;
        // this table is the loader that writes it. They are independent
        // recoveries of the same data and must agree.
        let loaded = load_built_in_matrix();
        let expected = ErcMatrix::built_in_defaults();

        for row in 0..9 {
            for column in 0..9 {
                assert_eq!(
                    loaded.rule(row, column),
                    expected.rule(row, column),
                    "at ({row}, {column})"
                );
            }
        }
    }

    #[test]
    fn every_entry_the_table_writes_is_set_on_both_sides() {
        let matrix = load_built_in_matrix();

        for row in 0..9 {
            for column in 0..9 {
                assert_eq!(matrix.rule(row, column), matrix.rule(column, row));
            }
        }
    }

    #[test]
    fn a_pair_the_table_says_nothing_about_is_permitted_rather_than_unset() {
        let matrix = load_built_in_matrix();

        // Passive against passive: the table leaves it blank.
        assert_eq!(
            matrix.rule(
                PinElectricalType::Passive.matrix_index(),
                PinElectricalType::Passive.matrix_index()
            ),
            Some(ErcRule::Blank)
        );
    }

    #[test]
    fn two_outputs_on_one_node_are_an_error() {
        let matrix = load_built_in_matrix();
        let output = PinElectricalType::Output.matrix_index();

        assert_eq!(matrix.rule(output, output), Some(ErcRule::Error));
    }

    #[test]
    fn an_unconnected_pin_against_an_input_is_only_a_warning() {
        let matrix = load_built_in_matrix();

        assert_eq!(
            matrix.rule(
                PinElectricalType::Unconnected.matrix_index(),
                PinElectricalType::Input.matrix_index()
            ),
            Some(ErcRule::Warning)
        );
    }

    #[test]
    fn a_column_loads_over_whatever_was_there_before() {
        let mut matrix = ErcMatrix::default();
        load_matrix_column(&mut matrix, 0, "EEEEEEEEE");
        assert_eq!(matrix.rule(0, 0), Some(ErcRule::Error));

        load_matrix_column(&mut matrix, 0, "---------");
        assert_eq!(matrix.rule(0, 0), Some(ErcRule::Blank));
    }

    #[test]
    fn the_skip_marker_leaves_an_entry_untouched() {
        let mut matrix = ErcMatrix::default();
        load_matrix_column(&mut matrix, 1, "E--------");
        assert_eq!(matrix.rule(0, 1), Some(ErcRule::Error));

        load_matrix_column(&mut matrix, 1, ".--------");
        assert_eq!(matrix.rule(0, 1), Some(ErcRule::Error));
    }
}
