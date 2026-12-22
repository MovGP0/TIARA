use super::*;

fn all_layouts() -> Vec<&'static ManagedLayout> {
    RECOVERED_LAYOUTS.into_iter().chain(SWEPT_LAYOUTS).collect()
}

#[test]
fn three_recovered_pairs_share_a_first_string_and_differ_in_the_second() {
    let pairs = [
        TEXT_PAIR_0X38_0X58,
        TEXT_PAIR_0X38_0X68,
        TEXT_PAIR_0X38_0X78,
    ];
    let mut seconds = Vec::new();
    for pair in pairs {
        assert_eq!(pair.fields[0].0, 0x38, "{:#X}", pair.finaliser);
        seconds.push(pair.fields[1].0);
    }
    seconds.sort_unstable();
    seconds.dedup();

    assert_eq!(seconds, [0x58, 0x68, 0x78]);
}

#[test]
fn no_layout_names_one_offset_twice() {
    for layout in all_layouts() {
        let mut offsets: Vec<usize> = layout.fields.iter().map(|(at, _)| *at).collect();
        let before = offsets.len();
        offsets.sort_unstable();
        offsets.dedup();

        assert_eq!(offsets.len(), before, "{:#X}", layout.finaliser);
    }
}

#[test]
fn a_clean_up_routine_almost_always_releases_in_the_order_the_fields_sit() {
    // Almost: a handful release one field out of turn, which is worth
    // keeping rather than tidying, because the order is otherwise the
    // order the fields were declared in and that is what makes it
    // evidence.
    let all = all_layouts();
    let out_of_order: Vec<u32> = all
        .iter()
        .filter(|layout| {
            let offsets: Vec<usize> = layout.fields.iter().map(|(at, _)| *at).collect();
            let mut sorted = offsets.clone();
            sorted.sort_unstable();
            offsets != sorted
        })
        .map(|layout| layout.finaliser)
        .collect();

    assert!(out_of_order.len() * 20 < all.len(), "{out_of_order:?}");
    assert!(out_of_order.contains(&0x0131_23A0));
    assert!(out_of_order.contains(&0x0131_7AA0));
}

#[test]
fn no_field_of_known_width_runs_into_the_next() {
    for layout in all_layouts() {
        let mut fields = layout.fields.to_vec();
        fields.sort_by_key(|(at, _)| *at);
        for pair in fields.windows(2) {
            let (at, field) = pair[0];
            let (next, _) = pair[1];
            if let Some(width) = field.width() {
                assert!(at + width <= next, "{at:#X} of {:#X}", layout.finaliser);
            }
        }
    }
}

#[test]
fn every_swept_layout_holds_at_least_one_field() {
    for layout in SWEPT_LAYOUTS {
        assert!(!layout.fields.is_empty(), "{:#X}", layout.finaliser);
    }
}

#[test]
fn a_layout_is_named_after_the_routine_it_came_from() {
    assert_eq!(RECORD_AT_012FB340.finaliser, 0x012F_B340);
    assert_eq!(RECORD_AT_0135C350.finaliser, 0x0135_C350);
}

#[test]
fn a_run_of_elements_has_no_width_that_can_be_worked_out() {
    assert_eq!(
        ManagedField::Elements {
            element_type: 0x00B9_F960,
            count: 2
        }
        .width(),
        None
    );
}

#[test]
fn a_run_of_strings_is_eight_bytes_each() {
    assert_eq!(ManagedField::Texts(1).width(), Some(8));
    assert_eq!(ManagedField::Texts(3).width(), Some(24));
    assert_eq!(ManagedField::Interface.width(), Some(8));
}

#[test]
fn a_field_can_be_looked_up_by_where_it_sits() {
    assert_eq!(
        INTERFACE_HEAVY_RECORD.field_at(0x088),
        Some(ManagedField::Interface)
    );
    assert_eq!(
        INTERFACE_HEAVY_RECORD.field_at(0x068),
        Some(ManagedField::Texts(3))
    );
}

#[test]
fn an_offset_the_record_does_not_manage_has_nothing_there() {
    // Which is not the same as nothing being there: an unmanaged field —
    // a number, say — never appears in a clean-up routine at all.
    assert_eq!(INTERFACE_HEAVY_RECORD.field_at(0x000), None);
    assert_eq!(INTERFACE_HEAVY_RECORD.field_at(0x084), None);
}

#[test]
fn the_large_record_is_mostly_references_to_other_things() {
    let interfaces = INTERFACE_HEAVY_RECORD
        .fields
        .iter()
        .filter(|(_, field)| *field == ManagedField::Interface)
        .count();

    assert!(interfaces * 2 > INTERFACE_HEAVY_RECORD.fields.len());
}

#[test]
fn the_small_record_leaves_a_gap_before_its_last_interface() {
    // Room for four eight-byte fields that need no releasing.
    assert_eq!(SMALL_RECORD.field_at(0x58), Some(ManagedField::Interface));
    for offset in [0x60, 0x68, 0x70, 0x78] {
        assert_eq!(SMALL_RECORD.field_at(offset), None, "{offset:#X}");
    }
    assert_eq!(SMALL_RECORD.last_offset(), 0x80);
}
