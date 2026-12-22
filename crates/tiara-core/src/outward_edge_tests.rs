use super::*;

#[test]
fn the_count_is_what_the_table_holds() {
    assert_eq!(OUTWARD.len(), OUTWARD_COUNT);
}

#[test]
fn the_table_is_sorted_so_it_can_be_searched() {
    assert!(OUTWARD.windows(2).all(|pair| pair[0].at < pair[1].at));
}

#[test]
fn something_can_be_found_by_its_address() {
    let known = OUTWARD[0].at;

    assert!(outward_at(known).is_some());
    assert!(outward_at(0).is_none());
}

#[test]
fn an_import_names_both_a_library_and_a_function() {
    for held in imports() {
        assert!(held.library.is_some(), "{:#010X}", held.at);
        assert!(held.function.is_some(), "{:#010X}", held.at);
    }
}

#[test]
fn a_thunk_names_neither() {
    for held in OUTWARD.iter().filter(|held| held.reaches == Reaches::Thunk) {
        assert!(held.library.is_none(), "{:#010X}", held.at);
    }
}

#[test]
fn the_biggest_dependency_is_not_the_operating_system() {
    // By the count of named imports, the largest thing outside this program
    // that it depends on is a VHDL simulator.
    let counted = libraries();

    assert_eq!(counted[0].0, "VHDL_DLL2.DLL");
    let windows: usize = counted.iter().skip(1).map(|(_, seen)| *seen).sum();
    assert!(counted[0].1 > windows, "{} against {windows}", counted[0].1);
}

#[test]
fn a_library_can_be_asked_what_is_taken_from_it() {
    let vhdl = from_library("VHDL_DLL2.DLL");

    assert!(!vhdl.is_empty());
    assert!(from_library("NOTHING.DLL").is_empty());
    for held in &vhdl {
        assert_eq!(held.library, Some("VHDL_DLL2.DLL"));
    }
}

#[test]
fn the_simulator_is_fetched_only_when_something_wants_it() {
    // Which is what makes it a feature the program was built to work
    // without, rather than something it needs to start.
    let vhdl = from_library("VHDL_DLL2.DLL");
    let delayed = vhdl.iter().filter(|held| is_delay_loaded(held)).count();

    assert!(delayed * 2 > vhdl.len(), "{delayed} of {}", vhdl.len());
}

#[test]
fn a_stub_sits_exactly_in_front_of_what_it_stands_for() {
    for held in imports().iter().filter(|held| is_delay_loaded(held)) {
        let stub = stub_for(held).expect("it is delay loaded");

        assert_eq!(held.at - stub.at, STUB_OFFSET, "{:#010X}", held.at);
        assert_eq!(
            stub.function.map(|name| name.trim_start_matches('_')),
            held.function.map(|name| name.trim_start_matches('_')),
            "{:#010X}",
            held.at
        );
    }
}

#[test]
fn some_imports_are_needed_before_anything_can_run() {
    let at_once = needed_at_once();

    assert!(!at_once.is_empty());
    assert!(at_once.len() < imports().len());
    for held in &at_once {
        assert!(stub_for(held).is_none(), "{:#010X}", held.at);
    }
}

#[test]
fn a_stub_is_not_itself_an_import() {
    for held in OUTWARD
        .iter()
        .filter(|held| held.reaches == Reaches::DelayLoadStub)
    {
        assert!(stub_for(held).is_none(), "{:#010X}", held.at);
    }
}

#[test]
fn most_of_them_jump_through_a_slot_the_loader_fills_in() {
    let through = OUTWARD.iter().filter(|held| held.slot.is_some()).count();

    assert!(
        through > OUTWARD.len() / 2,
        "{through} of {}",
        OUTWARD.len()
    );
}

#[test]
fn every_kind_is_represented() {
    for kind in [
        Reaches::Import,
        Reaches::DelayLoadStub,
        Reaches::Thunk,
        Reaches::Other,
    ] {
        assert!(
            OUTWARD.iter().any(|held| held.reaches == kind),
            "{kind:?} is missing"
        );
    }
}

#[test]
fn everything_is_listed_once() {
    let mut places: Vec<u32> = OUTWARD.iter().map(|held| held.at).collect();
    let before = places.len();
    places.sort_unstable();
    places.dedup();

    assert_eq!(places.len(), before);
}
