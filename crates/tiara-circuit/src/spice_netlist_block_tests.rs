use super::*;
use crate::schematic_document::{Pin, Point, Sheet, WireKind, block::BlockSymbol};

type Checked = Result<(), Box<dyn std::error::Error>>;

fn stock(kind: &str) -> Vec<Pin> {
    crate::draft_symbols::definition(kind)
        .unwrap()
        .pins
        .iter()
        .map(|p| Pin::new(&p.name, Point::new(p.x, p.y)))
        .collect()
}
fn pair() -> (Sheet, Point, Point) {
    let doc = BlockSymbol::body("Stage", ["", "OUT", "", "IN"]).unwrap();
    let out = doc.parts()[0].at;
    let input = doc.parts()[1].at;
    (Sheet::holding(doc), input, out)
}

fn mapped(sheet: &Sheet, output: &str) -> Result<Wiring, String> {
    let doc = sheet.document();
    let ports = doc
        .macro_ports()
        .into_iter()
        .map(|(id, _)| id)
        .collect::<Vec<_>>();
    Wiring::bind(doc, &ports, &[&output.to_owned(), &"11".to_owned()], "XM3_")
}

#[test]
fn ports_use_saved_pin_ids_and_inner_nodes_are_private() -> Checked {
    let (mut sheet, input, out) = pair();
    let a = Point::new(50, 20);
    let b = a.moved(12, 0);
    sheet.place_pinned_with_value("R", a, stock("R"), "1k");
    sheet.place_pinned_with_value("R", b, stock("R"), "1k");
    sheet.draw_wire(input, a.moved(-3, 0), WireKind::Wire);
    sheet.draw_wire(a.moved(3, 0), b.moved(-3, 0), WireKind::Wire);
    sheet.draw_wire(out, b.moved(3, 0), WireKind::Wire);
    let inner = mapped(&sheet, "42")?;
    let attached = |p| {
        inner
            .nets
            .iter()
            .find(|n| n.holds(p))
            .map(|n| inner.numbers[&n.number].as_str())
    };
    assert_eq!(attached(a.moved(-3, 0)), Some("11"));
    assert_eq!(attached(a.moved(3, 0)), Some("XM3_N2"));
    assert_eq!(attached(b.moved(3, 0)), Some("42"));
    sheet.place_pinned("GND", out, stock("GND"));
    assert!(mapped(&sheet, "42").is_err_and(|e| e.contains("short node 42")));
    mapped(&sheet, "0")?;
    Ok(())
}

#[test]
fn missing_wires_stubs_buses_and_shorted_ports_are_refused() {
    let (mut sheet, input, out) = pair();
    assert!(mapped(&sheet, "1").is_err_and(|e| e.contains("OUT has no inner wire")));
    sheet.draw_wire(input, out, WireKind::Wire);
    assert!(mapped(&sheet, "1").is_err_and(|e| e.contains("shorted")));
    sheet.undo();
    sheet.draw_wire(input, out, WireKind::Bus);
    assert!(mapped(&sheet, "1").is_err_and(|e| e.contains("bus")));
    sheet.undo();
    sheet.draw_wire(input, input.moved(-2, 0), WireKind::Wire);
    sheet.draw_wire(out, out.moved(2, 0), WireKind::Wire);
    assert!(mapped(&sheet, "1").is_err_and(|e| e.contains("no inner component")));
}

fn native_stage(
    kind: &str,
    fault: ComponentFault,
    initial: Option<&str>,
) -> Result<Document, Box<dyn std::error::Error>> {
    use crate::{
        schematic_file::{StorageStartup, Tsc},
        symbol_library::SymbolLibrary,
    };
    use tiara_format_ports::Export;
    let mut sheet = Sheet::holding(schematic_file::new_document()?);
    let id = schematic_file::place_stock(
        &mut sheet,
        &mut SymbolLibrary::default(),
        kind,
        Point::new(4, 5),
        "0.5",
    )?;
    if initial.is_some() || fault != ComponentFault::Normal {
        let part = sheet.document().parts()[0].clone();
        let startup = initial.map(|value| StorageStartup {
            enabled: true,
            value: value.to_owned(),
        });
        sheet.set_passive_properties(id, part.label, part.value, startup.as_ref(), fault)?;
    }
    for (a, b) in [(2, 4), (9, 11)] {
        sheet.draw_wire(Point::new(a, 5), Point::new(b, 5), WireKind::Wire);
    }
    let mut bytes = Vec::new();
    Tsc.export(sheet.document(), &mut bytes)?;
    Ok(schematic_file::read_macro_source(&bytes)?)
}

fn cards(body: &Document) -> Result<Vec<String>, String> {
    let mut expansion = Expansion::new(9);
    expansion.block(body, &[], &[], &Bindings::default())?;
    expansion.finish(&mut BTreeSet::new())
}

#[test]
fn native_models_require_original_geometry_and_electrical_identity() -> Checked {
    let source = native_stage("R", ComponentFault::Normal, None)?;
    let id = source.parts()[0].id;
    let mut sheet = Sheet::holding(source);
    sheet.set_value(id, "600");
    assert!(cards(sheet.document()).is_err_and(|why| why.contains("R1") && why.contains("value")));
    sheet.undo();
    sheet.select(id, false);
    sheet.rotate_selection(true);
    assert!(cards(sheet.document()).is_err_and(|why| why.contains("geometry")));
    sheet.undo();
    sheet.draw_wire(Point::new(2, 5), Point::new(11, 5), WireKind::Wire);
    assert!(cards(sheet.document()).is_err_and(|why| why.contains("wiring")));
    let mut stale = sheet.document().clone();
    stale.native_macro_archive = None;
    assert!(cards(&stale).is_err_and(|why| why.contains("missing native macro source")));
    Ok(())
}

#[test]
fn native_macro_refuses_saved_faults_startup_and_unknown_excitations() -> Checked {
    for (kind, fault, initial, message) in [
        ("R", ComponentFault::Open, None, "fault"),
        ("L", ComponentFault::Short, None, "fault"),
        ("C", ComponentFault::Normal, Some("0.25"), "startup"),
        ("VG", ComponentFault::Normal, None, "0x0211"),
    ] {
        let doc = native_stage(kind, fault, initial)?;
        let why = cards(&doc).unwrap_err();
        assert!(
            why.contains(message) && why.contains(&doc.parts()[0].label),
            "{why}"
        );
    }
    Ok(())
}

#[test]
fn native_block_devices_keep_terminal_order_and_private_node_names() -> Checked {
    for (kind, designator) in [("R", "R"), ("C", "C"), ("L", "L"), ("VS", "V"), ("IS", "I")] {
        let doc = native_stage(kind, ComponentFault::Normal, None)?;
        let lines = cards(&doc)?;
        let fields: Vec<_> = lines[0].split_whitespace().collect();
        assert!(
            fields[0].starts_with(&format!("{designator}XM9_")),
            "{lines:?}"
        );
        assert_eq!(&fields[1..3], ["XM9_N1", "XM9_N2"], "{kind}");
        if matches!(kind, "VS" | "IS") {
            assert_eq!(&fields[3..], ["DC", "5e-1", "AC", "0"]);
        } else {
            assert_eq!(fields[3], "5e-1");
        }
    }
    Ok(())
}
