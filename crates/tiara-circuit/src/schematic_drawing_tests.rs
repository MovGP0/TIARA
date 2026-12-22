use super::{escaped, extent, place, to_svg};
use crate::page_setup::{Orientation, PageSetup, Paper};
use crate::schematic_document::{Point, Sheet, WireKind};

fn a_circuit() -> Sheet {
    let mut sheet = Sheet::default();
    sheet.place("R", Point::new(4, 4));
    sheet.place("C", Point::new(12, 4));
    sheet.draw_wire(Point::new(4, 4), Point::new(12, 4), WireKind::Wire);
    sheet.write(crate::schematic_document::NoteKind::Text, Point::new(4, 10));
    sheet
}

#[test]
fn parameter_print_data_contains_only_visible_assignments_and_escapes_text() {
    use crate::global_parameters::GlobalParameterRow;
    use crate::schematic_document::ParameterTextAction;
    let mut sheet = Sheet::default();
    sheet
        .edit_global_parameters(
            &[
                GlobalParameterRow::new("Supply", "a<2", true),
                GlobalParameterRow::new("Bias", "1", false),
            ],
            Vec::new(),
            ParameterTextAction::Place {
                at: Point::new(4, 8),
            },
            &[],
        )
        .unwrap();
    let items = super::items(sheet.document(), &std::collections::BTreeMap::new());
    assert_eq!(items.len(), 1);
    assert!(items[0].svg.contains("Supply=a&lt;2"));
    assert!(!items[0].svg.contains("Configuration"));
    assert!(!items[0].svg.contains("Bias"));
    assert!((items[0].bounds.left - 48.0).abs() < f32::EPSILON);
}

#[test]
fn spice_command_print_data_keeps_literal_lines_and_escapes_their_text() {
    use crate::schematic_document::SpiceTextAction;
    use crate::spice_commands::CommandRow;
    let mut sheet = Sheet::default();
    let rows = [
        (".TRAN", "1n <1u"),
        ("@", "Configuration begin"),
        (".@", "Configuration end"),
    ]
    .map(|(command, value)| CommandRow {
        command: command.into(),
        value: value.into(),
    });
    sheet
        .edit_spice_commands(
            &rows,
            None,
            SpiceTextAction::Place {
                at: Point::new(4, 9),
            },
        )
        .unwrap();
    let items = super::items(sheet.document(), &std::collections::BTreeMap::new());
    assert_eq!(items.len(), 3);
    assert!(items[0].svg.contains(".TRAN 1n &lt;1u"));
    assert!(items[1].svg.contains("@ Configuration begin"));
    assert!(items[2].svg.contains(".@ Configuration end"));
    assert!((items[1].bounds.top - items[0].bounds.top - 8.75).abs() < 1e-6);
}

#[test]
fn an_empty_sheet_has_no_extent_and_is_drawn_at_its_own_size() {
    let sheet = Sheet::default();
    assert_eq!(extent(sheet.document()), None);

    let placed = place(sheet.document(), &PageSetup::default());
    assert!((placed.scale - 1.0).abs() < f32::EPSILON);
}

#[test]
fn the_extent_is_the_corners_of_everything_on_the_sheet() {
    let sheet = a_circuit();
    let (from, to) = extent(sheet.document()).unwrap();

    assert_eq!((from.x, from.y), (4, 4));
    assert_eq!((to.x, to.y), (12, 10));
}

#[test]
fn a_small_circuit_is_not_blown_up_to_fill_the_page() {
    let sheet = a_circuit();
    let placed = place(sheet.document(), &PageSetup::default());

    assert!(
        (placed.scale - 1.0).abs() < f32::EPSILON,
        "a small circuit should be drawn at its own size"
    );
}

#[test]
fn a_circuit_too_big_for_the_page_is_brought_down_to_fit() {
    let mut sheet = Sheet::default();
    sheet.place("R", Point::new(0, 0));
    sheet.place("C", Point::new(400, 300));

    let placed = place(sheet.document(), &PageSetup::default());
    assert!(placed.scale < 1.0, "it should have been brought down");
    assert!(placed.scale > 0.0);

    // And what it covers now fits between the margins.
    let page = PageSetup::default();
    let (_, _, width, height) = page.printable();
    let across = (400.0 + 2.0) * super::UNITS_PER_SQUARE * placed.scale;
    let down = (300.0 + 2.0) * super::UNITS_PER_SQUARE * placed.scale;
    assert!(across <= width.mul_add(super::UNITS_PER_MM, 1.0));
    assert!(down <= height.mul_add(super::UNITS_PER_MM, 1.0));
}

#[test]
fn the_drawing_is_a_page_of_the_size_that_was_chosen() {
    let sheet = a_circuit();
    let page = PageSetup {
        paper: Paper::A4,
        orientation: Orientation::Landscape,
        ..PageSetup::default()
    };
    let svg = to_svg(sheet.document(), &page);

    assert!(svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));
    assert!(svg.ends_with("</svg>\n"));
    // A4 the other way round is 842 by 595 points.
    assert!(svg.contains("width=\"841.9pt\""), "{}", &svg[..120]);
    assert!(svg.contains("height=\"595.3pt\""));
}

#[test]
fn everything_on_the_sheet_reaches_the_drawing() {
    let sheet = a_circuit();
    let svg = to_svg(sheet.document(), &PageSetup::default());

    // One wire, and a box and two labels for each of the two parts.
    assert_eq!(svg.matches("<line").count(), 1);
    assert!(svg.contains(">R<"));
    assert!(svg.contains(">R1<"));
    assert!(svg.contains(">C<"));
    assert!(svg.contains(">C1<"));
    // Three rectangles: the page, and one for each part.
    assert_eq!(svg.matches("<rect").count(), 3);
}

#[test]
fn an_empty_sheet_still_draws_a_page() {
    let svg = to_svg(Sheet::default().document(), &PageSetup::default());
    assert!(svg.contains("<svg"));
    assert!(svg.contains("</svg>"));
    assert_eq!(svg.matches("<line").count(), 0);
}

#[test]
fn a_name_with_a_bracket_in_it_does_not_break_the_drawing() {
    let mut sheet = Sheet::default();
    sheet.place("<a & b>", Point::new(2, 2));

    let svg = to_svg(sheet.document(), &PageSetup::default());
    assert!(svg.contains("&lt;a &amp; b&gt;"));
    assert!(!svg.contains("<a &"));
}

#[test]
fn escaping_leaves_ordinary_text_alone() {
    assert_eq!(escaped("R1"), "R1");
    assert_eq!(escaped("a<b&c>d"), "a&lt;b&amp;c&gt;d");
}

#[test]
fn complete_measured_content_fits_page_margins_even_below_one_percent() {
    use super::{Bounds, PrintItem, UNITS_PER_MM, place_items};
    let page = PageSetup::default();
    let items = [PrintItem {
        svg: String::new(),
        bounds: Bounds {
            left: -250_000.0,
            top: -50_000.0,
            right: 300_000.0,
            bottom: 90_000.0,
        },
    }];
    let placed = place_items(&items, &page);
    assert!(placed.scale > 0.0 && placed.scale < 0.01);
    let (left, top, width, height) = page.printable();
    let bounds = items[0].bounds;
    for x in [bounds.left, bounds.right] {
        let x = x.mul_add(placed.scale, placed.left);
        assert!(x >= left.mul_add(UNITS_PER_MM, 11.0));
        assert!(x <= (left + width).mul_add(UNITS_PER_MM, -11.0));
    }
    for y in [bounds.top, bounds.bottom] {
        let y = y.mul_add(placed.scale, placed.top);
        assert!(y >= top.mul_add(UNITS_PER_MM, 11.0));
        assert!(y <= (top + height).mul_add(UNITS_PER_MM, -11.0));
    }
}
