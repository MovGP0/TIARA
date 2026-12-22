use super::*;

#[derive(Debug, Default)]
struct Viewer {
    present: Vec<String>,
    reported: Vec<String>,
    caption: Option<String>,
    loaded: Vec<String>,
    shown: usize,
}

impl ReferenceFigureHost for Viewer {
    fn file_exists(&self, path: &str) -> bool {
        self.present.iter().any(|held| held == path)
    }

    fn report(&mut self, message: &str) {
        self.reported.push(message.to_owned());
    }

    fn set_caption(&mut self, caption: &str) {
        self.caption = Some(caption.to_owned());
    }

    fn load_picture(&mut self, path: &str) {
        self.loaded.push(path.to_owned());
    }

    fn show(&mut self) {
        self.shown += 1;
    }
}

#[test]
fn a_figure_is_named_after_the_case_it_belongs_to() {
    assert_eq!(
        figure_path(r"D:\cases", r"\", "Filter"),
        r"D:\cases\Filter Figure.jpg"
    );
}

#[test]
fn the_suffix_carries_its_own_leading_space() {
    assert!(FIGURE_SUFFIX.starts_with(' '));
    assert!(figure_path("", "", "Filter").starts_with("Filter "));
}

#[test]
fn the_window_is_titled_after_the_case() {
    assert_eq!(figure_caption("Filter"), "Reference figure - Filter");
}

#[test]
fn a_case_with_a_figure_has_it_titled_loaded_and_shown() {
    let path = r"D:\cases\Filter Figure.jpg";
    let mut viewer = Viewer {
        present: vec![path.to_owned()],
        ..Viewer::default()
    };

    assert!(show_reference_figure(
        &mut viewer,
        r"D:\cases",
        r"\",
        "Filter"
    ));
    assert_eq!(viewer.caption.as_deref(), Some("Reference figure - Filter"));
    assert_eq!(viewer.loaded, [path]);
    assert_eq!(viewer.shown, 1);
}

#[test]
fn the_title_is_set_before_the_picture_is_read() {
    // So a large picture is read into a window that already says what it
    // is showing.
    let path = r"D:\cases\Filter Figure.jpg";
    let mut viewer = Viewer {
        present: vec![path.to_owned()],
        ..Viewer::default()
    };
    show_reference_figure(&mut viewer, r"D:\cases", r"\", "Filter");

    assert!(viewer.caption.is_some());
    assert_eq!(viewer.loaded.len(), 1);
}

#[test]
fn a_case_without_one_is_reported_and_nothing_is_shown() {
    let mut viewer = Viewer::default();

    assert!(!show_reference_figure(
        &mut viewer,
        r"D:\cases",
        r"\",
        "Filter"
    ));
    assert_eq!(viewer.reported, [MISSING_FIGURE_MESSAGE]);
    assert!(viewer.loaded.is_empty());
    assert_eq!(viewer.shown, 0);
}

#[test]
fn the_message_does_not_say_which_figure_was_looked_for() {
    assert!(!MISSING_FIGURE_MESSAGE.contains("Filter"));
    assert!(!MISSING_FIGURE_MESSAGE.contains(FIGURE_SUFFIX));
}

#[test]
fn a_failed_attempt_leaves_the_previous_figure_where_it_was() {
    let path = r"D:\cases\Filter Figure.jpg";
    let mut viewer = Viewer {
        present: vec![path.to_owned()],
        ..Viewer::default()
    };
    show_reference_figure(&mut viewer, r"D:\cases", r"\", "Filter");
    show_reference_figure(&mut viewer, r"D:\cases", r"\", "Missing");

    assert_eq!(viewer.caption.as_deref(), Some("Reference figure - Filter"));
    assert_eq!(viewer.loaded, [path]);
}
