//! Text storage, drawing fallback and undo are document responsibilities.

use tiara_circuit::schematic_document::{Document, Point, Sheet};
use tiara_text::equation_text::{TextFormat, parse};

#[test]
fn exponent_note_keeps_source_format_and_history_through_document_serialization() {
    use tiara_circuit::schematic_document::{Document, Point, Sheet};

    let mut sheet = Sheet::default();
    sheet.mark_saved();
    let source = r"\e(Ω,\f(a,b))";
    let id = sheet
        .write_equation_text(source.into(), Point::new(3, 4))
        .unwrap();
    assert!(sheet.document().is_selected(id));
    let document: Document =
        serde_json::from_str(&serde_json::to_string(sheet.document()).unwrap()).unwrap();
    assert_eq!(document.notes()[0].text, source);
    assert_eq!(document.notes()[0].text_format, TextFormat::Tina);
    assert_eq!(
        parse(&document.notes()[0].text).unwrap(),
        parse(source).unwrap()
    );
    sheet.undo();
    assert!(sheet.document().notes().is_empty());
    assert!(!sheet.is_modified());
    sheet.redo();
    assert_eq!(sheet.document().notes()[0].text, source);
}

#[test]
fn index_note_preserves_source_format_and_selected_history_after_serialization() {
    use tiara_circuit::schematic_document::{Document, Point, Sheet};

    let mut sheet = Sheet::default();
    sheet.mark_saved();
    let source = r"\i(Ω,\e(i,2))";
    let id = sheet
        .write_equation_text(source.into(), Point::new(3, 4))
        .unwrap();
    assert!(sheet.document().is_selected(id));
    let document: Document =
        serde_json::from_str(&serde_json::to_string(sheet.document()).unwrap()).unwrap();
    assert_eq!(document.notes()[0].text, source);
    assert_eq!(document.notes()[0].text_format, TextFormat::Tina);
    assert_eq!(
        parse(&document.notes()[0].text).unwrap(),
        parse(source).unwrap()
    );
    sheet.undo();
    assert!(sheet.document().notes().is_empty());
    assert!(!sheet.is_modified());
    sheet.redo();
    assert_eq!(sheet.document().notes()[0].text, source);
}

#[test]
fn overlay_note_keeps_raw_source_format_and_selected_history_through_serialization() {
    use tiara_circuit::schematic_document::{Document, Point, Sheet};

    let mut sheet = Sheet::default();
    sheet.mark_saved();
    let source = r"\o(Ω,\f(^,~))";
    let id = sheet
        .write_equation_text(source.into(), Point::new(3, 4))
        .unwrap();
    assert!(sheet.document().is_selected(id));
    let document: Document =
        serde_json::from_str(&serde_json::to_string(sheet.document()).unwrap()).unwrap();
    assert_eq!(document.notes()[0].text, source);
    assert_eq!(document.notes()[0].text_format, TextFormat::Tina);
    assert_eq!(
        parse(&document.notes()[0].text).unwrap(),
        parse(source).unwrap()
    );
    sheet.undo();
    assert!(sheet.document().notes().is_empty());
    assert!(!sheet.is_modified());
    sheet.redo();
    assert_eq!(sheet.document().notes()[0].text, source);
}

#[test]
fn symbol_source_and_format_survive_serialization_and_one_selected_note_undo() {
    use tiara_circuit::schematic_document::{Document, Point, Sheet};
    let mut sheet = Sheet::default();
    sheet.mark_saved();
    let source = r"gain \s(b) + \s(\e(w,2))";
    let id = sheet
        .write_equation_text(source.into(), Point::new(2, 3))
        .unwrap();
    let saved: Document =
        serde_json::from_str(&serde_json::to_string(sheet.document()).unwrap()).unwrap();
    assert_eq!(saved.notes()[0].text, source);
    assert_eq!(saved.notes()[0].text_format, TextFormat::Tina);
    assert!(sheet.document().is_selected(id));
    sheet.undo();
    assert!(sheet.document().notes().is_empty());
    assert!(!sheet.is_modified());
    sheet.redo();
    assert_eq!(sheet.document().notes()[0].text, source);
}

#[test]
fn formatted_note_keeps_its_source_and_type_through_selection_persistence_and_one_undo() {
    let mut sheet = Sheet::default();
    let part = sheet.place("R", Point::new(1, 2));
    sheet.select(part, false);
    sheet.mark_saved();
    let before = sheet.document().clone();
    let source = "Ω = \\f(n,\\f(a,b))";
    let id = sheet
        .write_equation_text(source.into(), Point::new(4, 5))
        .unwrap();
    let note = &sheet.document().notes()[0];
    assert_eq!(note.id, id);
    assert_eq!(note.text, source);
    assert_eq!(note.text_format, TextFormat::Tina);
    assert_eq!(note.at, Point::new(4, 5));
    assert!(sheet.document().is_selected(id));
    assert!(!sheet.document().is_selected(part));
    let serialized = serde_json::to_value(sheet.document()).unwrap();
    assert_eq!(serialized["notes"][0]["textFormat"], "Tina");
    let loaded: Document = serde_json::from_value(serialized).unwrap();
    assert!(loaded.same_contents(sheet.document()));
    assert!(!loaded.is_selected(id));
    assert!(!loaded.is_modified());
    assert_eq!(
        parse(&loaded.notes()[0].text).unwrap(),
        parse(source).unwrap()
    );
    sheet.undo();
    assert_eq!(sheet.document(), &before);
    assert!(!sheet.is_modified());
    sheet.redo();
    assert_eq!(sheet.document().notes()[0].text_format, TextFormat::Tina);
}

#[test]
fn invalid_formatted_insertion_preserves_the_saved_document_and_redo_branch() {
    let mut sheet = Sheet::default();
    sheet.write_text("previous".into(), Point::new(0, 0));
    sheet.undo();
    sheet.mark_saved();
    let before = sheet.document().clone();
    assert!(
        sheet
            .write_equation_text(r"\f(a,b".into(), Point::new(0, 0))
            .is_err()
    );
    assert_eq!(sheet.document(), &before);
    assert!(!sheet.is_modified());
    assert!(!sheet.can_undo());
    assert!(sheet.can_redo());
    sheet.redo();
    assert_eq!(sheet.document().notes()[0].text, "previous");
}

#[test]
fn legacy_notes_remain_literal_and_legacy_renderers_name_unavailable_formatted_content() {
    let mut sheet = Sheet::default();
    let source = r"\f(n,d)";
    sheet.write_text(source.into(), Point::new(1, 2));
    let value = serde_json::to_value(sheet.document()).unwrap();
    assert!(value["notes"][0].get("textFormat").is_none());
    let legacy: Document = serde_json::from_value(value).unwrap();
    assert_eq!(legacy.notes()[0].text_format, TextFormat::Plain);
    assert_eq!(legacy.notes()[0].literal_display_text(), source);
    sheet
        .write_equation_text(source.into(), Point::new(4, 5))
        .unwrap();
    assert_eq!(
        sheet.document().notes()[1].literal_display_text(),
        "Formatted text renderer required."
    );
    let mut formatted = Sheet::default();
    formatted
        .write_equation_text(source.into(), Point::new(0, 0))
        .unwrap();
    let svg = tiara_circuit::schematic_drawing::to_svg(
        formatted.document(),
        &tiara_circuit::page_setup::PageSetup::default(),
    );
    assert!(svg.contains("Formatted text renderer required."));
    assert!(!svg.contains(source));
}
