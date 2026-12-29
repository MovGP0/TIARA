//! Exercise the editor's checked save path on projects with two instances
//! of the same two-level branch. IDs are local to each sheet.
use super::{Edit, Editor, output_path_tests::TestFile};
use tiara_circuit::{
    macro_interface::{Interface, PinBinding, Source},
    netlist,
    schematic_document::{Document, Pin, Point, Rotation, Sheet, WireKind},
    symbol_library::SymbolLibrary,
};

type Test<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn editor() -> Editor {
    Editor {
        symbols: SymbolLibrary::at(None),
        ..Editor::default()
    }
}

fn references(document: &Document) -> Vec<&str> {
    let mut names = Vec::new();
    for part in document.parts() {
        if part.kind != "BlockPin" {
            names.push(part.label.as_str());
        }
        if let Some(body) = document.macro_body(part.id) {
            names.extend(references(body));
        }
    }
    names
}

fn check_project(before: &Document, after: &Document) {
    assert_eq!(
        references(after),
        [
            "R1", "U1", "R2", "U2", "R3", "R4", "R5", "U3", "R6", "U4", "R7", "R8", "R9", "R10",
        ]
    );
    assert!(after.validate_macro_interfaces().is_ok());
    verify_scope(before, after);
}

fn verify_scope(before: &Document, after: &Document) {
    let nets = netlist::nets(before);
    assert!(nets.iter().any(|net| net.pins.len() == 2));
    assert_eq!(netlist::nets(after), nets);
    assert_eq!(after.wires(), before.wires());
    assert_eq!(after.macro_ports(), before.macro_ports());
    assert_eq!(after.macro_interface(), before.macro_interface());
    assert_eq!(after.parts().len(), before.parts().len());
    for (old, new) in before.parts().iter().zip(after.parts()) {
        let mut expected = old.clone();
        expected.label.clone_from(&new.label);
        assert_eq!(&expected, new);
        assert_eq!(
            before.native_component_class(old.id),
            after.native_component_class(new.id)
        );
        let was = before.macro_body(old.id);
        let now = after.macro_body(new.id);
        assert_eq!(was.is_some(), now.is_some());
        if let Some((body, inner)) = was.zip(now) {
            verify_scope(body, inner);
        }
    }
}

fn round_trip(file: &TestFile) -> Test {
    let mut app = editor();
    app.open(&file.0)?;
    let before = app.sheet.project_document();
    assert_eq!(
        references(&before),
        [
            "R91", "U77", "R91", "U77", "R91", "R92", "R92", "U88", "R91", "U77", "R91", "R92",
            "R92", "R92",
        ]
    );

    // Renumbering within one instance must not silently create collisions
    // with the other instances or mutate the parent's undo history.
    let first = app
        .sheet
        .part_called("U77")
        .ok_or("Missing first instance")?;
    app.sheet.select(first, false);
    assert_eq!(app.enter_macro_scope()?.macro_depth, 1);
    let Err(explanation) = app.edit(Edit::Renumber {}) else {
        return Err("Renumber was allowed inside a macro".into());
    };
    assert!(
        explanation.contains("main") || explanation.contains("root"),
        "{explanation}"
    );
    assert_eq!(app.leave_macro_scope()?.macro_depth, 0);
    assert!(before.same_contents(&app.sheet.project_document()));
    assert!(!app.is_modified());

    app.last_request = Some(super::AnalysisRequest::OperatingPoint);
    let result = app.edit(Edit::Renumber {})?;
    assert!(app.last_request.is_none());
    assert!(result.modified);
    assert_eq!(
        result
            .parts
            .iter()
            .map(|p| p.label.as_str())
            .collect::<Vec<_>>(),
        ["R1", "U1", "U3", "R10"]
    );
    check_project(&before, app.sheet.document());
    app.last_request = Some(super::AnalysisRequest::OperatingPoint);
    app.edit(Edit::Renumber {})?;
    assert!(app.last_request.is_some(), "no change should retain Repeat");
    assert!(!app.edit(Edit::Undo {})?.modified);
    assert!(before.same_contents(&app.sheet.project_document()));
    assert!(app.edit(Edit::Redo {})?.modified);
    check_project(&before, app.sheet.document());

    assert!(!app.save(&file.0)?.modified);
    let mut reopened = editor();
    assert!(!reopened.open(&file.0)?.modified);
    check_project(&before, reopened.sheet.document());
    Ok(())
}

fn draft(child: Option<&Document>, root: bool) -> Test<Document> {
    let mut sheet = Sheet::default();
    let resistor = |sheet: &mut Sheet, x, name| {
        let id = sheet.place_pinned(
            "R",
            Point::new(x, 4),
            vec![
                Pin::new("1", Point::new(0, 0)),
                Pin::new("2", Point::new(5, 0)),
            ],
        );
        assert!(sheet.set_properties(id, name, "1k".into()));
    };
    resistor(&mut sheet, 2, "R91".into());
    let mut right = 7;
    if let Some(body) = child {
        let names: &[&str] = if root { &["U77", "U88"] } else { &["U77"] };
        for name in names {
            let at = Point::new(right + 3, 4);
            // Symbol order is deliberately reversed relative to terminal order.
            let pins = vec![
                Pin::new("Q", Point::new(5, 0)),
                Pin::new("D", Point::new(0, 0)),
            ];
            let id = sheet.place_macro(body.clone(), pins, at)?;
            assert!(sheet.rename(id, *name));
            sheet.draw_wire(Point::new(right, 4), at, WireKind::Wire);
            right += 8;
        }
    }
    resistor(&mut sheet, right + 3, "R92".into());
    sheet.draw_wire(
        Point::new(right, 4),
        Point::new(right + 3, 4),
        WireKind::Wire,
    );
    if root {
        return Ok(sheet.project_document());
    }
    let mut ports = Vec::new();
    for (name, x, end) in [("In", 0, 2), ("Out", right + 10, right + 8)] {
        let at = Point::new(x, 4);
        ports.push(sheet.place_with_pins(
            "BlockPin",
            at,
            Rotation::None,
            false,
            name,
            vec![Pin::new(name, Point::new(0, 0))],
        ));
        sheet.draw_wire(at, Point::new(end, 4), WireKind::Wire);
    }
    Ok(sheet.project_document().with_macro_interface(Interface {
        name: "Stage".into(),
        source: Source::Schematic { ports },
        terminals: vec!["In".into(), "Out".into()],
        pins: vec![
            PinBinding {
                name: "Q".into(),
                terminal: 1,
            },
            PinBinding {
                name: "D".into(),
                terminal: 0,
            },
        ],
        library: None,
        device: None,
        layout: None,
    })?)
}

#[test]
fn renumber_tsm_preserves_pin_bindings_across_independent_nested_instances() -> Test {
    let leaf = draft(None, false)?;
    let branch = draft(Some(&leaf), false)?;
    let file = TestFile::new("tsm");
    let mut creator = editor();
    creator.sheet = Sheet::holding(draft(Some(&branch), true)?);
    creator.save(&file.0)?;
    round_trip(&file)
}

// Construct an uncompressed OBSS hierarchy. Each scope includes two stock
// resistors joined pin-to-pin. No installed macro drawings are required.
fn record(tag: u16, version: u16, payload: &[u8]) -> Test<Vec<u8>> {
    let mut bytes = tag.to_le_bytes().to_vec();
    bytes.extend(version.to_le_bytes());
    bytes.extend(u32::try_from(payload.len())?.to_le_bytes());
    bytes.extend(payload);
    Ok(bytes)
}

const SYMBOL_BYTES: &[u8] = b"test macro pin metadata";

fn component(x: i16, label: &str, body: Option<&[u8]>) -> Test<Vec<u8>> {
    let mut data = x.to_le_bytes().to_vec();
    data.extend(32_i16.to_le_bytes());
    data.extend([0; 5]);
    data.extend(u32::try_from(label.encode_utf16().count())?.to_le_bytes());
    data.extend(label.encode_utf16().flat_map(u16::to_le_bytes));
    data.extend([0; 7]);
    data.extend(b"4k7\0");
    if let Some(inner) = body {
        data.extend(SYMBOL_BYTES);
        data.extend(u32::try_from(inner.len())?.to_le_bytes());
        data.extend(inner);
        data.extend(b"end macro");
        record(0x023a, 0x46, &data)
    } else {
        record(0x020a, 0x46, &data)
    }
}

fn native(child: Option<&[u8]>, root: bool) -> Test<Vec<u8>> {
    let mut bytes = b"OBSS\x1a\x01\0\0\0\0\0".to_vec();
    if root {
        let mut descriptor = Vec::new();
        for field in ["Circuit Description", "V1.10", "", "", "TINA", ""] {
            descriptor.push(u8::try_from(field.len() + 1)?);
            descriptor.extend(field.as_bytes());
            descriptor.push(0);
        }
        descriptor.extend(0_u32.to_le_bytes());
        bytes.extend(record(2, 0, &descriptor)?);
    } else {
        bytes.extend(record(0x0200, 0x15, b"\x0a$Circuit$\0")?);
    }
    bytes.extend(component(16, "R91", None)?);
    if let Some(body) = child {
        bytes.extend(component(160, "U77", Some(body))?);
        if root {
            bytes.extend(component(240, "U88", Some(body))?);
        }
    }
    bytes.extend(component(80, "R92", None)?);
    // Eight native units to the grid square, five squares per resistor.
    let wire: Vec<_> = [56_i16, 32, 80, 32, 2, 56, 32, 80, 32]
        .into_iter()
        .flat_map(i16::to_le_bytes)
        .collect();
    bytes.extend(record(0x0100, 0x17, &wire)?);
    bytes.extend(record(0xff, 0, &[])?);
    Ok(bytes)
}

#[test]
fn renumber_tsc_preserves_wired_nested_records_and_opaque_macro_data() -> Test {
    let leaf = native(None, false)?;
    let branch = native(Some(&leaf), false)?;
    let file = TestFile::new("tsc");
    std::fs::write(&file.0, native(Some(&branch), true)?)?;
    round_trip(&file)?;
    let bytes = std::fs::read(&file.0)?;
    assert_eq!(
        bytes
            .windows(SYMBOL_BYTES.len())
            .filter(|w| *w == SYMBOL_BYTES)
            .count(),
        4
    );
    Ok(())
}
