use super::{Error, Macro, Tsm, decode};
use serde_json::{Value, json};
use tiara_circuit::schematic_document::{Pin, Point, Sheet, exam::Action};
use tiara_format_ports::Export;

type Checked<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn encoded(sheet: &Sheet) -> Checked<Value> {
    let mut bytes = Vec::new();
    Tsm.export(
        &Macro {
            circuit: sheet.project_document(),
            ..Macro::default()
        },
        &mut bytes,
    )?;
    Ok(serde_json::from_slice(&bytes)?)
}

fn resistor() -> (Sheet, u32) {
    let mut sheet = Sheet::default();
    let pins = vec![
        Pin::new("1", Point::new(-1, 0)),
        Pin::new("2", Point::new(1, 0)),
    ];
    let id = sheet.place_pinned_with_value("R", Point::new(5, 6), pins, "1k");
    (sheet, id.number())
}

#[test]
fn exam_requires_version_49_and_keeps_base_components_separate() -> Checked {
    let (mut sheet, id) = resistor();
    let before = encoded(&sheet)?;
    assert_eq!(before["version"], 1);
    assert!(before["circuit"].get("exam").is_none());
    let version = sheet.edit_exam(0, Action::NewVersion)?;
    sheet.edit_exam(
        version,
        Action::SetFault {
            id,
            value: "3k".into(),
        },
    )?;
    sheet.edit_exam(
        version,
        Action::SaveAnswer {
            index: None,
            text: "R1".into(),
            correct: true,
        },
    )?;
    sheet.edit_exam(
        version,
        Action::SaveHint {
            index: None,
            insert: false,
            text: "Check the current.".into(),
            penalty: 20,
        },
    )?;
    let mut saved = encoded(&sheet)?;
    assert_eq!(saved["version"], 49);
    let restored = decode(&serde_json::to_vec(&saved)?)?.circuit;
    assert_eq!(restored.parts()[0].value, "1k");
    assert_eq!(restored.exam(), sheet.document().exam());
    let test = restored.exam_preview(version)?;
    assert_eq!(test.parts()[0].value, "3k");
    assert!(test.exam().is_empty());
    assert_eq!(encoded(&Sheet::holding(test))?["version"], 1);
    let mut reopened = Sheet::holding(restored);
    assert_eq!(reopened.edit_exam(version, Action::DeleteVersion)?, 0);
    assert_eq!(encoded(&reopened)?, before);
    reopened.undo();
    assert_eq!(encoded(&reopened)?, saved);
    saved["version"] = json!(48);
    assert_eq!(decode(&serde_json::to_vec(&saved)?), Err(Error::NotAMacro));
    Ok(())
}

#[test]
fn exam_reader_rejects_untrusted_references_and_invalid_answer_keys() -> Checked {
    let (mut sheet, id) = resistor();
    let version = sheet.edit_exam(0, Action::NewVersion)?;
    sheet.edit_exam(
        version,
        Action::SetFault {
            id,
            value: "2k".into(),
        },
    )?;
    let saved = encoded(&sheet)?;
    let reject = |candidate: Value| -> Checked {
        assert_eq!(
            decode(&serde_json::to_vec(&candidate)?),
            Err(Error::NotAMacro)
        );
        Ok(())
    };
    let mut missing = saved.clone();
    missing["circuit"]["parts"] = json!([]);
    reject(missing)?;
    let mut doubled = saved.clone();
    doubled["circuit"]["exam"]["original"]["answers"] = json!([
        {"text":"A","correct":true},{"text":"B","correct":true}
    ]);
    reject(doubled)?;
    let mut excessive = saved;
    excessive["circuit"]["exam"]["original"]["hints"] = json!([
        {"text":"First","penalty":60},{"text":"Second","penalty":41}
    ]);
    reject(excessive)
}
