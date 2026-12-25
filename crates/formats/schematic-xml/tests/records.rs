use std::io;
use tiara_format_ports::{Export, Import};
use tiara_format_schematic_xml::{Item, Point, Xml};

#[test]
fn localized_examples_preserve_cdata_and_inline_svg() -> io::Result<()> {
    for svg in [
        "",
        r#"<svg xmlns="http://www.w3.org/2000/svg"><text>Pin A</text></svg>"#,
    ] {
        let bytes = format!(
            r#"<schematic language="fr"><circuit>
<text id="a"><![CDATA[Entrée A]]>{svg}</text>
<text id="b"><![CDATA[Sortie B]]></text>
</circuit></schematic>"#
        )
        .into_bytes();
        let source = Xml.import(&bytes)?;
        assert_eq!(source.language(), Some("fr"));
        let notes = source.texts().collect::<Vec<_>>();
        assert_eq!(notes.len(), 2);
        assert!(notes.iter().all(|t| t.position.is_none() && t.id.is_some()));
        assert_eq!(notes[0].has_svg, !svg.is_empty());
        assert_eq!(notes[0].content, "Entrée A");
        assert_eq!(notes[1].content, "Sortie B");
        assert!(!notes[0].content.contains("<svg"));
        let mut output = Vec::new();
        Xml.export(&source, &mut output)?;
        assert_eq!(output, bytes);
        let updated = source.with_texts(&["a < b & c", &notes[1].content])?;
        output.clear();
        Xml.export(&updated, &mut output)?;
        let xml = std::str::from_utf8(&output).map_err(io::Error::other)?;
        assert!(xml.contains("<![CDATA[a < b & c]]>"));
        assert_eq!(
            xml.split_once("<svg").map(|(_, tail)| tail),
            std::str::from_utf8(&bytes)
                .map_err(io::Error::other)?
                .split_once("<svg")
                .map(|(_, tail)| tail)
        );
    }
    Ok(())
}

#[test]
fn preserve_extensions_and_distinguish_label_from_reference() -> io::Result<()> {
    let bytes=br#"<schematic language="en"><circuit><wire points="-8,0,0,0" start="x" stop="y"/><component typeid="17" type="R" position="0 0" mirrored="1" orientation="270" refid="abc"><parameter idx="3" type="a" value="10k"/><image><label textroot="R1"/></image></component><vendor/><text position="0,8">A &amp; B</text></circuit></schematic>"#;
    let doc = Xml.import(bytes)?;
    assert_eq!(doc.language(), Some("en"));
    let [
        Item::Wire(w),
        Item::Component(c),
        Item::Other(name),
        Item::Text(t),
    ] = doc.items()
    else {
        return Err(io::Error::other("Unexpected item order"));
    };
    assert_eq!(w.points, [Point { x: -8, y: 0 }, Point { x: 0, y: 0 }]);
    assert_eq!(c.label.as_deref(), Some("R1"));
    assert_eq!(c.reference.as_deref(), Some("abc"));
    assert!(c.mirrored);
    assert_eq!(c.orientation, 270);
    assert_eq!(c.parameters[0].value.as_deref(), Some("10k"));
    assert_eq!(name, "vendor");
    assert_eq!(t.content, "A & B");
    let changed = doc.with_texts(&["A ]]> <B>"])?;
    let mut out = Vec::new();
    Xml.export(&changed, &mut out)?;
    assert_eq!(
        out,
        std::str::from_utf8(bytes)
            .map_err(io::Error::other)?
            .replace("A &amp; B", "A ]]&gt; &lt;B&gt;")
            .as_bytes()
    );
    Ok(())
}

#[test]
fn malformed_sheets_are_refused() {
    for items in [
        r#"<wire points="0 0 1"/>"#,
        r#"<wire points="0,,0,1,1"/>"#,
        r#"<wire points="0,0,32768,1"/>"#,
        r#"<component typeid="1" position="0,0" orientation="45"/>"#,
        r#"<text id="a"/><text id="a"/>"#,
        "</circuit><circuit>",
    ] {
        assert!(
            Xml.import(format!("<schematic><circuit>{items}</circuit></schematic>").as_bytes())
                .is_err()
        );
    }
    assert!(Xml.import(b"<!DOCTYPE schematic [<!ENTITY x 'test'>]><schematic><circuit>&x;</circuit></schematic>").is_err());
}
