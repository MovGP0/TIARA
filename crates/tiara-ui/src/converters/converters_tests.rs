use super::*;

mod teardown_tests {
    use super::*;

    #[derive(Debug, Default)]
    struct Teardown {
        frees: usize,
    }

    impl ConvertersTeardownHost for Teardown {
        fn free_catalog(&mut self) {
            self.frees += 1;
        }
    }

    #[test]
    fn closing_the_dialog_frees_its_catalog_once() {
        let mut host = Teardown::default();

        destroy_converters_dialog(&mut host);

        assert_eq!(host.frees, 1);
    }
}

mod converters_create_tests {
    use super::*;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Step {
        ClearCheck,
        Input(usize),
        Output(usize),
        ResultList,
        Refresh,
    }

    #[derive(Debug, Default)]
    struct Dialog {
        steps: Vec<Step>,
    }

    impl ConvertersCreateHost for Dialog {
        fn clear_check(&mut self) {
            self.steps.push(Step::ClearCheck);
        }

        fn select_input_row(&mut self, row: usize) {
            self.steps.push(Step::Input(row));
        }

        fn select_output_row(&mut self, row: usize) {
            self.steps.push(Step::Output(row));
        }

        fn create_result_list(&mut self) {
            self.steps.push(Step::ResultList);
        }

        fn refresh(&mut self) {
            self.steps.push(Step::Refresh);
        }
    }

    #[test]
    fn both_lists_are_put_on_their_first_row_before_the_refresh() {
        let mut host = Dialog::default();
        create_converters(&mut host);

        assert_eq!(
            host.steps,
            [
                Step::ClearCheck,
                Step::Input(0),
                Step::Output(0),
                Step::ResultList,
                Step::Refresh,
            ]
        );
    }

    #[test]
    fn the_refresh_is_the_last_thing_that_happens() {
        let mut host = Dialog::default();
        create_converters(&mut host);

        assert_eq!(host.steps.last(), Some(&Step::Refresh));
    }
}
