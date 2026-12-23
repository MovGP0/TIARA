use std::io;
use tiara_format_ports::{Export, Import};
use tiara_format_qsc::Qsch;

#[test]
fn optional_schematic_collection() -> io::Result<()> {
    let Some(root) = std::env::var_os("TIARA_QSCH_EXAMPLES") else {
        return Ok(());
    };
    let mut count = 0;
    for entry in walkdir::WalkDir::new(root) {
        let e = entry?;
        if !e
            .path()
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("qsch"))
        {
            continue;
        }
        let bytes = std::fs::read(e.path())?;
        let mut file = Qsch
            .import(&bytes)
            .map_err(|err| io::Error::other(format!("{}: {err}", e.path().display())))?;
        let mut out = Vec::new();
        Qsch.export(&file, &mut out)?;
        assert!(bytes == out);
        if let Some(part) = file
            .root
            .children
            .iter_mut()
            .find(|t| t.name == "component")
        {
            part.set_captions("Edited", "10Ω")?;
            out.clear();
            Qsch.export(&file, &mut out)?;
            let doc = Qsch.import(&out)?;
            assert_eq!(doc.drawing()?.components[0].value, "10Ω");
            assert_eq!(doc.root, file.root);
        }
        count += 1;
    }
    eprintln!("Verified {count} QSPICE schematics");
    assert!(count > 0);
    Ok(())
}

#[test]
fn keep_mixed_encoding_opaque_tags_and_order() -> io::Result<()> {
    let bytes=b"\xff\xd8\xff\xdb\xabschematic\r\n\xabvendor: 10\xb5\xbb\r\n\xabtext (1,-2) 1 7 0 0 -1 -1 \"\xef\xbb\xbf10\xce\xa9\"\xbb\r\n\xabwire (1,2) (3,4) \"\x80\"\xbb\xbb";
    let mut doc = Qsch.import(bytes)?;
    let drawing = doc.drawing()?;
    assert_eq!(drawing.notes[0].text, "10Ω");
    assert_eq!(drawing.wires[0].net, "€");
    let mut copy = Vec::new();
    Qsch.export(&doc, &mut copy)?;
    assert_eq!(copy, bytes);
    doc.root.children[2].fields[1] = tiara_format_qsc::Field::Point([9, 10]);
    copy.clear();
    Qsch.export(&doc, &mut copy)?;
    let edited = Qsch.import(&copy)?;
    assert_eq!(edited.root, doc.root);
    assert_eq!(edited.drawing()?.wires[0].to, [9, 10]);
    Ok(())
}

#[test]
fn reject_invalid_tags_and_truncation() {
    for input in [
        &b"not a schematic"[..],
        b"\xff\xd8\xff\xdb\xabschematic",
        b"\xff\xd8\xff\xdb\xabschematic\xabwire (0,0) \"net\"\xbb\xbb",
        b"\xff\xd8\xff\xdb\xabschematic\xabcomponent (0,0) 16 0\xbb\xbb",
        b"\xff\xd8\xff\xdb\xabschematic\xabtext \"\xef\xbb\xbf\xff\"\xbb\xbb",
        b"\xff\xd8\xff\xdb\xabschematic\xbbtrailer",
    ] {
        assert!(Qsch.import(input).is_err());
    }
    let mut deep = b"\xff\xd8\xff\xdb\xabschematic".to_vec();
    deep.extend(b"\xabitem ".repeat(128));
    deep.extend([0xbb; 129]);
    assert!(Qsch.import(&deep).is_err());
}
