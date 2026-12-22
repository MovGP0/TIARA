use super::*;

mod tests {
    use super::*;

    #[test]
    fn removing_a_page_selects_whatever_slid_into_its_place() {
        assert_eq!(
            selection_after_removal(1, 4),
            SelectionAfterRemoval::Page(1)
        );
    }

    #[test]
    fn removing_the_last_page_selects_the_new_last_one() {
        assert_eq!(
            selection_after_removal(4, 4),
            SelectionAfterRemoval::Page(3)
        );
        assert_eq!(
            selection_after_removal(3, 3),
            SelectionAfterRemoval::Page(2)
        );
    }

    #[test]
    fn removing_the_only_page_leaves_nothing_selected() {
        assert_eq!(
            selection_after_removal(0, 0),
            SelectionAfterRemoval::Nothing
        );
    }

    #[test]
    fn removing_the_first_of_many_keeps_the_selection_at_the_front() {
        assert_eq!(
            selection_after_removal(0, 3),
            SelectionAfterRemoval::Page(0)
        );
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Step {
        Free(usize),
        RemoveFromCollection(usize),
        RemoveTab(usize),
        Select(SelectionAfterRemoval),
    }

    #[derive(Debug, Default)]
    struct Strip {
        remaining: usize,
        selected: usize,
        second_kind: Vec<usize>,
        steps: Vec<Step>,
    }

    impl TabStripHost for Strip {
        fn is_second_kind(&mut self, index: usize) -> bool {
            self.second_kind.contains(&index)
        }

        fn free_page(&mut self, index: usize) {
            self.steps.push(Step::Free(index));
        }

        fn remove_from_collection(&mut self, index: usize) {
            self.steps.push(Step::RemoveFromCollection(index));
        }

        fn remove_tab(&mut self, index: usize) {
            self.steps.push(Step::RemoveTab(index));
        }

        fn remaining(&mut self) -> usize {
            self.remaining
        }

        fn select(&mut self, selection: SelectionAfterRemoval) {
            self.steps.push(Step::Select(selection));
        }

        fn selected_index(&mut self) -> usize {
            self.selected
        }
    }

    #[test]
    fn a_removal_frees_then_unlinks_then_untabs_then_selects() {
        let mut host = Strip {
            remaining: 2,
            selected: 1,
            ..Strip::default()
        };

        remove_page(&mut host, 1);

        assert_eq!(
            host.steps,
            [
                Step::Free(1),
                Step::RemoveFromCollection(1),
                Step::RemoveTab(1),
                Step::Select(SelectionAfterRemoval::Page(1)),
            ]
        );
    }

    #[test]
    fn the_new_selection_is_reported_through_the_channel_its_kind_names() {
        let mut first = Strip {
            remaining: 3,
            selected: 2,
            ..Strip::default()
        };
        assert_eq!(
            remove_page(&mut first, 0),
            RemovalResult {
                first_kind: Some(2),
                second_kind: None,
            }
        );

        let mut second = Strip {
            remaining: 3,
            selected: 2,
            second_kind: vec![2],
            ..Strip::default()
        };
        assert_eq!(
            remove_page(&mut second, 0),
            RemovalResult {
                first_kind: None,
                second_kind: Some(2),
            }
        );
    }

    #[test]
    fn an_emptied_strip_reports_nothing_through_either_channel() {
        let mut host = Strip {
            remaining: 0,
            selected: 0,
            second_kind: vec![0],
            ..Strip::default()
        };

        assert_eq!(remove_page(&mut host, 0), RemovalResult::default());
        assert!(
            host.steps
                .contains(&Step::Select(SelectionAfterRemoval::Nothing))
        );
    }

    #[derive(Debug, Default)]
    struct Names {
        page: Option<(usize, String)>,
        collection: Option<(usize, String)>,
        tab: Option<(usize, String)>,
    }

    impl TabRenameHost for Names {
        fn set_page_name(&mut self, index: usize, name: &str) {
            self.page = Some((index, name.to_owned()));
        }

        fn set_collection_name(&mut self, index: usize, name: &str) {
            self.collection = Some((index, name.to_owned()));
        }

        fn set_tab_caption(&mut self, index: usize, name: &str) {
            self.tab = Some((index, name.to_owned()));
        }
    }

    #[test]
    fn a_rename_reaches_all_three_places_the_strip_keeps_a_name() {
        let mut host = Names::default();
        rename_page(&mut host, 2, "Results");

        let expected = Some((2, "Results".to_owned()));
        assert_eq!(host.page, expected);
        assert_eq!(host.collection, expected);
        assert_eq!(host.tab, expected);
    }
}

mod tab_clear_tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Step {
        Free(usize),
        DocumentName(String),
        Caption(String),
        ClearCollection,
        ClearCurrent(i32),
        ClearTabs(i32),
    }

    #[derive(Debug, Default)]
    struct Strip {
        count: usize,
        steps: Vec<Step>,
    }

    impl TabClearHost for Strip {
        fn count(&mut self) -> usize {
            self.count
        }

        fn free_page(&mut self, index: usize) {
            self.steps.push(Step::Free(index));
        }

        fn set_document_name(&mut self, name: &str) {
            self.steps.push(Step::DocumentName(name.to_owned()));
        }

        fn set_caption(&mut self, caption: &str) {
            self.steps.push(Step::Caption(caption.to_owned()));
        }

        fn clear_collection(&mut self) {
            self.steps.push(Step::ClearCollection);
        }

        fn clear_current(&mut self, index: i32) {
            self.steps.push(Step::ClearCurrent(index));
        }

        fn clear_tabs(&mut self, index: i32) {
            self.steps.push(Step::ClearTabs(index));
        }
    }

    #[test]
    fn every_page_is_freed_before_the_collection_is_emptied() {
        let mut host = Strip {
            count: 3,
            ..Strip::default()
        };

        clear_strip(&mut host, " - Tina", true);

        let last_free = host
            .steps
            .iter()
            .rposition(|step| matches!(step, Step::Free(_)))
            .expect("pages are freed");
        let cleared = host
            .steps
            .iter()
            .position(|step| *step == Step::ClearCollection)
            .expect("the collection is emptied");
        assert!(last_free < cleared);
        assert_eq!(
            host.steps
                .iter()
                .filter(|s| matches!(s, Step::Free(_)))
                .count(),
            3
        );
    }

    #[test]
    fn the_document_takes_its_default_name_and_the_caption_follows_it() {
        let mut host = Strip::default();
        clear_strip(&mut host, " - Tina", false);

        assert!(
            host.steps
                .contains(&Step::DocumentName("Noname".to_owned()))
        );
        assert!(
            host.steps
                .contains(&Step::Caption("Noname - Tina".to_owned()))
        );
    }

    #[test]
    fn both_the_current_page_and_the_tab_selection_are_cleared() {
        let mut host = Strip::default();
        clear_strip(&mut host, "", true);

        assert!(host.steps.contains(&Step::ClearCurrent(NO_SELECTION)));
        assert!(host.steps.contains(&Step::ClearTabs(NO_SELECTION)));
    }

    #[test]
    fn a_strip_with_no_tab_control_is_still_emptied() {
        let mut host = Strip {
            count: 1,
            ..Strip::default()
        };

        clear_strip(&mut host, "", false);

        assert!(host.steps.contains(&Step::ClearCollection));
        assert!(
            !host
                .steps
                .iter()
                .any(|step| matches!(step, Step::ClearTabs(_)))
        );
    }

    #[test]
    fn an_already_empty_strip_is_still_renamed() {
        let mut host = Strip::default();
        clear_strip(&mut host, "", true);

        assert!(!host.steps.iter().any(|s| matches!(s, Step::Free(_))));
        assert!(
            host.steps
                .contains(&Step::DocumentName("Noname".to_owned()))
        );
    }
}
