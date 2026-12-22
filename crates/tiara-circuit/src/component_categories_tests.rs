use super::*;

#[derive(Debug, Default)]
struct Library {
    loaded: bool,
    known: Vec<&'static str>,
    asked: Vec<String>,
}

impl CategoryLibrary for Library {
    fn is_loaded(&mut self) -> bool {
        self.loaded
    }

    fn knows(&mut self, category: &str) -> bool {
        self.asked.push(category.to_owned());
        self.known.contains(&category)
    }
}

fn nothing_loaded() -> Library {
    Library::default()
}

fn loaded(known: &[&'static str]) -> Library {
    Library {
        loaded: true,
        known: known.to_vec(),
        ..Library::default()
    }
}

#[test]
fn the_compiled_in_list_holds_no_name_twice() {
    let mut names = KNOWN_CATEGORIES.to_vec();
    let before = names.len();
    names.sort_unstable();
    names.dedup();

    assert_eq!(names.len(), before);
}

#[test]
fn every_name_is_bracketed() {
    for name in KNOWN_CATEGORIES {
        assert!(name.starts_with('['), "{name}");
        assert!(name.ends_with(']'), "{name}");
    }
}

#[test]
fn the_internal_category_is_itself_one_of_the_known_ones() {
    // Which is what keeps a component already marked internal from being
    // marked again.
    assert!(KNOWN_CATEGORIES.contains(&INTERNAL_CATEGORY));
}

#[test]
fn a_known_category_is_kept_when_nothing_is_loaded() {
    let mut library = nothing_loaded();

    assert_eq!(settle_category(&mut library, "[OpAmp]"), "[OpAmp]");
    assert_eq!(settle_category(&mut library, "[NPN]"), "[NPN]");
}

#[test]
fn an_unknown_category_becomes_internal() {
    let mut library = nothing_loaded();

    assert_eq!(
        settle_category(&mut library, "[Nonsense]"),
        INTERNAL_CATEGORY
    );
    assert_eq!(settle_category(&mut library, ""), INTERNAL_CATEGORY);
}

#[test]
fn nothing_is_asked_of_a_library_that_is_not_loaded() {
    let mut library = nothing_loaded();
    let _ = settle_category(&mut library, "[OpAmp]");

    assert!(library.asked.is_empty());
}

#[test]
fn a_loaded_library_is_asked_instead_of_the_list() {
    let mut library = loaded(&["[Something New]"]);

    assert_eq!(
        settle_category(&mut library, "[Something New]"),
        "[Something New]"
    );
    assert_eq!(library.asked, ["[Something New]"]);
}

#[test]
fn the_two_routes_do_not_agree_and_that_is_the_behaviour() {
    // A category the list knows can be refused by a library that does
    // not, and the other way round.
    let mut without = nothing_loaded();
    let mut with = loaded(&[]);

    assert_eq!(settle_category(&mut without, "[OpAmp]"), "[OpAmp]");
    assert_eq!(settle_category(&mut with, "[OpAmp]"), INTERNAL_CATEGORY);
}

#[test]
fn the_replacement_macro_category_survives_a_library_that_disowns_it() {
    let mut library = loaded(&[]);

    assert_eq!(
        settle_category(&mut library, ALWAYS_ALLOWED_CATEGORY),
        ALWAYS_ALLOWED_CATEGORY
    );
}

#[test]
fn its_reprieve_comes_after_the_library_has_been_asked() {
    let mut library = loaded(&[]);
    let _ = settle_category(&mut library, ALWAYS_ALLOWED_CATEGORY);

    assert_eq!(library.asked, [ALWAYS_ALLOWED_CATEGORY]);
}

#[test]
fn on_the_compiled_in_route_it_is_simply_one_of_the_list() {
    let mut library = nothing_loaded();

    assert_eq!(
        settle_category(&mut library, ALWAYS_ALLOWED_CATEGORY),
        ALWAYS_ALLOWED_CATEGORY
    );
    assert!(KNOWN_CATEGORIES.contains(&ALWAYS_ALLOWED_CATEGORY));
}

#[test]
fn settling_never_fails_and_always_answers_something() {
    let mut library = nothing_loaded();
    for category in ["[OpAmp]", "[Nonsense]", "", "not bracketed"] {
        assert!(
            !settle_category(&mut library, category).is_empty(),
            "{category}"
        );
    }
}

#[test]
fn two_further_names_are_tested_that_did_not_survive() {
    assert_eq!(UNRECOVERED_CATEGORIES, 2);
}
