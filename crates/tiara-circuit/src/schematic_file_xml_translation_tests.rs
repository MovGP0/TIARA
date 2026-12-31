use super::{
    Point, Sheet, checked, decode, decode_container, encode_container, encode_obss_string, texts,
};
use crate::equation_text::TextFormat;
use crate::schematic_document::{TextAppearance, XmlTranslation};
use tiara_format_ports::Import;
use tiara_format_schematic_xml::{Schematic, Xml};

type Test<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn overlay(items: &str) -> Test<Schematic> {
    Ok(Xml.import(format!("<schematic><circuit>{items}</circuit></schematic>").as_bytes())?)
}

fn source(keys: &[&str]) -> Test<Vec<u8>> {
    let mut sheet = Sheet::default();
    sheet.write_native_text(
        "First Text_NOT_AN_ID".into(),
        Point::new(1, -2),
        TextFormat::Plain,
    )?;
    sheet.write_native_text("Second".into(), Point::new(6, 9), TextFormat::Plain)?;
    sheet.write_python_script(
        "print(1)".into(),
        Point::new(3, 8),
        true,
        TextAppearance::native_default(),
    )?;
    let mut file = decode_container(&checked::encode(sheet.document())?.0)?;
    for (record, key) in file
        .records
        .iter_mut()
        .filter(|r| r.tag == texts::TAG)
        .zip(keys)
    {
        let field = texts::decode(record)?
            .and_then(|note| note.identity_at)
            .ok_or("identity")?;
        record.data.truncate(field);
        record.data.extend(encode_obss_string(key));
    }
    Ok(encode_container(&file)?)
}

#[test]
fn reverse_order_svg_unicode_and_partial_overlays_keep_anchors_and_history() -> Test {
    let original = source(&["Text_A", "Text_B", "Text_C"])?;
    let mut sheet = Sheet::holding(decode(&original)?);
    let initial = sheet.document().clone();
    let xml = overlay(
        r#"<text type="1" id="Text_B" changed="False"><![CDATA[Két
sor
]]><svg><text id="Text_A">Not a target</text></svg></text>
<text id="Text_A">Ω &amp; µ</text>"#,
    )?;
    let edit = XmlTranslation::prepare(sheet.document(), &xml)?;
    assert_eq!(edit.changes().len(), 2);
    assert!(!sheet.can_undo());
    let selected = initial.notes()[1].id;
    sheet.select(selected, false);
    edit.apply(&mut sheet)?;
    assert!(sheet.document().is_selected(selected));
    let bytes = checked::encode(sheet.document())?.0;
    let after = decode(&bytes)?;
    assert_eq!(after.notes()[0].text, "Ω & µ");
    assert_eq!(after.notes()[1].text, "Két\nsor");
    for (old, note) in initial.notes().iter().zip(after.notes()) {
        assert_eq!(old.at, note.at);
        let mut style = old.native_text.clone().ok_or("style")?;
        style.line_attributes.resize(note.text.lines().count(), 0);
        assert_eq!(note.native_text.as_ref(), Some(&style));
    }
    let script = |data: &[u8]| -> Test<_> {
        Ok(decode_container(data)?
            .records
            .into_iter()
            .find(|r| texts::translation_key(r).is_some_and(|(key, _)| key == "Text_C"))
            .ok_or("missing script")?)
    };
    assert_eq!(script(&original)?, script(&bytes)?);
    assert_eq!(XmlTranslation::prepare(&after, &xml)?.changes().len(), 0);
    sheet.undo();
    assert!(sheet.document().same_block(&initial));
    assert!(!sheet.can_undo());
    sheet.redo();
    assert_eq!(checked::encode(sheet.document())?.0, bytes);
    let mut reopened = Sheet::holding(after);
    let single = overlay(r#"<text id="Text_B">Updated</text>"#)?;
    XmlTranslation::prepare(reopened.document(), &single)?.apply(&mut reopened)?;
    assert_eq!(reopened.document().notes()[0].text, "Ω & µ");
    assert_eq!(reopened.document().notes()[1].text, "Updated");
    Ok(())
}

#[test]
fn reject_ambiguous_mixed_special_missing_or_changed_sources_atomically() -> Test {
    let mut sheet = Sheet::holding(decode(&source(&["Text_A", "Text_B", "Text_C"])?)?);
    let initial = sheet.document().clone();
    let one = r#"<text id="Text_A">Replacement</text>"#;
    for more in [
        r#"<text id="Text_NOT_AN_ID">new</text>"#,
        r#"<text id="text_b">case</text>"#,
        r#"<text id="Text_C">unsafe</text>"#,
        r#"<text id="Text_B" position="8,8">other</text>"#,
        r#"<text id="Text_B"><svg><text>caption only</text></svg></text>"#,
        r#"<text id="Text_B"><foreign>unknown</foreign></text>"#,
        r#"<text id="Text_B" type="7">script</text>"#,
        "<text>missing</text>",
        r#"<wire points="0,8,16,8"/>"#,
    ] {
        let file = overlay(&format!("{one}{more}"))?;
        assert!(
            XmlTranslation::prepare(sheet.document(), &file).is_err(),
            "{more}"
        );
    }
    assert!(overlay(&format!("{one}{one}")).is_err());
    let xml = overlay(one)?;
    assert!(XmlTranslation::prepare(Sheet::default().document(), &xml).is_err());
    let duplicate = decode(&source(&["Text_A", "Text_A", "Text_C"])?)?;
    assert!(XmlTranslation::prepare(&duplicate, &xml).is_err());
    assert!(sheet.document().same_block(&initial) && !sheet.can_undo());
    let edit = XmlTranslation::prepare(sheet.document(), &xml)?;
    let mut other = Sheet::holding(decode(&source(&["Text_B", "Text_A", "Text_C"])?)?);
    assert!(initial.same_contents(other.document()));
    assert!(edit.apply(&mut other).is_err() && !other.can_undo());
    let edit = XmlTranslation::prepare(sheet.document(), &xml)?;
    sheet.replace_text(
        initial.notes()[0].id,
        "Local edit".into(),
        TextFormat::Plain,
    )?;
    assert!(edit.apply(&mut sheet).is_err());
    assert_eq!(sheet.document().notes()[0].text, "Local edit");
    Ok(())
}

// The original language overlays are optional local evidence, never bundled.
#[test]
fn original_language_files_bind_only_to_their_saved_text_ids() -> Test {
    let Some(dir) = std::env::var_os("TIARA_XML_OSCILLATORS") else {
        return Ok(());
    };
    let dir = std::path::Path::new(&dir);
    for (name, other) in [
        ("Hartley Oscillator 1", "COLPITTS Oscillator"),
        ("COLPITTS Oscillator", "Hartley Oscillator 1"),
    ] {
        let bytes = std::fs::read(dir.join(format!("{name}.TSC")))?;
        let xml = Xml.import(&std::fs::read(dir.join(format!("{name}.hu.xml")))?)?;
        let wrong = Xml.import(&std::fs::read(dir.join(format!("{other}.hu.xml")))?)?;
        let mut sheet = Sheet::holding(decode(&bytes)?);
        assert!(
            XmlTranslation::prepare(sheet.document(), &wrong)
                .is_err_and(|e| e.contains("No matching text ID"))
        );
        // The text objects in both circuits occur in reverse XML order.
        // COLPITTS is compressed and also carries an untranslated note.
        let original = sheet.document().clone();
        let edit = XmlTranslation::prepare(sheet.document(), &xml)?;
        assert_eq!(edit.changes().len(), 2);
        edit.apply(&mut sheet)?;
        let saved = checked::encode(sheet.document())?.0;
        let reopened = decode(&saved)?;
        assert_eq!(XmlTranslation::prepare(&reopened, &xml)?.changes().len(), 0);
        let translated = xml.texts().collect::<Vec<_>>();
        let notes = |doc: &super::Document| {
            doc.notes()
                .iter()
                .filter(|note| note.native_text.is_some())
                .cloned()
                .collect::<Vec<_>>()
        };
        let before = notes(&original);
        let after = notes(&reopened);
        assert_eq!(
            before.len(),
            if name.starts_with("COLPITTS") { 3 } else { 2 }
        );
        assert_eq!(before[2..], after[2..]);
        for (note, entry) in after.iter().zip(translated.iter().rev()) {
            assert_eq!(note.text, entry.content.trim_end_matches('\n'));
        }
        sheet.undo();
        assert_eq!(checked::encode(sheet.document())?.0, bytes);
    }
    Ok(())
}
