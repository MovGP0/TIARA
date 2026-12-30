use super::{Action, Document, Id, Sheet, Version, eligible};
use crate::schematic_document::{Pin, Point};

fn place(sheet: &mut Sheet, kind: &str, value: &str) -> Id {
    sheet.place_pinned_with_value(
        kind,
        Point::new(0, 0),
        vec![
            Pin::new("1", Point::new(-10, 0)),
            Pin::new("2", Point::new(10, 0)),
        ],
        value,
    )
}

fn fault(id: Id, value: &str) -> Action {
    Action::SetFault {
        id: id.number(),
        value: value.into(),
    }
}

fn answer(index: Option<usize>, text: &str, correct: bool) -> Action {
    Action::SaveAnswer {
        index,
        text: text.into(),
        correct,
    }
}

fn hint(index: Option<usize>, insert: bool, text: &str, penalty: u8) -> Action {
    Action::SaveHint {
        index,
        insert,
        text: text.into(),
        penalty,
    }
}

fn version(doc: &Document, number: u32) -> Result<&Version, String> {
    doc.exam()
        .version(number)
        .ok_or_else(|| format!("Missing version {number}"))
}

#[test]
fn original_is_protected_and_variants_do_not_renumber() -> Result<(), String> {
    let mut sheet = Sheet::default();
    let id = place(&mut sheet, "R", "1k");
    assert!(sheet.document().exam().is_empty());
    sheet.mark_saved();
    for action in [Action::DeleteVersion, fault(id, "2k"), Action::RevertAll] {
        assert!(sheet.edit_exam(0, action).is_err());
    }
    assert!(!sheet.is_modified());
    assert_eq!(sheet.edit_exam(0, Action::NewVersion)?, 1);
    assert!(sheet.is_modified());
    assert_eq!(sheet.edit_exam(1, Action::NewVersion)?, 2);
    sheet.edit_exam(2, fault(id, "2k"))?;
    assert_eq!(sheet.edit_exam(1, Action::DeleteVersion)?, 0);
    assert_eq!(sheet.document().exam().versions(), [2]);
    assert!(sheet.edit_exam(1, Action::NewVersion).is_err());
    assert!(sheet.document().exam_preview(1).is_err());
    assert_eq!(sheet.edit_exam(0, Action::NewVersion)?, 1);
    assert_eq!(sheet.document().exam_preview(1)?.parts()[0].value, "1k");
    assert_eq!(sheet.document().exam_preview(2)?.parts()[0].value, "2k");
    sheet.edit_exam(1, Action::DeleteVersion)?;
    sheet.edit_exam(2, Action::DeleteVersion)?;
    assert!(!sheet.is_modified());
    Ok(())
}

#[test]
fn hardware_mapping_is_version_local_and_preserves_undo_history() -> Result<(), String> {
    let mut sheet = Sheet::default();
    let id = place(&mut sheet, "R", "1k");
    let map = |mask| Action::MapHardware { mask };
    assert!(serde_json::from_str::<Action>(r#"{"type":"mapHardware","mask":1}"#).is_err());
    sheet.edit_exam(0, map(0))?;
    assert!(sheet.document().exam().is_empty());
    sheet.edit_exam(0, map(1))?;
    let first = sheet.edit_exam(0, Action::NewVersion)?;
    let second = sheet.edit_exam(first, Action::NewVersion)?;
    assert_eq!(version(sheet.document(), first)?.off_mask, 0);
    sheet.mark_saved();
    let switches_two_and_eight = (1 << 1) | (1 << 7);
    sheet.edit_exam(first, map(switches_two_and_eight))?;
    assert!(sheet.is_modified());
    sheet.undo();
    assert!(!sheet.is_modified());
    sheet.edit_exam(first, map(0))?;
    assert!(sheet.edit_exam(3, map(1)).is_err());
    assert!(sheet.can_redo());
    sheet.redo();
    sheet.edit_exam(first, fault(id, "2k"))?;
    sheet.edit_exam(first, Action::RevertAll)?;
    assert_eq!(
        version(sheet.document(), first)?.off_mask,
        switches_two_and_eight
    );
    assert_eq!(version(sheet.document(), second)?.off_mask, 0);
    assert_eq!(version(sheet.document(), 0)?.off_mask, 1);
    assert_eq!(sheet.document().parts()[0].value, "1k");
    sheet.edit_exam(first, Action::DeleteVersion)?;
    assert_eq!(sheet.edit_exam(second, Action::NewVersion)?, first);
    assert_eq!(version(sheet.document(), first)?.off_mask, 0);
    Ok(())
}

#[test]
fn version_changes_are_atomic_and_unchanged_actions_preserve_redo() -> Result<(), String> {
    let mut sheet = Sheet::default();
    let first = place(&mut sheet, "R", "1k");
    let second = place(&mut sheet, "V", "5");
    sheet.edit_exam(0, Action::NewVersion)?;
    sheet.edit_exam(1, fault(first, "2k"))?;
    sheet.mark_saved();
    sheet.edit_exam(1, fault(first, "4k"))?;
    sheet.undo();
    assert!(!sheet.is_modified());
    sheet.edit_exam(1, fault(first, "2k"))?;
    assert!(sheet.edit_exam(1, fault(second, "infinity")).is_err());
    assert!(sheet.can_redo());
    sheet.redo();
    assert_eq!(version(sheet.document(), 1)?.faults.len(), 1);
    sheet.edit_exam(1, fault(second, "-1.2"))?;
    sheet.edit_exam(
        1,
        Action::Revert {
            id: second.number(),
        },
    )?;
    assert!(
        sheet
            .edit_exam(
                1,
                Action::Revert {
                    id: second.number()
                }
            )
            .is_err()
    );
    let preview = sheet.document().exam_preview(1)?;
    assert_eq!(preview.parts()[0].value, "4k");
    assert_eq!(preview.parts()[1].value, "5");
    sheet.edit_exam(1, Action::RevertAll)?;
    assert!(version(sheet.document(), 1)?.faults.is_empty());
    sheet.undo();
    assert_eq!(version(sheet.document(), 1)?.faults[0].value, "4k");
    Ok(())
}

#[test]
fn original_accepts_ordered_hints_and_one_correct_answer() -> Result<(), String> {
    let mut sheet = Sheet::default();
    sheet.edit_exam(0, answer(None, "5 V", true))?;
    sheet.edit_exam(0, answer(None, "10 V", true))?;
    let choices = &version(sheet.document(), 0)?.answers;
    assert!(!choices[0].correct);
    assert!(choices[1].correct);
    sheet.edit_exam(0, hint(None, false, "Compute the current", 60))?;
    sheet.edit_exam(0, hint(Some(0), true, "Read the resistors", 40))?;
    let saved = sheet.document().clone();
    for action in [
        answer(Some(0), " 10 V ", true),
        answer(None, " ", false),
        answer(Some(2), "missing", true),
        hint(Some(0), false, "Over budget", 41),
        hint(None, false, "Over budget", 255),
        hint(Some(2), true, "Missing", 0),
        hint(None, false, "\0", 0),
        Action::DeleteHint { index: 2 },
        Action::DeleteAnswer { index: 2 },
    ] {
        assert!(sheet.edit_exam(0, action).is_err());
        assert_eq!(sheet.document(), &saved);
    }
    let hints = &version(sheet.document(), 0)?.hints;
    assert_eq!(hints[0].text, "Read the resistors");
    assert_eq!(hints[1].text, "Compute the current");
    sheet.edit_exam(0, answer(Some(0), "2 V", true))?;
    sheet.edit_exam(0, hint(Some(0), false, "Use Ohm's law", 20))?;
    sheet.edit_exam(0, Action::DeleteAnswer { index: 1 })?;
    sheet.edit_exam(0, Action::DeleteHint { index: 1 })?;
    let original = version(sheet.document(), 0)?;
    assert!(original.answers[0].correct);
    assert_eq!(original.hints[0].penalty, 20);
    assert!(sheet.document().exam_preview(0)?.exam().is_empty());
    Ok(())
}

#[test]
fn faults_only_accept_supported_numeric_draft_values() -> Result<(), String> {
    let mut sheet = Sheet::default();
    sheet.edit_exam(0, Action::NewVersion)?;
    for kind in ["R", "C", "L", "V", "I"] {
        let id = place(&mut sheet, kind, "1k");
        for value in [
            "", "1000", "1e999", "NaN", "1k\n.END", "5V", "DC 10", "gain",
        ] {
            assert!(sheet.edit_exam(1, fault(id, value)).is_err());
        }
        for value in ["0", "-1"] {
            assert_eq!(
                sheet.edit_exam(1, fault(id, value)).is_ok(),
                matches!(kind, "V" | "I")
            );
        }
        sheet.edit_exam(1, fault(id, "10u"))?;
    }
    for (kind, value) in [("D", "1"), ("R", "gain"), ("V", "DC 5"), ("C", "0")] {
        let id = place(&mut sheet, kind, value);
        assert!(sheet.edit_exam(1, fault(id, "1m")).is_err());
    }
    let unpinned = sheet.place("R", Point::new(0, 0));
    assert!(sheet.edit_exam(1, fault(unpinned, "1m")).is_err());
    assert!(sheet.edit_exam(1, fault(Id::none(), "1m")).is_err());
    let id = place(&mut sheet, "R", "1k");
    sheet.document.native_classes.insert(id, 1);
    assert!(sheet.edit_exam(1, fault(id, "1m")).is_err());
    sheet.document.retain_native_source(b"native");
    assert!(sheet.edit_exam(0, Action::NewVersion).is_err());
    assert!(sheet.document().exam_preview(0).is_err());
    Ok(())
}

#[test]
fn deleting_an_owner_prunes_each_version_even_inside_a_selection() -> Result<(), String> {
    let mut sheet = Sheet::default();
    let id = place(&mut sheet, "R", "1k");
    for number in [1, 2] {
        sheet.edit_exam(0, Action::NewVersion)?;
        sheet.edit_exam(number, fault(id, "2k"))?;
    }
    sheet.select(id, false);
    sheet.hide_or_reconnect_selection();
    assert!(!eligible(&sheet.document().parts()[0]));
    sheet.document().validate_exam()?;
    assert!(sheet.edit_exam(1, fault(id, "3k")).is_err());
    sheet.hide_or_reconnect_selection();
    sheet.set_selection_locked(true);
    assert!(!eligible(&sheet.document().parts()[0]));
    sheet.document().validate_exam()?;
    sheet.delete_selection();
    assert_eq!(version(sheet.document(), 1)?.faults.len(), 1);
    sheet.select(id, false);
    sheet.set_selection_locked(false);
    assert!(sheet.enter_macro());
    assert!(sheet.edit_exam(0, Action::NewVersion).is_err());
    sheet.select(id, false);
    sheet.delete_selection();
    sheet.project_document().validate_exam()?;
    assert!(sheet.leave_macro());
    assert!(version(sheet.document(), 1)?.faults.is_empty());
    assert!(version(sheet.document(), 2)?.faults.is_empty());
    sheet.undo();
    assert_eq!(sheet.document().exam_preview(2)?.parts()[0].value, "2k");
    sheet.select(id, false);
    sheet.delete_selection();
    assert!(version(sheet.document(), 2)?.faults.is_empty());
    Ok(())
}

#[test]
fn preview_strips_author_data_and_respects_sheet_local_identity()
-> Result<(), Box<dyn std::error::Error>> {
    let mut sheet = Sheet::default();
    let id = place(&mut sheet, "R", "1k");
    sheet.edit_exam(0, Action::NewVersion)?;
    sheet.edit_exam(1, fault(id, "2k"))?;
    sheet.edit_exam(1, answer(None, "secret", true))?;
    sheet.edit_exam(1, Action::MapHardware { mask: u8::MAX })?;
    let body = sheet.document().clone();
    let block = sheet.place("Macro", Point::new(30, 0));
    assert!(sheet.set_macro_body(block, body));
    let encoded = serde_json::to_string(sheet.document())?;
    let decoded: Document = serde_json::from_str(&encoded)?;
    decoded.validate_exam()?;
    let preview = decoded.exam_preview(1)?;
    assert_eq!(preview.parts()[0].value, "2k");
    assert_eq!(
        preview.macro_body(block).ok_or("missing block")?.parts()[0].value,
        "1k"
    );
    assert!(!serde_json::to_string(&preview)?.contains("secret"));
    assert!(!serde_json::to_string(&preview)?.contains("offMask"));
    assert_eq!(decoded.parts()[0].value, "1k");
    assert_eq!(version(&decoded, 1)?.answers[0].text, "secret");
    Ok(())
}

#[test]
fn persisted_exams_reject_invalid_ownership_and_malformed_versions()
-> Result<(), Box<dyn std::error::Error>> {
    let mut sheet = Sheet::default();
    let id = place(&mut sheet, "R", "1k");
    sheet.edit_exam(0, Action::NewVersion)?;
    sheet.edit_exam(1, fault(id, "2k"))?;
    let encoded = serde_json::to_value(sheet.document())?;
    let mut bad = encoded.clone();
    let variant = &encoded["exam"]["variants"][0];
    bad["exam"]["variants"] = serde_json::json!([variant, variant]);
    assert!(
        serde_json::from_value::<Document>(bad)?
            .validate_exam()
            .is_err()
    );
    for (key, data) in [
        ("faults", serde_json::json!([{"id":999,"value":"1k"}])),
        (
            "faults",
            serde_json::json!([{"id":1,"value":"2k"},{"id":1,"value":"3k"}]),
        ),
        ("faults", serde_json::json!([{"id":1,"value":"-1k"}])),
        (
            "answers",
            serde_json::json!([{"text":"a","correct":true},{"text":"b","correct":true}]),
        ),
        ("hints", serde_json::json!([{"text":"a","penalty":101}])),
    ] {
        let mut bad = encoded.clone();
        bad["exam"]["variants"][0][1][key] = data;
        assert!(
            serde_json::from_value::<Document>(bad)?
                .validate_exam()
                .is_err()
        );
    }
    let mut bad = sheet.document().clone();
    bad.parts.push(bad.parts[0].clone());
    assert!(bad.exam_preview(1).is_err());
    let block = sheet.place("Macro", Point::new(30, 0));
    assert!(sheet.set_macro_body(block, bad));
    assert!(sheet.document().validate_exam().is_err());
    Ok(())
}
