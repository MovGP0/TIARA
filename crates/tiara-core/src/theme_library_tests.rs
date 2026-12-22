use super::*;

#[derive(Debug, Default)]
struct Platform {
    opens: usize,
    opened: Vec<String>,
    asked: Vec<String>,
    library_present: bool,
    absent_entry_points: Vec<&'static str>,
}

impl ThemeModuleHost for Platform {
    fn open(&mut self, library: &str) -> bool {
        self.opens += 1;
        self.opened.push(library.to_owned());
        self.library_present
    }

    fn entry_point(&mut self, name: &str) -> bool {
        self.asked.push(name.to_owned());
        !self.absent_entry_points.contains(&name)
    }
}

fn present() -> Platform {
    Platform {
        library_present: true,
        ..Platform::default()
    }
}

#[test]
fn every_entry_point_is_bound_once_and_none_is_named_twice() {
    let mut names = THEME_ENTRY_POINTS.to_vec();
    let before = names.len();
    names.sort_unstable();
    names.dedup();

    assert_eq!(before, 47);
    assert_eq!(names.len(), before);
}

#[test]
fn opening_and_closing_a_theme_are_asked_for_first() {
    assert_eq!(THEME_ENTRY_POINTS[0], "OpenThemeData");
    assert_eq!(THEME_ENTRY_POINTS[1], "CloseThemeData");
}

#[test]
fn a_library_that_is_there_is_opened_and_every_entry_point_asked_for() {
    let mut library = ThemeLibrary::new();
    let mut platform = present();

    assert!(ensure_theme_library(Some(&mut library), &mut platform));
    assert_eq!(platform.opened, [THEME_LIBRARY]);
    assert_eq!(platform.asked.len(), 47);
    assert!(library.is_loaded());
}

#[test]
fn nothing_happens_at_all_without_the_lock() {
    let mut platform = present();

    assert!(!ensure_theme_library(None, &mut platform));
    assert_eq!(platform.opens, 0);
    assert!(platform.asked.is_empty());
}

#[test]
fn a_library_already_open_is_not_opened_again() {
    let mut library = ThemeLibrary::new();
    let mut platform = present();
    ensure_theme_library(Some(&mut library), &mut platform);
    ensure_theme_library(Some(&mut library), &mut platform);

    assert_eq!(platform.opens, 1);
    assert_eq!(platform.asked.len(), 47);
}

#[test]
fn a_failed_opening_is_tried_again_on_every_call() {
    let mut library = ThemeLibrary::new();
    let mut platform = Platform::default();

    assert!(!ensure_theme_library(Some(&mut library), &mut platform));
    assert!(!ensure_theme_library(Some(&mut library), &mut platform));
    assert_eq!(platform.opens, 2);
    assert!(platform.asked.is_empty());
}

#[test]
fn the_count_rises_on_every_call_whatever_happened() {
    let mut library = ThemeLibrary::new();
    let mut platform = present();
    ensure_theme_library(Some(&mut library), &mut platform);
    ensure_theme_library(Some(&mut library), &mut platform);

    assert_eq!(library.calls(), 2);

    let mut refused = ThemeLibrary::new();
    let mut absent = Platform::default();
    ensure_theme_library(Some(&mut refused), &mut absent);

    assert_eq!(refused.calls(), 1);
    assert!(!refused.is_loaded());
}

#[test]
fn an_older_library_binds_what_it_has_and_still_answers_yes() {
    let mut library = ThemeLibrary::new();
    let mut platform = Platform {
        library_present: true,
        absent_entry_points: vec!["EnableTheming", "GetThemeIntList"],
        ..Platform::default()
    };

    assert!(ensure_theme_library(Some(&mut library), &mut platform));
    assert_eq!(library.missing(), ["GetThemeIntList", "EnableTheming"]);
}

#[test]
fn a_library_with_everything_leaves_nothing_missing() {
    let mut library = ThemeLibrary::new();
    let mut platform = present();
    ensure_theme_library(Some(&mut library), &mut platform);

    assert!(library.missing().is_empty());
}

#[test]
fn the_entry_points_are_asked_for_in_the_recovered_order() {
    let mut library = ThemeLibrary::new();
    let mut platform = present();
    ensure_theme_library(Some(&mut library), &mut platform);

    assert_eq!(platform.asked, THEME_ENTRY_POINTS);
}
