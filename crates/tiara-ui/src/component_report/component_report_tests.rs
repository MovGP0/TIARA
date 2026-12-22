use super::*;

mod tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum CreateStep {
        Colors,
        List,
        Title(usize, String),
        ValueKind(usize, u8),
        PicklistStyle(usize, u8),
        EditStyle(usize, u8),
        Flag(usize, bool),
        Help(u32),
    }

    #[derive(Debug, Default)]
    struct CreateHost {
        steps: Vec<CreateStep>,
    }

    impl ComponentReportCreateHost for CreateHost {
        fn blend_form_colors(&mut self) {
            self.steps.push(CreateStep::Colors);
        }

        fn create_private_list(&mut self) {
            self.steps.push(CreateStep::List);
        }

        fn localize(&mut self, message_id: u16) -> String {
            format!("title:{message_id:#06x}")
        }

        fn set_column_title(&mut self, column: usize, title: &str) {
            self.steps.push(CreateStep::Title(column, title.to_owned()));
        }

        fn set_column_value_kind(&mut self, column: usize, kind: u8) {
            self.steps.push(CreateStep::ValueKind(column, kind));
        }

        fn set_column_picklist_style(&mut self, column: usize, style: u8) {
            self.steps.push(CreateStep::PicklistStyle(column, style));
        }

        fn set_column_edit_style(&mut self, column: usize, style: u8) {
            self.steps.push(CreateStep::EditStyle(column, style));
        }

        fn set_column_flag(&mut self, column: usize, value: bool) {
            self.steps.push(CreateStep::Flag(column, value));
        }

        fn set_help_context(&mut self, context: u32) {
            self.steps.push(CreateStep::Help(context));
        }
    }

    #[test]
    fn create_configures_both_columns_before_assigning_the_help_context() {
        let mut host = CreateHost::default();

        create_component_report(&mut host);

        assert_eq!(
            host.steps,
            [
                CreateStep::Colors,
                CreateStep::List,
                CreateStep::Title(0, format!("title:{:#06x}", COLUMN_TITLE_MESSAGE_IDS[0])),
                CreateStep::ValueKind(0, COLUMN_VALUE_KIND),
                CreateStep::PicklistStyle(0, COLUMN_PICKLIST_STYLE),
                CreateStep::EditStyle(0, COLUMN_EDIT_STYLES[0]),
                CreateStep::Title(1, format!("title:{:#06x}", COLUMN_TITLE_MESSAGE_IDS[1])),
                CreateStep::ValueKind(1, COLUMN_VALUE_KIND),
                CreateStep::PicklistStyle(1, COLUMN_PICKLIST_STYLE),
                CreateStep::EditStyle(1, COLUMN_EDIT_STYLES[1]),
                CreateStep::Flag(1, true),
                CreateStep::Help(HELP_CONTEXT),
            ]
        );
    }

    const MARKER: &str = "<edit>";

    #[test]
    fn the_select_cell_style_depends_on_the_cells_own_text() {
        assert_eq!(select_report_cell("", MARKER), EDIT_STYLE_EMPTY_CELL);
        assert_eq!(select_report_cell(MARKER, MARKER), EDIT_STYLE_MARKED_CELL);
        assert_eq!(select_report_cell("10k", MARKER), EDIT_STYLE_PLAIN_CELL);
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum PaintStep {
        Prepare(CellRect),
        Text(String, CellRect, u32),
    }

    #[derive(Debug, Default)]
    struct Painter {
        steps: Vec<PaintStep>,
    }

    impl ReportCellPainter for Painter {
        fn prepare_cell(&mut self, rect: CellRect) {
            self.steps.push(PaintStep::Prepare(rect));
        }

        fn draw_cell_text(&mut self, text: &str, rect: CellRect, flags: u32) {
            self.steps
                .push(PaintStep::Text(text.to_owned(), rect, flags));
        }
    }

    const CELL: CellRect = CellRect {
        left: 10,
        top: 20,
        right: 110,
        bottom: 40,
    };

    #[test]
    fn only_a_marked_row_is_painted_and_it_is_inset_on_every_side() {
        let mut painter = Painter::default();

        assert!(draw_report_cell(MARKER, MARKER, "R1", CELL, &mut painter));

        let inset = CELL.inset(MARKED_CELL_INSET);
        assert_eq!(
            inset,
            CellRect {
                left: 12,
                top: 22,
                right: 108,
                bottom: 38,
            }
        );
        assert_eq!(
            painter.steps,
            [
                PaintStep::Prepare(inset),
                PaintStep::Text("R1".to_owned(), inset, MARKED_CELL_DRAW_FLAGS),
            ]
        );
    }

    #[test]
    fn an_unmarked_row_is_left_to_the_grids_own_painting() {
        let mut painter = Painter::default();

        assert!(!draw_report_cell("10k", MARKER, "R1", CELL, &mut painter));

        assert!(painter.steps.is_empty());
    }

    const SEPARATORS: ReportSeparators = ReportSeparators {
        value_terminator: '[',
        entry: '=',
    };

    #[test]
    fn the_stripped_value_drops_the_terminator_and_the_character_before_it() {
        assert_eq!(stripped_display_value("10k [ohm]", '['), "10k");
        assert_eq!(stripped_display_value("10k", '['), "");
        assert_eq!(stripped_display_value("[", '['), "");
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum EditStep {
        Edit(u64),
        Style(u8),
        Cell(usize, usize, String),
        Entry(usize, String),
        Release(u64),
    }

    #[derive(Debug, Default)]
    struct EditorHost {
        texts: Vec<String>,
        reads: usize,
        steps: Vec<EditStep>,
    }

    impl ReportPropertyEditorHost for EditorHost {
        fn row_component(&mut self, _row: usize) -> u64 {
            42
        }

        fn display_text(&mut self, _component: u64) -> String {
            let text = self.texts.get(self.reads).cloned().unwrap_or_default();
            self.reads += 1;
            text
        }

        fn edit_component(&mut self, component: u64) {
            self.steps.push(EditStep::Edit(component));
        }

        fn set_value_column_edit_style(&mut self, style: u8) {
            self.steps.push(EditStep::Style(style));
        }

        fn set_cell_text(&mut self, column: usize, row: usize, text: &str) {
            self.steps
                .push(EditStep::Cell(column, row, text.to_owned()));
        }

        fn row_name(&mut self, _row: usize) -> String {
            "R1".to_owned()
        }

        fn set_row_entry(&mut self, row: usize, entry: &str) {
            self.steps.push(EditStep::Entry(row, entry.to_owned()));
        }

        fn release_component(&mut self, component: u64) {
            self.steps.push(EditStep::Release(component));
        }
    }

    #[test]
    fn an_edited_value_updates_the_cell_the_entry_and_the_edit_style() {
        let mut host = EditorHost {
            texts: vec!["10k [ohm]".to_owned(), "22k [ohm]".to_owned()],
            ..EditorHost::default()
        };

        assert!(edit_report_row(3, SEPARATORS, &mut host));

        assert_eq!(
            host.steps,
            [
                EditStep::Edit(42),
                EditStep::Style(EDIT_STYLE_PLAIN_CELL),
                EditStep::Cell(VALUE_COLUMN, 3, "22k".to_owned()),
                EditStep::Entry(3, "R1=22k [ohm]".to_owned()),
                EditStep::Release(42),
            ]
        );
    }

    #[test]
    fn an_unchanged_value_only_opens_and_releases_the_component() {
        let mut host = EditorHost {
            texts: vec!["10k [ohm]".to_owned(), "10k [ohm]".to_owned()],
            ..EditorHost::default()
        };

        assert!(!edit_report_row(3, SEPARATORS, &mut host));

        assert_eq!(host.steps, [EditStep::Edit(42), EditStep::Release(42)]);
    }

    #[test]
    fn every_close_reports_the_free_action() {
        assert_eq!(close_component_report(), CloseAction::Free);
        assert_eq!(close_component_report(), CloseAction::Free);
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum TeardownStep {
        List,
        Instance,
        Live(ReportDocument),
        Release(ReportDocument),
    }

    #[derive(Debug, Default)]
    struct TeardownHost {
        live: bool,
        steps: Vec<TeardownStep>,
    }

    impl ComponentReportTeardownHost for TeardownHost {
        fn release_private_list(&mut self) {
            self.steps.push(TeardownStep::List);
        }

        fn clear_window_instance(&mut self) {
            self.steps.push(TeardownStep::Instance);
        }

        fn document_is_live(&mut self, document: ReportDocument) -> bool {
            self.steps.push(TeardownStep::Live(document));
            self.live
        }

        fn release_document(&mut self, document: ReportDocument) {
            self.steps.push(TeardownStep::Release(document));
        }
    }

    #[test]
    fn destroy_notifies_only_a_document_that_still_resolves() {
        let mut live = TeardownHost {
            live: true,
            steps: Vec::new(),
        };
        assert!(destroy_component_report(Some(ReportDocument(7)), &mut live));
        assert_eq!(
            live.steps,
            [
                TeardownStep::List,
                TeardownStep::Instance,
                TeardownStep::Live(ReportDocument(7)),
                TeardownStep::Release(ReportDocument(7)),
            ]
        );

        let mut stale = TeardownHost::default();
        assert!(!destroy_component_report(
            Some(ReportDocument(7)),
            &mut stale
        ));
        assert_eq!(stale.steps.len(), 3);
    }

    #[test]
    fn destroy_still_releases_the_list_without_a_document() {
        let mut host = TeardownHost::default();

        assert!(!destroy_component_report(None, &mut host));

        assert_eq!(host.steps, [TeardownStep::List, TeardownStep::Instance]);
    }
}

mod picklist_tests {
    use super::*;

    #[test]
    fn each_category_keeps_the_number_the_filler_expects() {
        assert_eq!(ModelCategory::Spice.kind(), 0);
        assert_eq!(ModelCategory::SecondSection.kind(), 1);
        assert_eq!(ModelCategory::ThirdSection.kind(), 2);
        assert_eq!(ModelCategory::Diode.kind(), 3);
        assert_eq!(ModelCategory::Mixed.kind(), 4);
        assert_eq!(ModelCategory::OtherSemiconductor.kind(), 5);
    }

    #[test]
    fn four_of_the_six_section_names_are_compiled_in() {
        assert_eq!(ModelCategory::Spice.section_name(), Some("Spice"));
        assert_eq!(ModelCategory::Diode.section_name(), Some("Diode"));
        assert_eq!(ModelCategory::Mixed.section_name(), Some("Mixed"));
        assert_eq!(
            ModelCategory::OtherSemiconductor.section_name(),
            Some("OtherSC")
        );
        assert_eq!(ModelCategory::SecondSection.section_name(), None);
        assert_eq!(ModelCategory::ThirdSection.section_name(), None);
    }

    #[test]
    fn the_general_tests_short_circuit_every_section_below_them() {
        for row in [
            RowKind {
                general_object: true,
                ..RowKind::default()
            },
            RowKind {
                general_type: true,
                ..RowKind::default()
            },
        ] {
            // Even with every section test also answering yes.
            let row = RowKind {
                spice_model: true,
                diode: true,
                second_section: true,
                third_section: true,
                other_semiconductor: true,
                ..row
            };
            assert_eq!(picklist_source(row), PicklistSource::General);
        }
    }

    #[test]
    fn each_section_test_picks_its_own_section() {
        for (row, expected) in [
            (
                RowKind {
                    spice_model: true,
                    ..RowKind::default()
                },
                ModelCategory::Spice,
            ),
            (
                RowKind {
                    diode: true,
                    ..RowKind::default()
                },
                ModelCategory::Diode,
            ),
            (
                RowKind {
                    second_section: true,
                    ..RowKind::default()
                },
                ModelCategory::SecondSection,
            ),
            (
                RowKind {
                    third_section: true,
                    ..RowKind::default()
                },
                ModelCategory::ThirdSection,
            ),
            (
                RowKind {
                    other_semiconductor: true,
                    ..RowKind::default()
                },
                ModelCategory::OtherSemiconductor,
            ),
        ] {
            assert_eq!(picklist_source(row), PicklistSource::Catalogue(expected));
        }
    }

    #[test]
    fn a_row_none_of_the_tests_recognise_falls_back_to_the_mixed_section() {
        assert_eq!(
            picklist_source(RowKind::default()),
            PicklistSource::Catalogue(ModelCategory::Mixed)
        );
    }

    #[test]
    fn the_spice_test_wins_over_every_other_section() {
        let row = RowKind {
            spice_model: true,
            diode: true,
            second_section: true,
            third_section: true,
            other_semiconductor: true,
            ..RowKind::default()
        };

        assert_eq!(
            picklist_source(row),
            PicklistSource::Catalogue(ModelCategory::Spice)
        );
    }

    #[test]
    fn a_name_without_a_separator_belongs_to_the_shipped_library() {
        assert_eq!(
            split_library("BC547", ':'),
            ("TINA".to_owned(), "BC547".to_owned())
        );
    }

    #[test]
    fn a_name_with_a_separator_names_its_own_library() {
        assert_eq!(
            split_library("MyLib:BC547", ':'),
            ("MyLib".to_owned(), "BC547".to_owned())
        );
    }

    #[derive(Debug, Default)]
    struct Report {
        text: Option<String>,
        kind: RowKind,
        filled: Option<(Option<ModelCategory>, String)>,
        reported_missing: bool,
    }

    impl PicklistHost for Report {
        fn row_text(&mut self, _row: usize) -> Option<String> {
            self.text.clone()
        }

        fn row_kind(&mut self, _row: usize) -> RowKind {
            self.kind
        }

        fn component_name(&mut self, text: &str) -> String {
            text.trim_matches(|c| c == '<' || c == '>').to_owned()
        }

        fn fill_from_catalogue(&mut self, category: ModelCategory, name: &str) {
            self.filled = Some((Some(category), name.to_owned()));
        }

        fn fill_from_general(&mut self, name: &str) {
            self.filled = Some((None, name.to_owned()));
        }

        fn report_missing_row(&mut self) {
            self.reported_missing = true;
        }
    }

    #[test]
    fn a_row_with_no_data_reports_it_and_fills_nothing() {
        let mut host = Report::default();

        assert_eq!(picklist_dropdown(&mut host, 3), None);
        assert!(host.reported_missing);
        assert!(host.filled.is_none());
    }

    #[test]
    fn a_catalogue_row_is_filled_from_its_section_under_the_cut_out_name() {
        let mut host = Report {
            text: Some("<BC547>".to_owned()),
            kind: RowKind {
                diode: true,
                ..RowKind::default()
            },
            ..Report::default()
        };

        assert_eq!(
            picklist_dropdown(&mut host, 1),
            Some(PicklistSource::Catalogue(ModelCategory::Diode))
        );
        assert_eq!(
            host.filled,
            Some((Some(ModelCategory::Diode), "BC547".to_owned()))
        );
        assert!(!host.reported_missing);
    }

    #[test]
    fn a_general_row_never_reaches_the_catalogue() {
        let mut host = Report {
            text: Some("<R1>".to_owned()),
            kind: RowKind {
                general_object: true,
                ..RowKind::default()
            },
            ..Report::default()
        };

        assert_eq!(
            picklist_dropdown(&mut host, 0),
            Some(PicklistSource::General)
        );
        assert_eq!(host.filled, Some((None, "R1".to_owned())));
    }
}
