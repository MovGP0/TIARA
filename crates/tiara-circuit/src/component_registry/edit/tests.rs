use super::{Change, Document, Item, Row};

fn group(name: &str) -> Item {
    Item::Group {
        name: name.into(),
        icon: String::new(),
        visible: true,
    }
}

fn button(name: &str, code: i32, handler: &str, source: &str) -> Item {
    Item::Component {
        name: name.into(),
        code,
        handler: handler.into(),
        source: source.into(),
        icon: 0,
        path: String::new(),
    }
}

fn reject(doc: &mut Document, change: Change) -> Result<(), String> {
    let source = doc.encode()?;
    let rows = doc.rows();
    assert!(doc.apply(change).is_err());
    assert_eq!(doc.encode()?, source);
    assert_eq!(doc.rows(), rows);
    Ok(())
}

#[test]
fn adds_typed_rows_and_round_trips_the_desktop_contract() -> Result<(), String> {
    let mut doc = Document::open(&[])?;
    let op = serde_json::from_str::<Change>(
        r#"{"op":"addGroup","item":{"kind":"group","name":"Parts","visible":true,"icon":""}}"#,
    )
    .map_err(|e| e.to_string())?;
    doc.apply(op)?;
    let group_id = doc.rows()[0].id;
    let encoded = serde_json::to_value(&doc.rows()[0]).map_err(|e| e.to_string())?;
    assert_eq!(
        encoded,
        serde_json::json!({"kind":"group","name":"Parts","visible":true,"icon":"","id":group_id})
    );
    assert_eq!(
        serde_json::from_value::<Row>(encoded).map_err(|e| e.to_string())?,
        doc.rows()[0]
    );
    for item in [
        button("Resistor", 9, "TResistor", "AnaComps.dll"),
        button("Amplifiers", -1100, "TSpiceMacroCompHandler", "[Audio IC]"),
        button(
            "My circuit",
            57,
            "TMacroHandler",
            r"$TINA\MacroLib\My circuit.tsm",
        ),
    ] {
        doc.apply(Change::Add {
            parent: group_id,
            item,
        })?;
    }
    let bytes = doc.encode()?;
    assert_eq!(bytes, b"[!Parts]\r\nResistor,9,TResistor,AnaComps.dll,0\r\nAmplifiers,-1100,TSpiceMacroCompHandler,[Audio IC],0\r\nMy circuit,57,TMacroHandler,$TINA\\MacroLib\\My circuit.tsm,0\r\n");
    assert_eq!(Document::open(&bytes)?.rows(), doc.rows());
    Ok(())
}

#[test]
fn edits_keep_opaque_columns_comments_mixed_endings_and_latin1() -> Result<(), String> {
    let source = b"; notes \xe9\r\n [!first]:{orig} ;old\n  named, 009, TResistor , AnaComps.dll , 000 ,r/a,ext,keep  \r\nopaque\n[$other]";
    let mut doc = Document::open(source)?;
    assert_eq!(doc.encode()?, source);
    let rows = doc.rows();
    doc.apply(Change::Replace {
        id: rows[0].id,
        item: Item::Group {
            name: "Réseau".into(),
            visible: false,
            icon: "icons/passive".into(),
        },
    })?;
    doc.apply(Change::Duplicate {
        id: rows[1].id,
        name: "Another".into(),
    })?;
    let copy = doc.rows()[2].id;
    assert_ne!(copy, rows[1].id);
    doc.apply(Change::Replace {
        id: rows[1].id,
        item: button("Ground", 2, "TGnd", "AnaComps.dll"),
    })?;
    assert_eq!(doc.encode()?, b"; notes \xe9\r\n [$R\xe9seau]:{icons/passive} ;old\n  Ground, 2, TGnd , AnaComps.dll , 000 ,,ext,keep  \r\n  Another, 009, TResistor , AnaComps.dll , 000 ,r/a,ext,keep  \r\nopaque\n[$other]");
    doc.apply(Change::Remove { id: copy })?;
    doc.apply(Change::Add {
        parent: rows[1].id,
        item: button("Next", 9, "TResistor", "AnaComps.dll"),
    })?;
    assert!(doc.rows()[2].id > copy);
    reject(&mut doc, Change::Remove { id: copy })
}

#[test]
fn moving_and_removing_a_group_preserves_ids_and_opaque_lines() -> Result<(), String> {
    let mut doc = Document::open(
        b"[!A]\nfirst,1,T,A.dll,1\n; info\nsecond,2,T,A.dll,2\n[!B]\nlast,3,T,B.dll,3",
    )?;
    let rows = doc.rows();
    doc.apply(Change::Move {
        id: rows[1].id,
        up: false,
    })?;
    reject(
        &mut doc,
        Change::Move {
            id: rows[1].id,
            up: false,
        },
    )?;
    doc.apply(Change::Move {
        id: rows[3].id,
        up: true,
    })?;
    assert_eq!(doc.rows(), [3, 4, 0, 2, 1].map(|i| rows[i].clone()));
    let bytes = doc.encode()?;
    assert_eq!(
        bytes,
        b"[!B]\nlast,3,T,B.dll,3\n[!A]\nsecond,2,T,A.dll,2\n; info\nfirst,1,T,A.dll,1"
    );
    assert_eq!(Document::open(&bytes)?.rows().len(), rows.len());
    doc.apply(Change::Remove { id: rows[0].id })?;
    assert_eq!(doc.rows(), rows[3..]);
    assert_eq!(doc.encode()?, b"[!B]\nlast,3,T,B.dll,3\n; info");
    Ok(())
}

#[test]
fn cannot_rebind_rows_through_an_include_or_modify_the_include() -> Result<(), String> {
    let mut doc = Document::open(b"[!A]\n[!B]\n%external.tcr\nunknown,1,T,A.dll,0\n[!C]\n")?;
    let rows = doc.rows();
    for change in [
        Change::Replace {
            id: rows[1].id,
            item: group("Renamed"),
        },
        Change::Move {
            id: rows[0].id,
            up: false,
        },
        Change::Move {
            id: rows[4].id,
            up: true,
        },
        Change::Remove { id: rows[1].id },
        Change::Replace {
            id: rows[1].id,
            item: Item::Group {
                name: "B".into(),
                visible: false,
                icon: String::new(),
            },
        },
        Change::Remove { id: rows[2].id },
        Change::Replace {
            id: rows[2].id,
            item: group("another"),
        },
        Change::Duplicate {
            id: rows[3].id,
            name: "unexpected".into(),
        },
        Change::Add {
            parent: rows[2].id,
            item: button("part", 1, "T", "A.dll"),
        },
        Change::AddGroup {
            item: Item::Include {
                name: "new.tcr".into(),
            },
        },
    ] {
        reject(&mut doc, change)?;
    }
    doc.apply(Change::Add {
        parent: rows[4].id,
        item: button("valid", 1, "T", "A.dll"),
    })?;
    assert_eq!(
        doc.encode()?,
        b"[!A]\n[!B]\n%external.tcr\nunknown,1,T,A.dll,0\n[!C]\nvalid,1,T,A.dll,0\n"
    );
    Ok(())
}

#[test]
fn rejects_bad_bindings_and_record_injection_without_consuming_an_id() -> Result<(), String> {
    let mut doc = Document::open(b"[!Basic]\nResistor,9,TResistor,AnaComps.dll,2\n")?;
    let parent = doc.rows()[0].id;
    for item in [
        button("resistor", 9, "TResistor", "A.dll"),
        button("%A", 9, "TResistor", "A.dll"),
        button("R\n[!hidden]", 9, "TResistor", "A.dll"),
        button("x,y", 9, "TResistor", "A.dll"),
        button("bad", 0, "T", "A.dll"),
        button("bad", 9, "", "A.dll"),
        button("bad", 9, "T", "../A.dll"),
        button("bad", 9, "T", "A.exe"),
        button("bad", 1, "T", "[category]"),
        button("bad", -1, "T", "[]"),
        button("bad", 57, "TMacroHandler", r"C:\Test.tsm"),
        button("bad", 57, "TMacroHandler", r"$TINA\MacroLib\..\Test.tsm"),
        button("bad", 57, "TMacroHandler", r"$TINA\MacroLib\Test.exe"),
        button("bad", 57, "TMacroHandler", r"$TINA\Other\Test.tsm"),
        button(
            "bad",
            57,
            "TMacroHandler",
            r"$TINA\MACROLIB\Test.tsm:stream",
        ),
        button("bad", 57, "TMacroHandler", "A.dll"),
        button("bad", 3, "TMacroHandler", r"$TINA\MacroLib\Test.tsm"),
    ] {
        reject(&mut doc, Change::Add { parent, item })?;
    }
    for name in ["basic", "invalid]", "日本語", "", "a,b"] {
        reject(&mut doc, Change::AddGroup { item: group(name) })?;
    }
    reject(
        &mut doc,
        Change::Replace {
            id: parent,
            item: button("type", 9, "T", "A.dll"),
        },
    )?;
    doc.apply(Change::AddGroup {
        item: group("Next"),
    })?;
    assert_eq!(doc.rows()[2].id, 3);
    for source in [b"[\0]".as_slice(), b"[?Unsupported]", b"[!A]\r[!B]"] {
        assert!(Document::open(source).is_err());
    }
    Ok(())
}
