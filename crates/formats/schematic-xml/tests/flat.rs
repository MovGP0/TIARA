use std::io;
use tiara_format_ports::{Export, Import};
use tiara_format_schematic_xml::{Item, Point, Schematic, Text, Wire, Xml};

fn note(s: &str) -> Item {
    Item::Text(Text::plain(Point { x: -8, y: 16 }, s.to_owned()))
}

#[test]
fn fresh_text_and_attributes_survive_xml_normalization() -> io::Result<()> {
    let payload = "\"/><wire points=\"1,2,3,4\"/>\t\r\n<!--";
    let content = [
        "a\nb\rc\r\nd",
        "\t  ",
        "",
        "<&>\"'",
        "]]>",
        "&amp; &#10;",
        "\u{e9}e\u{301}\u{1f600}",
        payload,
    ];
    let mut items = content.map(note).to_vec();
    let wire = Item::Wire(Wire {
        points: vec![Point { x: 0, y: -8 }, Point { x: 16, y: 0 }],
        group: Some(payload.into()),
        start: None,
        stop: None,
    });
    items.push(wire.clone());
    let file = Schematic::from_items(&items)?;
    let mut bytes = Vec::new();
    Xml.export(&file, &mut bytes)?;
    let result = Xml.import(&bytes)?;
    result.check_flat()?;
    assert_eq!(
        result
            .texts()
            .map(|t| t.content.as_str())
            .collect::<Vec<_>>(),
        content
    );
    assert_eq!(result.items().len(), items.len());
    assert_eq!(result.items().last(), Some(&wire));
    Ok(())
}

#[test]
fn invalid_output_is_rejected_before_publication() {
    for s in ["a\0b", "\u{1}", "\u{b}", "\u{fffe}"] {
        assert!(Schematic::from_items(&[note(s)]).is_err());
    }
    assert!(Schematic::from_items(&[Item::Other("<x/>".into())]).is_err());
}

#[test]
fn extensions_require_a_preserving_template() -> io::Result<()> {
    for xml in [
        "<schematic><circuit/><settings/></schematic>",
        "<schematic><circuit><wire points='0,0,8,8' bus='true'/></circuit></schematic>",
        "<schematic><circuit><text><svg/></text></circuit></schematic>",
        "<schematic><circuit><component typeid='9' position='0,8'><image><label text='R1'/><label text='R2'/></image></component></circuit></schematic>",
        "<schematic><circuit><extra/></circuit></schematic>",
    ] {
        let doc = Xml.import(xml.as_bytes())?;
        assert!(doc.check_flat().is_err());
        let mut bytes = Vec::new();
        Xml.export(&doc, &mut bytes)?;
        assert_eq!(bytes, xml.as_bytes());
    }
    Ok(())
}
