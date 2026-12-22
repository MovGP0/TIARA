use super::*;

mod tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum ToolStep {
        Cancel,
        Construct(FaultTool),
        Install(CommandHandle),
    }

    #[derive(Debug, Default)]
    struct Tools {
        steps: Vec<ToolStep>,
    }

    impl FaultToolHost for Tools {
        fn cancel_active_command(&mut self) {
            self.steps.push(ToolStep::Cancel);
        }

        fn construct_command(&mut self, tool: FaultTool) -> CommandHandle {
            self.steps.push(ToolStep::Construct(tool));
            CommandHandle(1)
        }

        fn install_command(&mut self, command: CommandHandle) {
            self.steps.push(ToolStep::Install(command));
        }
    }

    #[test]
    fn every_fault_tool_cancels_first_then_arms_its_own_command() {
        for tool in [
            FaultTool::MarkFaulty,
            FaultTool::Replace,
            FaultTool::InsertFault,
            FaultTool::RevertToOriginal,
        ] {
            let mut host = Tools::default();

            arm_fault_tool(tool, &mut host);

            assert_eq!(
                host.steps,
                [
                    ToolStep::Cancel,
                    ToolStep::Construct(tool),
                    ToolStep::Install(CommandHandle(1)),
                ]
            );
        }
    }

    #[derive(Debug, Default)]
    struct Advice {
        enabled: bool,
        index: i32,
        count: i32,
        shown: Vec<(Advisor, i32)>,
    }

    impl AdvisorHost for Advice {
        fn advisor_enabled(&mut self) -> bool {
            self.enabled
        }

        fn advice_index(&mut self) -> i32 {
            self.index
        }

        fn advice_count(&mut self) -> i32 {
            self.count
        }

        fn show_advice(&mut self, advisor: Advisor, index: i32) {
            self.index = index;
            self.shown.push((advisor, index));
        }
    }

    #[test]
    fn stepping_back_stops_at_the_first_piece_of_advice() {
        let mut host = Advice {
            enabled: true,
            index: 1,
            count: 4,
            ..Advice::default()
        };

        assert!(previous_advice(Advisor::FaultManager, &mut host));
        assert!(!previous_advice(Advisor::FaultManager, &mut host));

        assert_eq!(host.shown, [(Advisor::FaultManager, 0)]);
    }

    #[test]
    fn the_exam_panel_button_also_needs_the_advisor_switched_on() {
        let mut off = Advice {
            index: 2,
            count: 4,
            ..Advice::default()
        };
        assert!(!previous_advice(Advisor::ExamPanel, &mut off));
        assert!(off.shown.is_empty());

        let mut on = Advice {
            enabled: true,
            index: 2,
            count: 4,
            ..Advice::default()
        };
        assert!(previous_advice(Advisor::ExamPanel, &mut on));
        assert_eq!(on.shown, [(Advisor::ExamPanel, 1)]);
    }

    #[test]
    fn the_fault_manager_button_ignores_the_advisor_switch() {
        let mut host = Advice {
            index: 2,
            count: 4,
            ..Advice::default()
        };

        assert!(previous_advice(Advisor::FaultManager, &mut host));
    }

    #[test]
    fn stepping_forward_stops_on_the_last_piece_of_advice() {
        let mut host = Advice {
            index: 2,
            count: 4,
            ..Advice::default()
        };

        assert!(next_advice(&mut host));
        assert!(!next_advice(&mut host));

        assert_eq!(host.shown, [(Advisor::FaultManager, 3)]);
    }

    #[test]
    fn an_empty_advisor_never_moves() {
        let mut host = Advice::default();

        assert!(!next_advice(&mut host));
        assert!(!previous_advice(Advisor::FaultManager, &mut host));
    }

    #[derive(Debug, Default)]
    struct ExamManager {
        checked: bool,
        visible: Vec<bool>,
    }

    impl ExamManagerHost for ExamManager {
        fn menu_checked(&mut self) -> bool {
            self.checked
        }

        fn set_menu_checked(&mut self, checked: bool) {
            self.checked = checked;
        }

        fn set_panel_visible(&mut self, visible: bool) {
            self.visible.push(visible);
        }
    }

    #[test]
    fn the_panel_follows_the_menu_check_mark() {
        let mut host = ExamManager::default();

        assert!(toggle_exam_manager(&mut host));
        assert!(!toggle_exam_manager(&mut host));

        assert_eq!(host.visible, [true, false]);
        assert!(!host.checked);
    }

    #[derive(Debug, Default)]
    struct Tasks {
        selected: i32,
        open: i32,
        opened: Vec<i32>,
    }

    impl TaskGridHost for Tasks {
        fn selected_row(&mut self) -> i32 {
            self.selected
        }

        fn open_task(&mut self) -> i32 {
            self.open
        }

        fn open(&mut self, row: i32) {
            self.open = row;
            self.opened.push(row);
        }
    }

    #[test]
    fn double_clicking_a_different_task_opens_it() {
        let mut host = Tasks {
            selected: 3,
            ..Tasks::default()
        };

        assert!(task_grid_double_clicked(&mut host));

        assert_eq!(host.opened, [3]);
    }

    #[test]
    fn double_clicking_the_open_task_leaves_it_alone() {
        let mut host = Tasks {
            selected: 3,
            open: 3,
            ..Tasks::default()
        };

        assert!(!task_grid_double_clicked(&mut host));

        assert!(host.opened.is_empty());
    }

    #[derive(Debug, Default)]
    struct Versions {
        selected: i32,
        current: i32,
        shown: Vec<i32>,
        deleted: Vec<i32>,
    }

    impl CircuitVersionHost for Versions {
        fn selected_version(&mut self) -> i32 {
            self.selected
        }

        fn current_version(&mut self) -> i32 {
            self.current
        }

        fn show_version(&mut self, version: i32) {
            self.current = version;
            self.shown.push(version);
        }

        fn delete_version(&mut self, version: i32) {
            self.deleted.push(version);
        }
    }

    #[test]
    fn choosing_a_version_shows_it() {
        let mut host = Versions {
            selected: 2,
            ..Versions::default()
        };

        circuit_version_changed(&mut host);

        assert_eq!(host.shown, [2]);
    }

    #[test]
    fn deleting_a_version_falls_back_to_the_original() {
        let mut host = Versions {
            current: 2,
            ..Versions::default()
        };

        assert!(delete_circuit_version(&mut host));

        assert_eq!(host.deleted, [2]);
        assert_eq!(host.shown, [NO_VERSION]);
    }

    #[test]
    fn the_original_cannot_be_deleted() {
        let mut host = Versions::default();

        assert!(!delete_circuit_version(&mut host));

        assert!(host.deleted.is_empty());
        assert!(host.shown.is_empty());
    }
}

mod page_tests {
    use super::*;

    #[derive(Debug, Default)]
    struct Pages {
        widths: Vec<(ExamPageControl, i32)>,
    }

    impl ExamPageHost for Pages {
        fn set_active_page_width(&mut self, control: ExamPageControl, width: i32) {
            self.widths.push((control, width));
        }
    }

    #[test]
    fn every_page_control_sets_the_same_fixed_width() {
        let mut host = Pages::default();

        for control in [
            ExamPageControl::ExamMain,
            ExamPageControl::Solution,
            ExamPageControl::FaultManager,
        ] {
            exam_page_changed(control, &mut host);
        }

        assert_eq!(
            host.widths,
            [
                (ExamPageControl::ExamMain, ACTIVE_PAGE_WIDTH),
                (ExamPageControl::Solution, ACTIVE_PAGE_WIDTH),
                (ExamPageControl::FaultManager, ACTIVE_PAGE_WIDTH),
            ]
        );
        assert_eq!(ACTIVE_PAGE_WIDTH, 150);
    }
}

mod list_tests {
    use super::*;

    #[derive(Debug, Default)]
    struct Selections {
        selected: Option<i32>,
        rows: i32,
        removed: Vec<i32>,
    }

    impl ExamListHost for Selections {
        fn selected_row(&mut self) -> Option<i32> {
            self.selected
        }

        fn row_count(&mut self) -> i32 {
            self.rows
        }

        fn remove_row(&mut self, row: i32) {
            self.rows -= 1;
            self.removed.push(row);
        }
    }

    #[test]
    fn deleting_removes_the_selected_row() {
        let mut host = Selections {
            selected: Some(1),
            rows: 3,
            ..Selections::default()
        };

        assert!(delete_exam_selection(&mut host));

        assert_eq!(host.removed, [1]);
    }

    #[test]
    fn a_stale_selection_deletes_nothing() {
        let mut host = Selections {
            selected: Some(7),
            rows: 3,
            ..Selections::default()
        };

        assert!(!delete_exam_selection(&mut host));
        assert!(host.removed.is_empty());
    }

    #[test]
    fn an_empty_selection_deletes_nothing() {
        let mut host = Selections {
            rows: 3,
            ..Selections::default()
        };

        assert!(!delete_exam_selection(&mut host));
        assert!(host.removed.is_empty());
    }

    #[derive(Debug, Default)]
    struct Advice {
        index: i32,
        count: i32,
        removed: Vec<i32>,
        shown: Vec<i32>,
    }

    impl AdviceListHost for Advice {
        fn advice_index(&mut self) -> i32 {
            self.index
        }

        fn advice_count(&mut self) -> i32 {
            self.count
        }

        fn remove_advice(&mut self, index: i32) {
            self.count -= 1;
            self.removed.push(index);
        }

        fn show_advice(&mut self, index: i32) {
            self.index = index;
            self.shown.push(index);
        }
    }

    #[test]
    fn deleting_from_the_middle_stays_on_the_same_index() {
        let mut host = Advice {
            index: 1,
            count: 4,
            ..Advice::default()
        };

        assert!(delete_advice(&mut host));

        assert_eq!(host.removed, [1]);
        assert_eq!(host.shown, [1]);
    }

    #[test]
    fn deleting_the_last_piece_walks_backwards() {
        let mut host = Advice {
            index: 3,
            count: 4,
            ..Advice::default()
        };

        assert!(delete_advice(&mut host));

        assert_eq!(host.shown, [2]);
    }

    #[test]
    fn deleting_the_only_piece_leaves_an_empty_list() {
        let mut host = Advice {
            count: 1,
            ..Advice::default()
        };

        assert!(delete_advice(&mut host));

        assert_eq!(host.shown, [-1]);
    }

    #[test]
    fn an_empty_advisor_deletes_nothing() {
        let mut host = Advice::default();

        assert!(!delete_advice(&mut host));
        assert!(host.removed.is_empty());
    }

    #[derive(Debug, Default)]
    struct Revert {
        count: i32,
        reverted: Vec<i32>,
    }

    impl RevertAllHost for Revert {
        fn object_count(&mut self) -> i32 {
            self.count
        }

        fn revert_object(&mut self, index: i32) {
            self.reverted.push(index);
        }
    }

    #[test]
    fn reverting_all_visits_every_object() {
        let mut host = Revert {
            count: 3,
            ..Revert::default()
        };

        assert_eq!(revert_all_faults(&mut host), 3);

        assert_eq!(host.reverted, [0, 1, 2]);
    }

    #[test]
    fn reverting_an_empty_document_visits_nothing() {
        let mut host = Revert::default();

        assert_eq!(revert_all_faults(&mut host), 0);
        assert!(host.reverted.is_empty());
    }
}

mod dialog_tests {
    use super::*;

    #[derive(Debug, Default)]
    struct Selections {
        entered: Option<(i32, String)>,
        added: Vec<(i32, String)>,
        refreshes: usize,
    }

    impl SelectionDialogHost for Selections {
        fn show_add_dialog(&mut self) -> Option<(i32, String)> {
            self.entered.clone()
        }

        fn add_entry(&mut self, kind: i32, text: &str) {
            self.added.push((kind, text.to_owned()));
        }

        fn refresh(&mut self) {
            self.refreshes += 1;
        }
    }

    #[test]
    fn an_accepted_dialog_adds_its_entry() {
        let mut host = Selections {
            entered: Some((2, "R1".to_owned())),
            ..Selections::default()
        };

        assert!(add_exam_selection(&mut host));

        assert_eq!(host.added, [(2, "R1".to_owned())]);
        assert_eq!(host.refreshes, 1);
    }

    #[test]
    fn a_cancelled_dialog_adds_nothing() {
        let mut host = Selections::default();

        assert!(!add_exam_selection(&mut host));
        assert!(host.added.is_empty());
    }

    #[derive(Debug, Default)]
    struct Mapping {
        current: i32,
        chosen: Option<i32>,
        seeds: Vec<i32>,
        written: Vec<i32>,
    }

    impl FaultMappingHost for Mapping {
        fn current_mapping(&mut self) -> i32 {
            self.current
        }

        fn show_mapping_dialog(&mut self, current: i32) -> Option<i32> {
            self.seeds.push(current);
            self.chosen
        }

        fn set_mapping(&mut self, mapping: i32) {
            self.written.push(mapping);
        }

        fn refresh(&mut self) {}
    }

    #[test]
    fn the_mapping_dialog_is_seeded_with_what_is_configured() {
        let mut host = Mapping {
            current: 3,
            chosen: Some(5),
            ..Mapping::default()
        };

        assert!(map_fault_to_hardware(&mut host));

        assert_eq!(host.seeds, [3]);
        assert_eq!(host.written, [5]);
    }

    #[test]
    fn a_cancelled_mapping_dialog_changes_nothing() {
        let mut host = Mapping {
            current: 3,
            ..Mapping::default()
        };

        assert!(!map_fault_to_hardware(&mut host));
        assert!(host.written.is_empty());
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum AdviceStep {
        Create,
        Editor(i32),
        Commit,
        Insert(i32),
        Append,
        Show(i32),
        Destroy,
        Refresh,
    }

    #[derive(Debug, Default)]
    struct Editor {
        index: i32,
        count: i32,
        accept: bool,
        steps: Vec<AdviceStep>,
    }

    impl AdviceEditHost for Editor {
        fn advice_index(&mut self) -> i32 {
            self.index
        }

        fn advice_count(&mut self) -> i32 {
            self.count
        }

        fn advice_at(&mut self, index: i32) -> AdviceHandle {
            AdviceHandle(u64::try_from(index).unwrap_or_default())
        }

        fn create_advice(&mut self) -> AdviceHandle {
            self.steps.push(AdviceStep::Create);
            AdviceHandle(99)
        }

        fn show_editor(&mut self, number: i32, _advice: AdviceHandle) -> bool {
            self.steps.push(AdviceStep::Editor(number));
            self.accept
        }

        fn commit_editor(&mut self, _advice: AdviceHandle) {
            self.steps.push(AdviceStep::Commit);
        }

        fn insert_advice(&mut self, index: i32, _advice: AdviceHandle) {
            self.steps.push(AdviceStep::Insert(index));
        }

        fn append_advice(&mut self, _advice: AdviceHandle) -> i32 {
            self.steps.push(AdviceStep::Append);
            self.count
        }

        fn destroy_advice(&mut self, _advice: AdviceHandle) {
            self.steps.push(AdviceStep::Destroy);
        }

        fn show_advice(&mut self, index: i32) {
            self.steps.push(AdviceStep::Show(index));
        }

        fn refresh(&mut self) {
            self.steps.push(AdviceStep::Refresh);
        }
    }

    #[test]
    fn editing_numbers_the_advice_from_one() {
        let mut host = Editor {
            index: 2,
            count: 4,
            accept: true,
            ..Editor::default()
        };

        assert!(edit_advice(AdviceEdit::Edit, &mut host));

        assert_eq!(
            host.steps,
            [
                AdviceStep::Editor(3),
                AdviceStep::Commit,
                AdviceStep::Refresh
            ]
        );
    }

    #[test]
    fn a_cancelled_insert_destroys_the_record_it_made() {
        let mut host = Editor {
            index: 1,
            count: 4,
            ..Editor::default()
        };

        assert!(!edit_advice(AdviceEdit::InsertBefore, &mut host));

        assert_eq!(
            host.steps,
            [
                AdviceStep::Create,
                AdviceStep::Editor(2),
                AdviceStep::Destroy
            ]
        );
    }

    #[test]
    fn a_cancelled_edit_has_nothing_to_clean_up() {
        let mut host = Editor {
            index: 1,
            count: 4,
            ..Editor::default()
        };

        assert!(!edit_advice(AdviceEdit::Edit, &mut host));

        assert_eq!(host.steps, [AdviceStep::Editor(2)]);
    }

    #[test]
    fn inserting_puts_the_new_record_at_the_current_index() {
        let mut host = Editor {
            index: 1,
            count: 4,
            accept: true,
            ..Editor::default()
        };

        assert!(edit_advice(AdviceEdit::InsertBefore, &mut host));

        assert_eq!(
            host.steps,
            [
                AdviceStep::Create,
                AdviceStep::Editor(2),
                AdviceStep::Commit,
                AdviceStep::Insert(1),
                AdviceStep::Refresh,
            ]
        );
    }

    #[test]
    fn appending_numbers_one_past_the_end_and_moves_to_it() {
        let mut host = Editor {
            index: 1,
            count: 4,
            accept: true,
            ..Editor::default()
        };

        assert!(edit_advice(AdviceEdit::Append, &mut host));

        assert_eq!(
            host.steps,
            [
                AdviceStep::Create,
                AdviceStep::Editor(5),
                AdviceStep::Commit,
                AdviceStep::Append,
                AdviceStep::Show(4),
                AdviceStep::Refresh,
            ]
        );
    }

    #[test]
    fn appending_is_the_one_that_works_on_an_empty_list() {
        let mut empty = Editor {
            accept: true,
            ..Editor::default()
        };
        assert!(edit_advice(AdviceEdit::Append, &mut empty));

        let mut edit = Editor {
            accept: true,
            ..Editor::default()
        };
        assert!(!edit_advice(AdviceEdit::Edit, &mut edit));
        assert!(edit.steps.is_empty());

        let mut insert = Editor {
            accept: true,
            ..Editor::default()
        };
        assert!(!edit_advice(AdviceEdit::InsertBefore, &mut insert));
        assert!(insert.steps.is_empty());
    }
}

mod submit_tests {
    use super::*;

    #[test]
    fn the_recovered_masks_pick_out_the_answer_kinds() {
        // 0x26 = kinds 1, 2 and 5; 0x22 = kinds 1 and 5.
        assert!(kind_takes_typed_answer(1));
        assert!(kind_takes_typed_answer(2));
        assert!(kind_takes_typed_answer(5));
        assert!(!kind_takes_typed_answer(0));
        assert!(!kind_takes_typed_answer(3));
        assert!(!kind_takes_typed_answer(9));

        assert!(kind_takes_single_answer(1));
        assert!(kind_takes_single_answer(5));
        assert!(!kind_takes_single_answer(2));
    }

    #[test]
    fn three_kinds_demand_an_analysis_first() {
        assert_eq!(
            TaskAnalysis::for_kind(1),
            Some(TaskAnalysis::OperatingPoint)
        );
        assert_eq!(TaskAnalysis::for_kind(2), Some(TaskAnalysis::NodalVoltages));
        assert_eq!(
            TaskAnalysis::for_kind(5),
            Some(TaskAnalysis::DcOptimization)
        );
        assert_eq!(TaskAnalysis::for_kind(3), None);
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Step {
        Analysis(TaskAnalysis),
        Single(String),
        Pair(String),
        Checker,
        Focus(bool),
        Report(u32),
        ScoreTyped(bool),
        ScoreChosen(bool),
        ScoreObjects,
        Refresh,
    }

    #[derive(Debug, Default)]
    #[allow(clippy::struct_excessive_bools)]
    struct Submit {
        kind: Option<u8>,
        choice: bool,
        chosen: Option<String>,
        correct: bool,
        scored: bool,
        first_code: u8,
        second_code: u8,
        steps: Vec<Step>,
    }

    impl SubmitAnswerHost for Submit {
        fn task_kind(&mut self) -> Option<u8> {
            self.kind
        }

        fn run_analysis(&mut self, analysis: TaskAnalysis) {
            self.steps.push(Step::Analysis(analysis));
        }

        fn multiple_choice(&mut self) -> bool {
            self.choice
        }

        fn chosen_answer(&mut self) -> Option<String> {
            self.chosen.clone()
        }

        fn chosen_is_correct(&mut self) -> bool {
            self.correct
        }

        fn set_single_answer(&mut self, text: &str) {
            self.steps.push(Step::Single(text.to_owned()));
        }

        fn set_answer_pair(&mut self, text: &str) {
            self.steps.push(Step::Pair(text.to_owned()));
        }

        fn scored_exam(&mut self) -> bool {
            self.scored
        }

        fn create_checker(&mut self) {
            self.steps.push(Step::Checker);
        }

        fn check_first_answer(&mut self) -> u8 {
            self.first_code
        }

        fn check_second_answer(&mut self) -> u8 {
            self.second_code
        }

        fn focus_failed_field(&mut self, second: bool, _code: u8) {
            self.steps.push(Step::Focus(second));
        }

        fn report(&mut self, message_index: u32) {
            self.steps.push(Step::Report(message_index));
        }

        fn score_typed_answers(&mut self, single: bool) {
            self.steps.push(Step::ScoreTyped(single));
        }

        fn score_chosen_answer(&mut self, correct: bool) {
            self.steps.push(Step::ScoreChosen(correct));
        }

        fn score_objects(&mut self) {
            self.steps.push(Step::ScoreObjects);
        }

        fn refresh_score(&mut self) {
            self.steps.push(Step::Refresh);
        }
    }

    #[test]
    fn no_task_submits_nothing() {
        let mut host = Submit::default();

        assert_eq!(submit_answer(&mut host), SubmitOutcome::NoTask);
        assert!(host.steps.is_empty());
    }

    #[test]
    fn a_typed_single_answer_runs_its_analysis_then_checks_one_expression() {
        let mut host = Submit {
            kind: Some(1),
            ..Submit::default()
        };

        assert_eq!(submit_answer(&mut host), SubmitOutcome::Accepted);

        assert_eq!(
            host.steps,
            [
                Step::Analysis(TaskAnalysis::OperatingPoint),
                Step::Checker,
                Step::Report(SUBMIT_MESSAGE_BASE),
                Step::ScoreTyped(true),
                Step::Refresh,
            ]
        );
    }

    #[test]
    fn a_paired_answer_checks_the_second_expression_too() {
        let mut host = Submit {
            kind: Some(2),
            second_code: 4,
            ..Submit::default()
        };

        assert_eq!(submit_answer(&mut host), SubmitOutcome::Rejected(4));

        assert!(host.steps.contains(&Step::Focus(true)));
        assert!(host.steps.contains(&Step::Report(SUBMIT_MESSAGE_BASE + 4)));
    }

    #[test]
    fn a_first_answer_failure_stops_before_the_second() {
        let mut host = Submit {
            kind: Some(2),
            first_code: 2,
            second_code: 4,
            ..Submit::default()
        };

        assert_eq!(submit_answer(&mut host), SubmitOutcome::Rejected(2));

        assert!(host.steps.contains(&Step::Focus(false)));
    }

    #[test]
    fn the_silent_kind_reports_nothing() {
        let mut host = Submit {
            kind: Some(SILENT_TASK_KIND),
            ..Submit::default()
        };

        assert_eq!(submit_answer(&mut host), SubmitOutcome::Accepted);

        assert!(
            !host
                .steps
                .iter()
                .any(|step| matches!(step, Step::Report(_)))
        );
        assert!(host.steps.contains(&Step::ScoreObjects));
    }

    #[test]
    fn a_chosen_answer_is_written_into_the_task_by_its_kind() {
        let mut single = Submit {
            kind: Some(1),
            choice: true,
            chosen: Some("1.5V".to_owned()),
            correct: true,
            ..Submit::default()
        };
        assert_eq!(submit_answer(&mut single), SubmitOutcome::Accepted);
        assert!(single.steps.contains(&Step::Single("1.5V".to_owned())));

        let mut pair = Submit {
            kind: Some(2),
            choice: true,
            chosen: Some("1.5V;30deg".to_owned()),
            correct: true,
            ..Submit::default()
        };
        assert_eq!(submit_answer(&mut pair), SubmitOutcome::Accepted);
        assert!(pair.steps.contains(&Step::Pair("1.5V;30deg".to_owned())));
    }

    #[test]
    fn choosing_nothing_is_its_own_outcome() {
        let mut host = Submit {
            kind: Some(1),
            choice: true,
            ..Submit::default()
        };

        assert_eq!(submit_answer(&mut host), SubmitOutcome::NoChoice);
        assert!(host.steps.contains(&Step::Report(
            SUBMIT_MESSAGE_BASE + u32::from(NO_CHOICE_RESULT)
        )));
    }

    #[test]
    fn a_wrong_choice_is_only_rejected_on_a_scored_exam() {
        let mut unscored = Submit {
            kind: Some(0),
            choice: true,
            chosen: Some("wrong".to_owned()),
            ..Submit::default()
        };
        assert_eq!(submit_answer(&mut unscored), SubmitOutcome::Accepted);
        assert!(unscored.steps.contains(&Step::ScoreChosen(false)));

        let mut scored = Submit {
            kind: Some(0),
            choice: true,
            chosen: Some("wrong".to_owned()),
            scored: true,
            ..Submit::default()
        };
        assert_eq!(
            submit_answer(&mut scored),
            SubmitOutcome::Rejected(NO_CHOICE_RESULT)
        );
    }

    #[test]
    fn a_failed_typed_answer_does_not_move_the_focus_in_choice_mode() {
        let mut host = Submit {
            kind: Some(1),
            choice: true,
            chosen: Some("1.5V".to_owned()),
            correct: true,
            first_code: 3,
            ..Submit::default()
        };

        assert_eq!(submit_answer(&mut host), SubmitOutcome::Rejected(3));

        assert!(!host.steps.iter().any(|step| matches!(step, Step::Focus(_))));
    }
}
