use super::*;

mod grid_editor_tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum GridStep {
        Write(usize, String),
        ComboIndex(Option<usize>),
        Visible(bool),
        Place(CellRect),
        SelfEditing(bool),
    }

    #[derive(Debug, Default)]
    struct GridHost {
        selection: Option<String>,
        cells: Vec<String>,
        entries: Vec<String>,
        steps: Vec<GridStep>,
    }

    impl LimitsGridHost for GridHost {
        fn combo_selection(&mut self) -> Option<String> {
            self.selection.clone()
        }

        fn set_component_cell(&mut self, row: usize, text: &str) {
            self.steps.push(GridStep::Write(row, text.to_owned()));
        }

        fn component_cell(&mut self, row: usize) -> String {
            self.cells.get(row).cloned().unwrap_or_default()
        }

        fn combo_index_of(&mut self, text: &str) -> Option<usize> {
            self.entries.iter().position(|entry| entry == text)
        }

        fn set_combo_index(&mut self, index: Option<usize>) {
            self.steps.push(GridStep::ComboIndex(index));
        }

        fn set_combo_visible(&mut self, visible: bool) {
            self.steps.push(GridStep::Visible(visible));
        }

        fn place_combo(&mut self, rect: CellRect) {
            self.steps.push(GridStep::Place(rect));
        }

        fn component_cell_rect(&mut self, _row: usize) -> CellRect {
            CellRect {
                left: 10,
                top: 20,
                width: 80,
                height: 18,
            }
        }

        fn set_grid_self_editing(&mut self, enabled: bool) {
            self.steps.push(GridStep::SelfEditing(enabled));
        }
    }

    #[test]
    fn a_choice_is_written_only_with_a_selection_and_a_data_row() {
        let mut ready = GridHost {
            selection: Some("R1".to_owned()),
            ..GridHost::default()
        };
        assert!(commit_component_choice(2, &mut ready));
        assert_eq!(ready.steps, [GridStep::Write(2, "R1".to_owned())]);

        let mut header = GridHost {
            selection: Some("R1".to_owned()),
            ..GridHost::default()
        };
        assert!(!commit_component_choice(0, &mut header));
        assert!(header.steps.is_empty());

        let mut unused = GridHost::default();
        assert!(!commit_component_choice(2, &mut unused));
        assert!(unused.steps.is_empty());
    }

    #[test]
    fn scrolling_only_hides_the_combo() {
        let mut host = GridHost::default();

        hide_combo_on_scroll(&mut host);

        assert_eq!(host.steps, [GridStep::Visible(false)]);
    }

    #[test]
    fn moving_onto_a_component_cell_commits_then_positions_the_combo() {
        let mut host = GridHost {
            selection: Some("R1".to_owned()),
            cells: vec![String::new(), "C2".to_owned(), "R3".to_owned()],
            entries: vec!["R1".to_owned(), "C2".to_owned(), "R3".to_owned()],
            steps: Vec::new(),
        };

        assert!(move_component_combo(1, COMPONENT_COLUMN, 2, 1, &mut host));

        assert_eq!(
            host.steps,
            [
                GridStep::Write(1, "R1".to_owned()),
                GridStep::ComboIndex(Some(2)),
                GridStep::SelfEditing(false),
                GridStep::Place(CellRect {
                    left: 10,
                    top: 20,
                    width: 81,
                    height: 19,
                }),
                GridStep::Visible(true),
            ]
        );
    }

    #[test]
    fn moving_off_the_component_column_hands_editing_back_to_the_grid() {
        let mut host = GridHost {
            selection: Some("R1".to_owned()),
            steps: Vec::new(),
            ..GridHost::default()
        };

        assert!(!move_component_combo(1, 2, 3, 1, &mut host));

        assert_eq!(
            host.steps,
            [
                GridStep::Write(1, "R1".to_owned()),
                GridStep::Visible(false),
                GridStep::SelfEditing(true),
                GridStep::ComboIndex(None),
            ]
        );
    }

    #[test]
    fn a_header_row_of_the_component_column_also_hands_editing_back() {
        let mut host = GridHost::default();

        assert!(!move_component_combo(0, COMPONENT_COLUMN, 0, 1, &mut host));

        assert!(host.steps.contains(&GridStep::SelfEditing(true)));
    }

    #[derive(Debug, Default)]
    struct EditHost {
        remembered: Vec<String>,
        normalized: Vec<String>,
    }

    impl LimitsEditHost for EditHost {
        fn remember_edit_text(&mut self, text: &str) {
            self.remembered.push(text.to_owned());
        }

        fn normalize_limit_text(&mut self, text: &str) -> String {
            self.normalized.push(text.to_owned());
            format!("[{text}]")
        }
    }

    #[test]
    fn only_limit_cells_are_remembered_and_normalized() {
        let mut host = EditHost::default();

        assert!(remember_limit_edit(1, 2, 1, "10k", &mut host));
        assert!(!remember_limit_edit(
            COMPONENT_COLUMN,
            2,
            1,
            "R1",
            &mut host
        ));
        assert!(!remember_limit_edit(1, 0, 1, "Min", &mut host));

        assert_eq!(
            normalize_limit_edit(1, 2, 1, "22k", &mut host),
            Some("[22k]".to_owned())
        );
        assert_eq!(
            normalize_limit_edit(COMPONENT_COLUMN, 2, 1, "R1", &mut host),
            None
        );

        assert_eq!(host.remembered, ["10k".to_owned()]);
        assert_eq!(host.normalized, ["22k".to_owned()]);
    }
}

mod tests {
    use super::*;

    #[derive(Default)]
    struct Formatter {
        fail_on_call: Option<usize>,
        call_count: usize,
    }

    impl LimitRecordFormatter for Formatter {
        type Error = &'static str;

        fn format(&mut self, record: &LimitRecord) -> Result<String, Self::Error> {
            self.call_count += 1;
            if self.fail_on_call == Some(self.call_count) {
                return Err("format failure");
            }
            Ok(format!(
                "[{}]|{}|{}",
                record.component, record.minimum, record.maximum
            ))
        }
    }

    fn set_row(window: &mut Window, row: usize, component: &str, minimum: &str, maximum: &str) {
        window.update(Message::CellChanged {
            row,
            column: GridColumn::Component,
            value: component.to_owned(),
        });
        window.update(Message::CellChanged {
            row,
            column: GridColumn::Minimum,
            value: minimum.to_owned(),
        });
        window.update(Message::CellChanged {
            row,
            column: GridColumn::Maximum,
            value: maximum.to_owned(),
        });
    }

    #[test]
    fn accept_clears_old_values_trims_rows_and_skips_incomplete_text() -> Result<(), &'static str> {
        let mut window = Window::new(Vec::new(), vec!["old".to_owned()]);
        set_row(&mut window, 1, "  R  ", " 1k ", " 10k ");
        window.add_new_row();
        set_row(&mut window, 2, "C", "", "5");
        let mut formatter = Formatter::default();

        window.rebuild_attached_limits(&mut formatter)?;

        assert_eq!(window.attached_limits(), ["[R]|1k|10k"]);
        assert_eq!(formatter.call_count, 1);
        Ok(())
    }

    #[test]
    fn accept_keeps_partial_rebuild_when_a_later_formatter_call_fails() {
        let mut window = Window::new(Vec::new(), vec!["old".to_owned()]);
        set_row(&mut window, 1, "R", "1", "2");
        window.add_new_row();
        set_row(&mut window, 2, "C", "3", "4");
        let mut formatter = Formatter {
            fail_on_call: Some(2),
            ..Formatter::default()
        };

        let result = window.rebuild_attached_limits(&mut formatter);

        assert_eq!(result, Err("format failure"));
        assert_eq!(window.attached_limits(), ["[R]|1|2"]);
    }

    #[test]
    fn add_preserves_valid_pending_choice_then_always_appends_and_hides_selector() {
        let mut window = Window::new(vec!["R".to_owned(), "C".to_owned()], Vec::new());
        window.update(Message::RowRemembered(1));
        window.update(Message::ComponentSelected("C".to_owned()));

        window.update(Message::AddNew);

        assert_eq!(window.rows().len(), 3);
        assert_eq!(window.rows()[1].component, "C");
        assert_eq!(window.rows()[2], LimitGridRow::default());
        assert!(!window.selector_visible());

        window.update(Message::AddNew);
        assert_eq!(window.rows().len(), 4);
    }

    #[test]
    fn add_with_no_positive_remembered_row_does_not_copy_a_choice() {
        let mut window = Window::new(vec!["R".to_owned()], Vec::new());
        window.update(Message::ComponentSelected("R".to_owned()));

        window.add_new_row();

        assert!(window.rows()[1].component.is_empty());
        assert_eq!(window.rows().len(), 3);
    }

    #[test]
    fn remove_clears_final_row_and_keeps_two_row_minimum() {
        let mut window = Window::default();
        set_row(&mut window, 1, "R", "1", "2");
        window.update(Message::RowRemembered(1));

        assert!(window.remove_last_row());

        assert_eq!(window.rows().len(), MINIMUM_ROW_COUNT);
        assert_eq!(window.rows()[1], LimitGridRow::default());
        assert!(!window.selector_visible());
    }

    #[test]
    fn remove_targets_the_final_row_instead_of_the_remembered_row() {
        let mut window = Window::default();
        set_row(&mut window, 1, "first", "1", "2");
        window.add_new_row();
        set_row(&mut window, 2, "last", "3", "4");
        window.update(Message::RowRemembered(1));

        window.remove_last_row();

        assert_eq!(window.rows().len(), 2);
        assert_eq!(window.rows()[1].component, "first");
    }

    #[test]
    fn clear_resets_grid_but_does_not_change_attached_limits() {
        let mut window = Window::new(Vec::new(), vec!["keep".to_owned()]);
        set_row(&mut window, 1, "R", "1", "2");
        window.add_new_row();
        set_row(&mut window, 2, "C", "3", "4");

        window.update(Message::Clear);

        assert_eq!(window.rows().len(), MINIMUM_ROW_COUNT);
        assert_eq!(window.rows()[1], LimitGridRow::default());
        assert_eq!(window.attached_limits(), ["keep"]);
        assert!(!window.selector_visible());
    }

    #[test]
    fn accept_message_is_host_request_until_formatter_runs() -> Result<(), &'static str> {
        let mut window = Window::default();
        set_row(&mut window, 1, "R", "1", "2");
        window.update(Message::Accept);
        assert!(window.accept_requested());

        window.rebuild_attached_limits(&mut Formatter::default())?;

        assert!(!window.accept_requested());
        Ok(())
    }
}

mod value_limits_create_tests {
    use super::*;

    #[derive(Debug, Default)]
    struct Dialog {
        lines: Vec<String>,
        headings: Option<[String; 3]>,
        rows: Vec<(usize, LimitsRow)>,
        row_count: Option<usize>,
    }

    impl ValueLimitsCreateHost for Dialog {
        fn resource_string(&mut self, id: u32) -> String {
            format!("res{id:#06x}")
        }

        fn localized(&mut self, key: &str) -> String {
            key.rsplit('_').next().unwrap_or(key).to_owned()
        }

        fn set_headings(&mut self, headings: [String; 3]) {
            self.headings = Some(headings);
        }

        fn saved_limits(&mut self) -> (Vec<String>, char) {
            (self.lines.clone(), '\u{ff}')
        }

        fn set_row(&mut self, index: usize, row: &LimitsRow) {
            self.rows.push((index, row.clone()));
        }

        fn set_row_count(&mut self, rows: usize) {
            self.row_count = Some(rows);
        }
    }

    fn line(name: &str, minimum: &str, maximum: &str) -> String {
        format!("{name}\u{ff}{minimum}\u{ff}{maximum}")
    }

    #[test]
    fn the_headings_come_from_two_different_places() {
        let mut host = Dialog::default();
        create_value_limits(&mut host);

        assert_eq!(
            host.headings,
            Some(["res0x0429".to_owned(), "Min".to_owned(), "Max".to_owned(),])
        );
    }

    #[test]
    fn a_three_field_line_becomes_a_row() {
        let mut host = Dialog {
            lines: vec![line("R", "1", "1M")],
            ..Dialog::default()
        };

        let rows = create_value_limits(&mut host);

        assert_eq!(
            rows,
            [LimitsRow {
                name: "R".to_owned(),
                minimum: "1".to_owned(),
                maximum: "1M".to_owned(),
            }]
        );
    }

    #[test]
    fn a_line_with_the_wrong_number_of_fields_is_passed_over_whole() {
        let mut host = Dialog {
            lines: vec![
                line("R", "1", "1M"),
                "C\u{ff}1p".to_owned(),
                "L\u{ff}1n\u{ff}1m\u{ff}extra".to_owned(),
                line("D", "0", "5"),
            ],
            ..Dialog::default()
        };

        let rows = create_value_limits(&mut host);

        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].name, "R");
        assert_eq!(rows[1].name, "D");
    }

    #[test]
    fn the_grid_is_still_sized_from_the_saved_lines_not_the_surviving_rows() {
        let mut host = Dialog {
            lines: vec![
                line("R", "1", "1M"),
                "broken".to_owned(),
                line("D", "0", "5"),
            ],
            ..Dialog::default()
        };

        create_value_limits(&mut host);

        assert_eq!(host.row_count, Some(3));
        assert_eq!(host.rows.len(), 2);
    }

    #[test]
    fn an_empty_settings_file_still_leaves_one_row_to_type_in() {
        let mut host = Dialog::default();
        create_value_limits(&mut host);

        assert_eq!(host.row_count, Some(1));
        assert!(host.rows.is_empty());
    }

    #[test]
    fn a_single_saved_line_also_gives_one_row() {
        assert_eq!(limits_row_count(0), 1);
        assert_eq!(limits_row_count(1), 1);
        assert_eq!(limits_row_count(2), 2);
        assert_eq!(limits_row_count(9), 9);
    }
}
