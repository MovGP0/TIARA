use super::*;
use crate::netlist::nets;
use tiara_format_ports::{Export, Import};
use tiara_format_schematic_xml::Xml;

fn resolve(c: &Component) -> io::Result<Symbol> {
    if c.type_id != 17 {
        return Err(invalid("Unknown symbol"));
    }
    Ok(Symbol {
        kind: c.kind.clone(),
        label: c
            .label
            .clone()
            .ok_or_else(|| invalid("Missing designator"))?,
        value: String::new(),
        pins: vec![
            Pin::new("A", Point::new(-1, 0)),
            Pin::new("B", Point::new(1, 0)),
        ],
    })
}

#[test]
fn mirrored_quarter_turn_and_native_wire_spacing() -> io::Result<()> {
    let file=Xml.import(br#"<schematic><circuit><wire points="0,8,8,8,8,16"/><component type="R" typeid="17" position="0,0" mirrored="1" orientation="270"><image><label textroot="R1"/></image></component><text position="8,-8">note</text></circuit></schematic>"#)?;
    let mapper = Mapper {
        resolve,
        translations: BTreeMap::new(),
    };
    let model = mapper.to_model(&file)?;
    assert_eq!(model.notes()[0].at, Point::new(1, -1));
    assert_eq!(model.wires().len(), 2);
    assert_eq!(
        nets(&model)[0].pins,
        [(model.parts()[0].id, "A".to_owned())]
    );
    let template = Template {
        file: &file,
        mapper: &mapper,
    };
    assert_eq!(template.to_record(&model)?, file);
    let mut sheet = Sheet::holding(model);
    assert!(sheet.rename(sheet.document().parts()[0].id, "R2"));
    assert!(template.to_record(sheet.document()).is_err());
    Ok(())
}

#[test]
fn translation_binding_and_text_edit_preserve_svg() -> io::Result<()> {
    let file=Xml.import(br#"<schematic><circuit><text id="a"><![CDATA[old]]><svg><text>source</text></svg></text></circuit></schematic>"#)?;
    let mut mapper = Mapper {
        resolve,
        translations: BTreeMap::new(),
    };
    assert!(mapper.to_model(&file).is_err());
    mapper.translations.insert("a".into(), Point::new(4, 5));
    let mut sheet = Sheet::holding(mapper.to_model(&file)?);
    let note = &sheet.document().notes()[0];
    assert_eq!(note.at, Point::new(4, 5));
    sheet
        .replace_text(note.id, "new".to_owned(), TextFormat::Plain)
        .map_err(|_| invalid("Could not edit note"))?;
    let result = Template {
        file: &file,
        mapper: &mapper,
    }
    .to_record(sheet.document())?;
    let mut bytes = Vec::new();
    Xml.export(&result, &mut bytes)?;
    assert_eq!(bytes,br#"<schematic><circuit><text id="a"><![CDATA[new]]><svg><text>source</text></svg></text></circuit></schematic>"#);
    Ok(())
}

#[test]
fn unrepresentable_inputs_are_refused() -> io::Result<()> {
    for item in [
        r#"<wire points="0,0,0,1"/>"#,
        r#"<wire points="0,0,0,8" start="unknown"/>"#,
        r#"<component position="0,0" typeid="9"/>"#,
        r#"<component typeid="17" position="8,8"><subcircuit/></component>"#,
        "<opaque/>",
    ] {
        let file =
            Xml.import(format!("<schematic><circuit>{item}</circuit></schematic>").as_bytes())?;
        assert!(
            Mapper {
                resolve,
                translations: BTreeMap::new()
            }
            .to_model(&file)
            .is_err()
        );
    }
    Ok(())
}

#[test]
fn palette_round_trip_preserves_every_turn_polarity_and_label() -> io::Result<()> {
    for rotation in Rotation::ALL {
        for mirrored in [true, false] {
            let mut s = Sheet::default();
            for (i, (kind, value)) in [
                ("R", "1k"),
                ("C", "10n"),
                ("L", "1m"),
                ("V", "12"),
                ("I", "5m"),
                ("GND", ""),
            ]
            .into_iter()
            .enumerate()
            {
                let x = i32::try_from(i).map_err(io::Error::other)? * 12;
                let id = s.load_part(
                    kind,
                    Point::new(x, -7),
                    rotation,
                    mirrored,
                    format!("{kind}1"),
                    value,
                );
                let pins = crate::draft_symbols::definition(kind)
                    .ok_or_else(|| invalid("missing palette"))?
                    .pins
                    .iter()
                    .map(|p| Pin::new(&p.name, Point::new(p.x, p.y)))
                    .collect();
                s.load_draft_pins(id, pins);
            }
            let p = s.document().parts()[0].joins()[0];
            let q = s.document().parts()[1].joins()[1];
            s.load_wire(&[p, q], None);
            s.push_note(
                NoteKind::Text,
                Point::new(-2, 3),
                "volts & <amps>".into(),
                TextFormat::Plain,
                None,
            );
            let record = Draft.to_record(s.document())?;
            let mut bytes = Vec::new();
            Xml.export(&record, &mut bytes)?;
            let result = Draft.to_model(&Xml.import(&bytes)?)?;
            assert_eq!(result.parts(), s.document().parts());
            assert_eq!(result.notes(), s.document().notes());
            assert_eq!(result.wires(), s.document().wires());
            assert_eq!(nets(&result)[0].pins, nets(s.document())[0].pins);
            let mut imported = Sheet::imported(result);
            assert!(imported.is_modified());
            imported.mark_saved();
            assert!(!imported.is_modified());
        }
    }
    Ok(())
}

#[test]
fn coincident_draft_pins_do_not_turn_into_native_contacts() -> io::Result<()> {
    let source=Xml.import(br#"<schematic><circuit>
      <component typeid="9" type="R" position="0,0"><image><label textroot="R1"/></image></component>
      <component typeid="9" type="R" position="48,0"><image><label textroot="R2"/></image></component>
    </circuit></schematic>"#)?;
    let doc = Draft.to_model(&source)?;
    assert_eq!(doc.parts()[0].joins()[1], doc.parts()[1].joins()[0]);
    assert!(nets(&doc).is_empty());
    assert!(nets(&Draft.to_model(&Draft.to_record(&doc)?)?).is_empty());
    Ok(())
}

#[test]
fn rejects_partial_devices_settings_and_lossy_exports() -> io::Result<()> {
    for item in [
        "",
        r#"<component type="R" typeid="10" position="0,0"><image><label text="R1"/></image></component>"#,
        r#"<component type="R" typeid="9" position="0,0"><parameter idx="3" type="real" value="5"/><image><label text="R1"/></image></component>"#,
        r#"<wire points="0,0,8,8" start="other"/>"#,
        r#"<wire points="0,0,8,8" groupid="a"/>"#,
        r#"<text id="a">unbound</text>"#,
        r#"<text position="8,8" fontsize="10">styled</text>"#,
        r#"<wire points="0,0,0,0"/>"#,
        r#"<text position="8,8">visible</text><config/>"#,
    ] {
        let file =
            Xml.import(format!("<schematic><circuit>{item}</circuit></schematic>").as_bytes())?;
        assert!(Draft.to_model(&file).is_err(), "{item}");
    }
    let mut s = Sheet::default();
    s.place("R", Point::default());
    assert!(Draft.to_record(s.document()).is_err());
    let mut s = Sheet::default();
    s.load_wire(&[Point::default(), Point::new(i32::MAX, 0)], None);
    assert!(Draft.to_record(s.document()).is_err());
    let mut s = Sheet::default();
    s.draw_wire(
        Point::default(),
        Point::new(1, 2),
        crate::schematic_document::WireKind::Bus,
    );
    assert!(Draft.to_record(s.document()).is_err());
    Ok(())
}

#[test]
fn meter_identities_and_the_impedance_test_frequency_survive() -> io::Result<()> {
    for (name, code, value) in [
        ("Voltmeter", 5, ""),
        ("Ammeter", 6, ""),
        ("Ohmmeter", 8, ""),
        ("ImpedanceMeter", 98, "1k"),
    ] {
        let symbol =
            crate::draft_symbols::definition(name).ok_or_else(|| invalid("missing palette"))?;
        let pins = symbol
            .pins
            .iter()
            .map(|p| Pin::new(&p.name, Point::new(p.x, p.y)))
            .collect();
        let mut s = Sheet::default();
        s.place_pinned_with_value(name, Point::new(1, -2), pins, value);
        let file = Draft.to_record(s.document())?;
        let [Item::Component(record)] = file.items() else {
            return Err(invalid("Expected one meter"));
        };
        assert_eq!(record.type_id, code);
        assert_eq!(Draft.to_model(&file)?.parts(), s.document().parts());
    }
    Ok(())
}
