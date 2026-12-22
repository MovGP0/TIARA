use super::{
    LegendEntryDescriptor, LegendEntryIteratorState, LegendItemDescriptor, next_legend_entry,
    reset_legend_entry_iterator,
};

fn item(number: i32) -> LegendItemDescriptor {
    LegendItemDescriptor {
        detailed_key: number * 10,
        common_key: number * 100,
        detailed_name: format!("detailed-{number}"),
        compact_name: format!("compact-{number}"),
        value: format!("value-{number}"),
        cursor_a_fragment: format!("-a{number}"),
        cursor_b_fragment: format!("-b{number}"),
    }
}

#[test]
fn reset_restores_before_first_key_after_prior_enumeration() {
    let mut state = LegendEntryIteratorState::default();
    state.record_key(42);

    reset_legend_entry_iterator(&mut state);

    assert_eq!(state.last_key(), -1);
}

#[test]
fn default_state_is_ready_for_the_first_entry() {
    assert_eq!(LegendEntryIteratorState::default().last_key(), -1);
}

#[test]
fn detailed_curve_types_return_successive_names_values_and_cursor_fragments() {
    for curve_type in [0, 5, 6] {
        let mut state = LegendEntryIteratorState::default();
        let items = [item(1), item(2)];

        assert_eq!(
            next_legend_entry(&mut state, curve_type, &items),
            Some(LegendEntryDescriptor {
                identifier: 10,
                name: "detailed-1".to_owned(),
                value: "value-1-a1-b1".to_owned(),
            })
        );
        assert_eq!(
            next_legend_entry(&mut state, curve_type, &items),
            Some(LegendEntryDescriptor {
                identifier: 20,
                name: "detailed-2".to_owned(),
                value: "value-2-a2-b2".to_owned(),
            })
        );
        assert_eq!(next_legend_entry(&mut state, curve_type, &items), None);
        assert_eq!(state.last_key(), 20);
    }
}

#[test]
fn compact_curve_types_use_common_key_and_leave_value_empty() {
    for curve_type in [1, 2, 3, 4, 7] {
        let mut state = LegendEntryIteratorState::default();

        assert_eq!(
            next_legend_entry(&mut state, curve_type, &[item(3)]),
            Some(LegendEntryDescriptor {
                identifier: 300,
                name: "compact-3".to_owned(),
                value: String::new(),
            })
        );
        assert_eq!(state.last_key(), 300);
    }
}

#[test]
fn unsupported_type_or_missing_saved_key_returns_none_without_state_change() {
    let mut unsupported = LegendEntryIteratorState::default();
    let mut missing_key = LegendEntryIteratorState::default();
    missing_key.record_key(999);

    assert_eq!(next_legend_entry(&mut unsupported, 8, &[item(1)]), None);
    assert_eq!(unsupported.last_key(), -1);
    assert_eq!(next_legend_entry(&mut missing_key, 0, &[item(1)]), None);
    assert_eq!(missing_key.last_key(), 999);
}
