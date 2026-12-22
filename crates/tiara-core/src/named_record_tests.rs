use super::*;

mod tests {
    use super::*;

    #[test]
    fn the_five_text_fields_have_five_distinct_slots() {
        let mut slots: Vec<_> = TextField::ALL.iter().map(|field| field.slot()).collect();
        let total = slots.len();
        slots.sort_unstable();
        slots.dedup();

        assert_eq!(slots.len(), total);
        assert_eq!(slots, [0, 1, 2, 3, 4]);
    }

    #[test]
    fn a_new_record_has_only_its_name() {
        let record = NamedRecord::new("case1");

        assert_eq!(record.name(), "case1");
        for field in TextField::ALL {
            assert!(record.text(field).is_empty(), "{field:?}");
        }
        assert!(record.list(RecordList::First).is_empty());
        assert!(record.list(RecordList::Second).is_empty());
    }

    #[test]
    fn setting_one_field_leaves_every_other_alone() {
        let mut record = NamedRecord::new("case1");
        for field in TextField::ALL {
            record.set_text(field, format!("{field:?}"));
        }

        record.set_text(TextField::Third, "changed");

        assert_eq!(record.text(TextField::Third), "changed");
        assert_eq!(record.text(TextField::First), "First");
        assert_eq!(record.text(TextField::Fifth), "Fifth");
    }

    #[test]
    fn a_list_is_replaced_whole_rather_than_appended_to() {
        let mut record = NamedRecord::new("case1");
        record.set_list(RecordList::First, vec!["a".to_owned(), "b".to_owned()]);
        record.set_list(RecordList::First, vec!["c".to_owned()]);

        assert_eq!(record.list(RecordList::First), ["c"]);
    }

    #[test]
    fn the_two_lists_are_independent() {
        let mut record = NamedRecord::new("case1");
        record.set_list(RecordList::First, vec!["a".to_owned()]);

        assert_eq!(record.list(RecordList::First), ["a"]);
        assert!(record.list(RecordList::Second).is_empty());
    }

    #[test]
    fn an_empty_list_can_be_set_deliberately() {
        let mut record = NamedRecord::new("case1");
        record.set_list(RecordList::Second, vec!["x".to_owned()]);
        record.set_list(RecordList::Second, Vec::new());

        assert!(record.list(RecordList::Second).is_empty());
    }

    #[test]
    fn the_name_survives_every_other_change() {
        let mut record = NamedRecord::new("case1");
        record.set_text(TextField::First, "a");
        record.set_list(RecordList::First, vec!["b".to_owned()]);

        assert_eq!(record.name(), "case1");
    }

    #[test]
    fn the_triple_record_holds_three_of_everything() {
        let record = TripleRecord::new();

        assert_eq!(record.text.len(), TripleRecord::ARITY);
        assert_eq!(record.lists.len(), TripleRecord::ARITY);
        assert_eq!(record.flags.len(), TripleRecord::ARITY);
    }

    #[test]
    fn its_lists_start_allocated_so_a_caller_need_not_check_first() {
        let record = TripleRecord::new();

        for list in &record.lists {
            assert_eq!(list.len(), 1);
            assert!(list[0].is_empty());
        }
    }

    #[test]
    fn its_flags_all_start_clear() {
        assert!(TripleRecord::new().flags.iter().all(|flag| !flag));
    }
}

mod entry_tests {
    use super::*;

    fn entry(mark: &str) -> TripleRecord {
        let mut record = TripleRecord::new();
        record.text[0] = mark.to_owned();
        record
    }

    #[test]
    fn a_new_record_owns_no_entries() {
        assert!(NamedRecord::new("case1").entries().is_empty());
    }

    #[test]
    fn entries_are_kept_in_the_order_they_were_added() {
        let mut record = NamedRecord::new("case1");
        record.add_entry(entry("a"));
        record.add_entry(entry("b"));

        let marks: Vec<_> = record
            .entries()
            .iter()
            .map(|held| held.text[0].as_str())
            .collect();
        assert_eq!(marks, ["a", "b"]);
    }

    #[test]
    fn each_addition_reports_where_it_landed() {
        let mut record = NamedRecord::new("case1");

        assert_eq!(record.add_entry(entry("a")), 0);
        assert_eq!(record.add_entry(entry("b")), 1);
    }

    #[test]
    fn an_entry_arrives_whole_rather_than_being_filled_in_afterwards() {
        let mut built = TripleRecord::new();
        built.text = ["a".to_owned(), "b".to_owned(), "c".to_owned()];
        built.lists[1] = vec!["x".to_owned(), "y".to_owned()];
        built.flags = [true, false, true];

        let mut record = NamedRecord::new("case1");
        record.add_entry(built.clone());

        assert_eq!(record.entries()[0], built);
    }

    #[test]
    fn entries_and_the_records_own_lists_are_separate() {
        let mut record = NamedRecord::new("case1");
        record.set_list(RecordList::First, vec!["a".to_owned()]);
        record.add_entry(entry("b"));

        assert_eq!(record.list(RecordList::First), ["a"]);
        assert_eq!(record.entries().len(), 1);
    }
}

mod parameter_field_tests {
    use super::*;

    fn parameter(name: &str, symbol: &str, unit: &str) -> TripleRecord {
        let mut record = TripleRecord::new();
        record.text = [name.to_owned(), symbol.to_owned(), unit.to_owned()];
        record
    }

    #[test]
    fn the_three_lookup_names_are_the_recovered_ones() {
        assert_eq!(ParameterField::Parameter.lookup_name(), "PARAMETER_PARAM");
        assert_eq!(ParameterField::Symbol.lookup_name(), "PARAMETER_SYMBOL");
        assert_eq!(ParameterField::Unit.lookup_name(), "PARAMETER_UNIT");
    }

    #[test]
    fn every_name_resolves_to_its_own_field() {
        for field in ParameterField::ALL {
            assert_eq!(
                ParameterField::from_lookup_name(field.lookup_name()),
                Some(field)
            );
        }
    }

    #[test]
    fn a_name_the_accessor_does_not_know_resolves_to_nothing() {
        assert_eq!(ParameterField::from_lookup_name("PARAMETER_OTHER"), None);
        assert_eq!(ParameterField::from_lookup_name(""), None);
    }

    #[test]
    fn the_names_are_matched_exactly_because_the_program_writes_them() {
        assert_eq!(ParameterField::from_lookup_name("parameter_param"), None);
    }

    #[test]
    fn each_field_reads_its_own_text() {
        let entry = parameter("Gain", "A", "dB");

        assert_eq!(entry.field(ParameterField::Parameter), "Gain");
        assert_eq!(entry.field(ParameterField::Symbol), "A");
        assert_eq!(entry.field(ParameterField::Unit), "dB");
    }

    #[test]
    fn a_lookup_finds_the_entry_at_its_position() {
        let mut record = NamedRecord::new("part");
        record.add_entry(parameter("Gain", "A", "dB"));
        record.add_entry(parameter("Offset", "V", "mV"));

        assert_eq!(record.parameter_field(1, "PARAMETER_PARAM"), "Offset");
        assert_eq!(record.parameter_field(1, "PARAMETER_UNIT"), "mV");
    }

    #[test]
    fn an_index_past_the_end_yields_nothing_rather_than_an_error() {
        let record = NamedRecord::new("part");

        assert_eq!(record.parameter_field(0, "PARAMETER_PARAM"), "");
        assert_eq!(record.parameter_field(99, "PARAMETER_PARAM"), "");
    }

    #[test]
    fn an_unknown_name_yields_nothing_the_same_way() {
        let mut record = NamedRecord::new("part");
        record.add_entry(parameter("Gain", "A", "dB"));

        assert_eq!(record.parameter_field(0, "PARAMETER_OTHER"), "");
    }

    #[test]
    fn both_ways_of_failing_are_indistinguishable_to_the_caller() {
        let record = NamedRecord::new("part");

        assert_eq!(
            record.parameter_field(99, "PARAMETER_PARAM"),
            record.parameter_field(0, "PARAMETER_OTHER")
        );
    }
}
