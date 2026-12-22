use super::{DRAWING_EXTENSION, Printing, open_for_printing, print_status};
use crate::schematic_editor::SchematicEditor;
use tiara_core::page_setup::{Orientation, PageSetup, Paper};
use tiara_core::schematic_document::Point;

#[test]
fn the_actual_print_producer_emits_the_own_tsm_body_and_authoritative_pins() {
    use tiara_core::schematic_document::Pin;
    let mut editor = SchematicEditor::default();
    editor.sheet_mut().place_pinned_with_value(
        "R",
        Point::new(4, 4),
        vec![
            Pin::new("1", Point::new(-3, 0)),
            Pin::new("2", Point::new(3, 0)),
        ],
        "1k",
    );
    let svg = editor.drawing();
    assert!(
        svg.contains("M-36 0h14v-9h44v18h-44v-9m44 0h14"),
        "the resistor body is still a name box"
    );
    assert!(
        svg.contains("data-print-pin=\"1\""),
        "saved pins are missing"
    );
    assert!(
        svg.contains("data-print-pin=\"2\""),
        "saved pins are missing"
    );
    assert!(svg.contains("1k"), "the component value is missing");
}

#[test]
fn the_editor_shows_neither_panel_to_begin_with() {
    let editor = SchematicEditor::default();
    assert_eq!(editor.printing(), Printing::Nothing);
    assert_eq!(*editor.page(), PageSetup::default());
}

#[test]
fn choosing_a_page_keeps_it() {
    let mut editor = SchematicEditor::default();
    let page = PageSetup {
        paper: Paper::A3,
        orientation: Orientation::Landscape,
        ..PageSetup::default()
    };

    editor.set_page(page);
    assert_eq!(*editor.page(), page);
    // And the drawing follows it: A3 the other way round is 1191 points
    // across.
    assert!(editor.drawing().contains("width=\"1190."));
}

#[test]
fn the_preview_and_the_printer_are_given_the_same_drawing() {
    let mut editor = SchematicEditor::default();
    editor.sheet_mut().place("R", Point::new(4, 4));

    let shown = editor.drawing();
    let written = editor.drawing();
    assert_eq!(shown, written);
    assert!(shown.contains(">R1<"));
}

#[test]
fn a_circuit_with_no_file_is_printed_from_the_temporary_folder() {
    let editor = SchematicEditor::default();
    let path = editor.drawing_path();

    assert_eq!(
        path.extension().and_then(|it| it.to_str()),
        Some(DRAWING_EXTENSION)
    );
    assert!(path.starts_with(std::env::temp_dir()));
}

#[test]
fn a_circuit_with_a_file_is_printed_beside_it() {
    let folder = std::env::temp_dir().join(format!("tiara-print-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let circuit = folder.join("divider.tsc");
    let source = std::path::Path::new(env!("TIARA_EXAMPLES")).join("4011 Oscillator.TSC");
    std::fs::copy(source, &circuit).unwrap();

    let mut editor = SchematicEditor::default();
    editor.open_from(Some(&circuit));
    assert_eq!(editor.said(), None);

    assert_eq!(editor.drawing_path(), circuit.with_extension("svg"));

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn the_drawing_is_written_where_it_was_asked_for() {
    let folder = std::env::temp_dir().join(format!("tiara-print-out-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let path = folder.join("deeper").join("circuit.svg");

    let mut editor = SchematicEditor::default();
    editor.sheet_mut().place("R", Point::new(4, 4));
    editor.write_the_drawing(&path).unwrap();

    let written = std::fs::read_to_string(&path).unwrap();
    assert!(written.starts_with("<svg"));
    assert!(written.contains(">R1<"));

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn print_status_distinguishes_ready_output_from_an_open_error() {
    let path = std::path::Path::new("circuit.svg");
    assert_eq!(
        print_status(path, Ok(())),
        "circuit.svg - print it from there"
    );
    assert_eq!(
        print_status(path, Err(std::io::Error::other("open failed"))),
        "circuit.svg: open failed"
    );
}

#[test]
fn the_panels_are_shown_one_at_a_time() {
    let mut editor = SchematicEditor::default();
    editor.show_printing(Printing::PageSetup);
    assert_eq!(editor.printing(), Printing::PageSetup);

    editor.show_printing(Printing::Preview);
    assert_eq!(editor.printing(), Printing::Preview);

    editor.show_printing(Printing::Nothing);
    assert_eq!(editor.printing(), Printing::Nothing);
}

#[test]
fn printing_somewhere_that_is_not_windows_says_so_rather_than_failing_oddly() {
    // On Windows this hands the file over and is not run here; anywhere
    // else it says plainly that opening it is not wired up.
    if cfg!(target_os = "windows") {
        return;
    }
    let refused = open_for_printing(std::path::Path::new("nowhere.svg"));
    assert!(refused.is_err());
}
