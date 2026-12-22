use super::*;

mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct Files {
        present: Vec<String>,
        contents: Vec<String>,
        reads: usize,
        parses: usize,
    }

    impl CsvImportHost for Files {
        type Row = String;

        fn file_exists(&self, path: &str) -> bool {
            self.present.iter().any(|held| held == path)
        }

        fn read_lines(&mut self, _path: &str) -> Vec<String> {
            self.reads += 1;
            self.contents.clone()
        }

        fn parse(&mut self, lines: &[String]) -> Vec<Self::Row> {
            self.parses += 1;
            lines.iter().map(|line| line.to_uppercase()).collect()
        }
    }

    fn one_file(name: &str, lines: &[&str]) -> Files {
        Files {
            present: vec![name.to_owned()],
            contents: lines.iter().map(|line| (*line).to_owned()).collect(),
            ..Files::default()
        }
    }

    #[test]
    fn a_new_importer_holds_neither_half() {
        let import = CsvImport::<String>::new();

        assert!(import.lines().is_none());
        assert!(import.rows().is_none());
    }

    #[test]
    fn its_text_slots_start_empty() {
        let import = CsvImport::<String>::new();

        for slot in 0..TEXT_COUNT {
            assert_eq!(import.text(slot), "", "{slot}");
        }
    }

    #[test]
    fn a_slot_past_the_end_reads_empty_and_writes_nowhere() {
        let mut import = CsvImport::<String>::new();
        import.set_text(TEXT_COUNT, "lost".to_owned());

        assert_eq!(import.text(TEXT_COUNT), "");
    }

    #[test]
    fn preparing_makes_both_halves_at_once() {
        let mut import = CsvImport::<String>::new();
        import.prepare();

        assert_eq!(import.lines(), Some(&[][..]));
        assert_eq!(import.rows(), Some(&[][..]));
    }

    #[test]
    fn clearing_takes_both_halves_away_rather_than_emptying_them() {
        let mut import = CsvImport::<String>::new();
        import.prepare();
        import.clear();

        assert!(import.lines().is_none());
        assert!(import.rows().is_none());
    }

    #[test]
    fn clearing_an_importer_that_never_loaded_anything_is_allowed() {
        let mut import = CsvImport::<String>::new();
        import.clear();

        assert!(import.rows().is_none());
    }

    #[test]
    fn loading_reads_the_lines_and_the_rows_recovered_from_them() {
        let mut import = CsvImport::new();
        let mut files = one_file("data.csv", &["a,b", "c,d"]);

        assert!(load_file(&mut import, &mut files, "data.csv"));
        assert_eq!(
            import.lines(),
            Some(&["a,b".to_owned(), "c,d".to_owned()][..])
        );
        assert_eq!(
            import.rows(),
            Some(&["A,B".to_owned(), "C,D".to_owned()][..])
        );
    }

    #[test]
    fn a_file_that_is_not_there_leaves_the_previous_import_standing() {
        let mut import = CsvImport::new();
        let mut files = one_file("data.csv", &["a,b"]);
        load_file(&mut import, &mut files, "data.csv");

        assert!(!load_file(&mut import, &mut files, "gone.csv"));
        assert_eq!(import.rows(), Some(&["A,B".to_owned()][..]));
        assert_eq!(files.reads, 1);
    }

    #[test]
    fn an_empty_file_is_read_and_leaves_the_importer_holding_nothing() {
        let mut import = CsvImport::new();
        let mut files = one_file("empty.csv", &[]);

        assert!(load_file(&mut import, &mut files, "empty.csv"));
        assert_eq!(import.rows(), Some(&[][..]));
    }

    #[test]
    fn a_second_load_replaces_the_first_rather_than_adding_to_it() {
        let mut import = CsvImport::new();
        let mut files = one_file("first.csv", &["a"]);
        load_file(&mut import, &mut files, "first.csv");

        files.present.push("second.csv".to_owned());
        files.contents = vec!["b".to_owned()];

        assert!(load_file(&mut import, &mut files, "second.csv"));
        assert_eq!(import.rows(), Some(&["B".to_owned()][..]));
    }

    #[test]
    fn the_parser_owns_the_last_three_text_slots() {
        let mut import = CsvImport::<String>::new();
        for slot in 0..TEXT_COUNT {
            import.set_text(slot, "kept".to_owned());
        }
        import.clear_parsed_texts();

        for slot in 0..CONSTRUCTED_TEXTS {
            assert_eq!(import.text(slot), "kept", "{slot}");
        }
        for slot in CONSTRUCTED_TEXTS..TEXT_COUNT {
            assert_eq!(import.text(slot), "", "{slot}");
        }
    }

    #[derive(Debug, Default)]
    struct Command {
        answer: String,
        present: Vec<String>,
        asked: Vec<OpenDialogSetup>,
        loaded: Vec<String>,
    }

    impl CsvImportCommandHost for Command {
        fn ask_for_file(&mut self, setup: &OpenDialogSetup) -> String {
            self.asked.push(setup.clone());
            self.answer.clone()
        }

        fn file_exists(&self, path: &str) -> bool {
            self.present.iter().any(|held| held == path)
        }

        fn load(&mut self, path: &str) {
            self.loaded.push(path.to_owned());
        }
    }

    #[test]
    fn naming_a_file_imports_it_without_showing_a_dialog() {
        let mut host = Command {
            present: vec!["data.csv".to_owned()],
            ..Command::default()
        };

        assert_eq!(import_csv_file(&mut host, "data.csv"), "data.csv");
        assert!(host.asked.is_empty());
        assert_eq!(host.loaded, ["data.csv"]);
    }

    #[test]
    fn naming_none_asks_for_one_and_imports_what_comes_back() {
        let mut host = Command {
            answer: "picked.csv".to_owned(),
            present: vec!["picked.csv".to_owned()],
            ..Command::default()
        };

        assert_eq!(import_csv_file(&mut host, ""), "picked.csv");
        assert_eq!(host.loaded, ["picked.csv"]);
    }

    #[test]
    fn the_dialog_is_set_up_the_moment_before_it_is_shown() {
        let mut host = Command::default();
        import_csv_file(&mut host, "");

        assert_eq!(host.asked, [csv_dialog_setup()]);
        assert_eq!(host.asked[0].filter, CSV_FILTER);
        assert_eq!(host.asked[0].options, CSV_DIALOG_OPTIONS);
        assert_eq!(host.asked[0].filter_index, CSV_FILTER_INDEX);
    }

    #[test]
    fn a_cancelled_dialog_imports_nothing_and_answers_nothing() {
        let mut host = Command::default();

        assert_eq!(import_csv_file(&mut host, ""), "");
        assert!(host.loaded.is_empty());
    }

    #[test]
    fn the_chosen_path_is_answered_even_when_it_was_not_imported() {
        // Nothing in the answer distinguishes this from a file that loaded.
        let mut host = Command {
            answer: "missing.csv".to_owned(),
            ..Command::default()
        };

        assert_eq!(import_csv_file(&mut host, "missing.csv"), "missing.csv");
        assert!(host.loaded.is_empty());
    }

    #[test]
    fn the_options_are_assigned_rather_than_added_to() {
        // One option and no others: ofFileMustExist.
        assert_eq!(CSV_DIALOG_OPTIONS.count_ones(), 1);
        assert_eq!(CSV_DIALOG_OPTIONS, 1 << 9);
    }
}

mod helper_tests {
    use super::*;

    #[test]
    fn a_line_of_one_repeated_character_is_a_rule() {
        assert!(is_rule_line("--------"));
        assert!(is_rule_line("========"));
    }

    #[test]
    fn a_single_character_is_a_rule_by_itself() {
        assert!(is_rule_line("-"));
    }

    #[test]
    fn a_line_carrying_anything_else_is_not() {
        assert!(!is_rule_line("---x---"));
        assert!(!is_rule_line("a,b,c"));
    }

    #[test]
    fn an_empty_line_answers_false_where_the_original_answers_nothing() {
        // The recovered code leaves its flag unwritten here.
        assert!(!is_rule_line(""));
    }

    #[test]
    fn separators_are_counted_wherever_they_fall() {
        assert_eq!(count_separators("a,b,c", ','), 2);
        assert_eq!(count_separators("a;b;c;d", ';'), 3);
    }

    #[test]
    fn a_line_without_the_separator_carries_none() {
        assert_eq!(count_separators("abc", ','), 0);
        assert_eq!(count_separators("", ','), 0);
    }

    #[test]
    fn a_trailing_separator_counts_like_any_other() {
        assert_eq!(count_separators("a,b,", ','), 2);
        assert_eq!(count_separators(",", ','), 1);
    }

    #[test]
    fn empty_fields_between_separators_are_still_separators() {
        assert_eq!(count_separators("a,,b", ','), 2);
    }

    #[test]
    fn the_two_counts_differ_by_exactly_one() {
        for line in ["a,b,c", "", "a", ",,,"] {
            let fields = count_columns(line, ',', ColumnCount::Fields);
            let separators = count_columns(line, ',', ColumnCount::Separators);

            assert_eq!(fields, separators + 1, "{line}");
        }
    }

    #[test]
    fn a_line_with_no_separator_is_still_one_field() {
        assert_eq!(count_columns("abc", ',', ColumnCount::Fields), 1);
        assert_eq!(count_columns("", ',', ColumnCount::Fields), 1);
    }

    #[test]
    fn clearing_leaves_the_slots_in_place_and_empty() {
        let mut texts = ["a".to_owned(), "b".to_owned(), "c".to_owned()];
        clear_texts(&mut texts);

        assert_eq!(texts.len(), 3);
        assert!(texts.iter().all(String::is_empty));
    }

    #[test]
    fn clearing_nothing_is_the_case_the_guard_is_there_for() {
        let mut texts: [String; 0] = [];
        clear_texts(&mut texts);

        assert!(texts.is_empty());
    }
}

mod field_tests {
    use super::*;

    #[test]
    fn the_text_before_the_separator_is_the_field() {
        let taken = take_field("abc,def", ",", false);

        assert_eq!(taken.text, "abc");
        assert!(taken.found);
    }

    #[test]
    fn the_field_is_trimmed_at_both_ends() {
        assert_eq!(take_field("  abc  ,def", ",", false).text, "abc");
    }

    #[test]
    fn consuming_cuts_the_field_and_its_separator_away() {
        let taken = take_field("abc,def,ghi", ",", true);

        assert_eq!(taken.rest, "def,ghi");
    }

    #[test]
    fn not_consuming_leaves_the_line_as_it_was() {
        let taken = take_field("abc,def", ",", false);

        assert_eq!(taken.rest, "abc,def");
    }

    #[test]
    fn a_separator_that_is_not_there_takes_nothing() {
        let taken = take_field("abc", ",", true);

        assert_eq!(taken.text, "");
        assert_eq!(taken.rest, "abc");
        assert!(!taken.found);
    }

    #[test]
    fn an_empty_first_field_is_indistinguishable_from_no_separator() {
        let missing = take_field("abc", ",", true);
        let empty = take_field(",abc", ",", true);

        assert_eq!(missing.text, empty.text);
        assert_eq!(missing.found, empty.found);
        // And neither makes progress, which is why this cannot be looped on.
        assert_eq!(empty.rest, ",abc");
    }

    #[test]
    fn the_last_field_of_a_line_is_never_consumed() {
        let taken = take_field("ghi", ",", true);

        assert_eq!(taken.rest, "ghi");
    }

    #[test]
    fn a_multi_character_separator_is_cut_away_whole() {
        let taken = take_field("abc::def", "::", true);

        assert_eq!(taken.text, "abc");
        assert_eq!(taken.rest, "def");
    }

    #[derive(Debug)]
    struct Row(&'static str);

    impl NamedRow for Row {
        fn row_name(&self) -> &str {
            self.0
        }
    }

    #[test]
    fn a_row_is_found_by_its_name() {
        let rows = [Row("first"), Row("second")];

        assert_eq!(
            find_row(&rows, "second").map(NamedRow::row_name),
            Some("second")
        );
    }

    #[test]
    fn the_search_is_exact_and_case_sensitive() {
        let rows = [Row("Gain")];

        assert!(find_row(&rows, "gain").is_none());
        assert!(find_row(&rows, "Gai").is_none());
    }

    #[test]
    fn the_first_of_two_rows_with_one_name_is_the_one_found() {
        let rows = [Row("first of two"), Row("first of two")];
        let found = find_row(&rows, "first of two").expect("the first row matches");

        assert!(std::ptr::eq(found, std::ptr::from_ref(&rows[0])));
    }

    #[test]
    fn an_empty_list_finds_nothing_where_the_original_finds_anything() {
        let rows: [Row; 0] = [];

        assert!(find_row(&rows, "anything").is_none());
    }

    #[test]
    fn the_choosers_failure_sentence_is_a_stand_in_for_a_value() {
        let markers = recovered_unusable_markers();

        assert!(is_unusable_value(
            crate::si_prefix::WRONG_INPUT_MESSAGE,
            &markers
        ));
    }

    #[test]
    fn an_ordinary_field_is_not_one() {
        let markers = recovered_unusable_markers();

        assert!(!is_unusable_value("4.7", &markers));
        assert!(!is_unusable_value("", &markers));
    }

    #[test]
    fn a_caller_may_supply_the_text_that_did_not_survive() {
        assert!(is_unusable_value("n/a", &["n/a", "Wrong input number."]));
    }
}

mod split_tests {
    use super::*;

    fn plain(text: &str) -> Option<f64> {
        text.trim().parse().ok()
    }

    #[test]
    fn a_line_is_read_as_the_values_it_was_asked_for() {
        let mut values = [0.0; 3];

        assert_eq!(parse_values("1,2,3", ',', plain, &mut values), Ok(()));
        assert_eq!(values.to_vec(), vec![1.0, 2.0, 3.0]);
    }

    #[test]
    fn the_text_after_the_last_separator_is_the_last_value() {
        let mut values = [0.0; 2];
        parse_values("4.5,6.5", ',', plain, &mut values).expect("both fields are numbers");

        assert_eq!(values.to_vec(), vec![4.5, 6.5]);
    }

    #[test]
    fn a_short_line_ends_with_its_last_value_repeated() {
        let mut values = [0.0; 4];
        parse_values("1,2", ',', plain, &mut values).expect("both fields are numbers");

        assert_eq!(values.to_vec(), vec![1.0, 2.0, 2.0, 2.0]);
    }

    #[test]
    fn one_value_wanted_reads_the_whole_line_rather_than_its_first_field() {
        let mut single = [0.0; 1];

        // The conversion sees "1,2", not "1", and it is the conversion that
        // decides what to do with that.
        assert_eq!(
            parse_values("1,2", ',', plain, &mut single),
            Err(UnreadableNumber {
                text: "1,2".to_owned(),
                slot: 0
            })
        );
    }

    #[test]
    fn one_value_wanted_from_a_line_with_no_separator_reads_it() {
        let mut single = [0.0; 1];
        parse_values("7.5", ',', plain, &mut single).expect("the line is a number");

        assert_eq!(single.to_vec(), vec![7.5]);
    }

    #[test]
    fn wanting_nothing_reads_nothing_and_cannot_fail() {
        assert_eq!(parse_values("not a number", ',', plain, &mut []), Ok(()));
    }

    #[test]
    fn the_first_field_that_will_not_convert_is_the_one_reported() {
        let mut values = [0.0; 3];

        assert_eq!(
            parse_values("1,x,y", ',', plain, &mut values),
            Err(UnreadableNumber {
                text: "x".to_owned(),
                slot: 1
            })
        );
    }

    #[test]
    fn the_conversion_is_the_callers_so_the_decimal_point_is_too() {
        let comma_decimals = |text: &str| text.trim().replace(',', ".").parse().ok();
        let mut values = [0.0; 2];
        parse_values("1,5;2,5", ';', comma_decimals, &mut values).expect("both fields are numbers");

        assert_eq!(values.to_vec(), vec![1.5, 2.5]);
    }

    #[test]
    fn a_line_splits_into_the_fields_before_its_separators() {
        let mut fields = [String::new(), String::new(), String::new()];

        assert_eq!(split_fields("a,b,c", ',', &mut fields), 2);
        assert_eq!(fields[0], "a");
        assert_eq!(fields[1], "b");
    }

    #[test]
    fn the_text_after_the_last_separator_is_not_a_field() {
        let mut one = [String::new()];

        assert_eq!(split_fields("only", ',', &mut one), 0);
        assert_eq!(one[0], "");
    }

    #[test]
    fn each_field_is_trimmed_at_both_ends() {
        let mut fields = [String::new(), String::new()];
        split_fields("  a  ,  b  ,c", ',', &mut fields);

        assert_eq!(fields[0], "a");
        assert_eq!(fields[1], "b");
    }

    #[test]
    fn an_empty_field_is_still_a_field() {
        let mut fields = [String::new(), String::new()];

        assert_eq!(split_fields(",,c", ',', &mut fields), 2);
        assert_eq!(fields[0], "");
        assert_eq!(fields[1], "");
    }

    #[test]
    fn more_fields_than_slots_stop_at_the_end_rather_than_running_past_it() {
        let mut fields = [String::new(), String::new()];

        // The recovered code would have written four.
        assert_eq!(split_fields("a,b,c,d,e", ',', &mut fields), 2);
        assert_eq!(fields[1], "b");
    }

    #[test]
    fn the_count_tells_running_out_of_separators_from_running_out_of_room() {
        let mut room = [String::new(), String::new(), String::new()];

        // Ran out of separators, with a slot to spare.
        assert_eq!(split_fields("a,b,c", ',', &mut room), 2);

        let mut tight = [String::new(), String::new()];
        let slots = tight.len();

        // Ran out of room, with more line still to read.
        assert_eq!(split_fields("a,b,c,d", ',', &mut tight), slots);
    }

    #[test]
    fn a_trailing_separator_leaves_an_empty_last_field_that_is_not_taken() {
        let mut room = [String::new(), String::new(), String::new()];

        assert_eq!(split_fields("a,b,", ',', &mut room), 2);
        assert_eq!(room[2], "");
    }
}
