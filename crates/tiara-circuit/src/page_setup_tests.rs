use super::{Margins, Orientation, PageSetup, Paper};

fn near(left: f32, right: f32) -> bool {
    (left - right).abs() < 0.01
}

#[test]
fn the_paper_sizes_are_the_ones_paper_comes_in() {
    assert_eq!(Paper::A4.size(), (210.0, 297.0));
    assert_eq!(Paper::A3.size(), (297.0, 420.0));
    // A3 is two A4s, which is the whole idea of the series.
    assert!(near(Paper::A3.size().1, Paper::A4.size().0 * 2.0));
    assert_eq!(Paper::ALL.len(), 6);
}

#[test]
fn a_size_can_be_asked_for_by_name() {
    assert_eq!(Paper::named("A4"), Some(Paper::A4));
    assert_eq!(Paper::named("letter"), Some(Paper::Letter));
    assert_eq!(Paper::named("foolscap"), None);
}

#[test]
fn turning_the_paper_round_swaps_its_sides() {
    let portrait = PageSetup::default();
    assert_eq!(portrait.size(), (210.0, 297.0));

    let landscape = PageSetup {
        orientation: Orientation::Landscape,
        ..portrait
    };
    assert_eq!(landscape.size(), (297.0, 210.0));
}

#[test]
fn the_margins_come_off_what_may_be_drawn_on() {
    let page = PageSetup::default();
    let (left, top, width, height) = page.printable();

    assert!(near(left, 10.0));
    assert!(near(top, 10.0));
    assert!(near(width, 190.0));
    assert!(near(height, 277.0));
}

#[test]
fn margins_wider_than_the_paper_leave_nothing_rather_than_less() {
    let page = PageSetup {
        margins: Margins {
            left: 500.0,
            top: 500.0,
            right: 500.0,
            bottom: 500.0,
        },
        ..PageSetup::default()
    };
    let (_, _, width, height) = page.printable();

    assert!(near(width, 0.0));
    assert!(near(height, 0.0));
}

#[test]
fn a_page_in_drawing_units_is_the_same_page() {
    let page = PageSetup::default();
    let (across, down) = page.size_in_units();

    // A4 is 595 by 842 points, which is what every PDF of one says.
    assert!((across - 595.0).abs() < 1.0);
    assert!((down - 842.0).abs() < 1.0);
}

#[test]
fn what_was_set_survives_being_written_and_read() {
    let page = PageSetup {
        paper: Paper::Legal,
        orientation: Orientation::Landscape,
        margins: Margins {
            left: 5.0,
            top: 6.0,
            right: 7.0,
            bottom: 8.0,
        },
    };

    let text = serde_json::to_string(&page).unwrap();
    let read_back: PageSetup = serde_json::from_str(&text).unwrap();
    assert_eq!(read_back, page);

    // And a page written before a field existed still reads.
    let older: PageSetup = serde_json::from_str("{}").unwrap();
    assert_eq!(older, PageSetup::default());
}
