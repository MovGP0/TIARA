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
