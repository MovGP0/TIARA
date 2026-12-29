//! Repeat and nest the editable, four-sided symbols used by the desktop wizard.
use tiara_circuit::{
    macro_interface::{Interface, PinBinding, Source},
    schematic_document::{Document, Pin, Point, Sheet, WireKind, block::BlockSymbol},
    spice_netlist::{node_at, of, placed_macro_cards},
    symbol_library::SymbolLibrary,
};
use tiara_simulation::{
    dc_solver::operating_point,
    spice_export::{
        MacroMode, NetlistBackend, SpiceTarget, StockCircuitExporter, StockExportAnalyses,
    },
};

type Checked<T> = Result<T, Box<dyn std::error::Error>>;

fn stock(kind: &str) -> Checked<Vec<Pin>> {
    Ok(tiara_circuit::draft_symbols::definition(kind)
        .ok_or("unknown stock component")?
        .pins
        .iter()
        .map(|p| Pin::new(&p.name, Point::new(p.x, p.y)))
        .collect())
}

fn wire(sheet: &mut Sheet, a: Point, b: Point) {
    if a != b {
        sheet.draw_wire(a, b, WireKind::Wire);
    }
}

fn divider() -> Checked<Document> {
    let mut sheet = Sheet::holding(BlockSymbol::body("Divider", ["", "OUT", "REF", "IN"])?);
    let at = |i: usize| sheet.document().parts()[i].at;
    let (a, b, g) = (at(2), at(0), at(1));
    let r1 = Point::new(g.x, a.y);
    let r2 = Point::new(g.x, g.y - 3);
    sheet.place_pinned_with_value("R", r1, stock("R")?, "1k");
    sheet.place_pinned_with_value("R", r2, stock("R")?, "1k");
    wire(&mut sheet, a, r1.moved(-3, 0));
    wire(&mut sheet, r1.moved(3, 0), b);
    wire(&mut sheet, r1.moved(3, 0), r2.moved(3, 0));
    let corner = Point::new(r2.x - 3, g.y);
    wire(&mut sheet, r2.moved(-3, 0), corner);
    wire(&mut sheet, corner, g);
    Ok(sheet.project_document())
}

fn place(sheet: &mut Sheet, body: Document, at: Point) -> Checked<Vec<Point>> {
    let interface = body.macro_interface().ok_or("missing interface")?;
    let drawing = SymbolLibrary::default()
        .drawing_of(&interface.symbol())
        .ok_or("missing drawing")?;
    let id = sheet.place_macro(body, drawing.pins, at)?;
    let part = sheet
        .document()
        .parts()
        .iter()
        .find(|p| p.id == id)
        .ok_or("missing placement")?;
    Ok(part.pin_places().into_iter().map(|(_, at)| at).collect())
}

fn cascade(body: &Document) -> Checked<(Sheet, [Point; 2])> {
    let mut sheet = Sheet::default();
    let first = place(&mut sheet, body.clone(), Point::new(20, 5))?;
    let second = place(&mut sheet, body.clone(), Point::new(56, 5))?;
    let hot = first[2].moved(-10, 0);
    let ground = Point::new(hot.x, first[1].y + 5);
    sheet.place_pinned_with_value("V", hot.moved(0, 3), stock("V")?, "10");
    sheet.place_pinned("GND", ground, stock("GND")?);
    wire(&mut sheet, hot, first[2]);
    wire(&mut sheet, first[0], second[2]);
    wire(&mut sheet, second[0], second[0].moved(6, 0));
    wire(&mut sheet, hot.moved(0, 6), ground);
    let mut previous = ground;
    for pin in [first[1], second[1]] {
        let corner = Point::new(pin.x, ground.y);
        wire(&mut sheet, pin, corner);
        wire(&mut sheet, previous, corner);
        previous = corner;
    }
    Ok((sheet, [first[0], second[0]]))
}

fn verify(sheet: &Sheet, points: &[(Point, f64)]) -> Checked<Vec<String>> {
    let doc = sheet.document();
    let deck = of(doc, "Blocks");
    assert!(deck.wanting.is_empty(), "{:?}", deck.wanting);
    let point = operating_point(&deck)?;
    for &(at, want) in points {
        let node = node_at(doc, at).ok_or("missing node")?;
        let got = point
            .column(&format!("V({node})"))
            .ok_or("missing voltage")?[0];
        assert!(
            (got - want).abs() < 1e-10,
            "V({node}) = {got}, expected {want}"
        );
    }
    Ok(deck.lines)
}

#[test]
fn loaded_dividers_remain_distinct_on_all_export_targets() -> Checked<()> {
    verify_cascade(&divider()?)
}

fn verify_cascade(body: &Document) -> Checked<()> {
    let (sheet, [mid, out]) = cascade(body)?;
    let shunt = 1000. * 2000. / (1000. + 2000.);
    let tap = 10. * shunt / (1000. + shunt);
    let lines = verify(&sheet, &[(mid, tap), (out, tap * 0.5)])?;
    assert_eq!(lines.len(), 5);
    let macros = placed_macro_cards(sheet.document())?;
    assert_eq!(macros, lines[1..]);
    assert_ne!(
        macros[0].split_whitespace().next(),
        macros[2].split_whitespace().next()
    );
    for target in SpiceTarget::ALL {
        let generated = StockCircuitExporter.generate(
            target,
            MacroMode::Content,
            sheet.document(),
            &StockExportAnalyses::default(),
            &"Divider".into(),
        )?;
        assert_eq!(generated.statements.len(), 5);
        for (export, original) in generated.statements.iter().zip(&lines) {
            assert!(
                export
                    .split_whitespace()
                    .take(3)
                    .eq(original.split_whitespace().take(3)),
                "{target}: {export} vs {original}"
            );
        }
    }
    Ok(())
}

// Wrap a generated block in a sheet whose external Macro Pins have
// different declaration and visual orders. Each actual pin is called P.
fn schematic_divider(pin_count: usize, fault: &str) -> Checked<Document> {
    use tiara_circuit::{component_registry::Identity, device_catalogue::Symbol};

    let mut sheet = Sheet::default();
    let inside = place(&mut sheet, divider()?, Point::new(30, 30))?;
    let names = ["IN", "OUT", "REF"];
    let mut ports = Vec::new();
    let points = [
        inside[2].moved(-8, 0),
        inside[0].moved(8, 0),
        inside[1].moved(0, 8),
    ];
    for (i, label) in names.iter().enumerate() {
        let id = sheet.place_registry(
            Identity {
                id: "id_component_macro_pin".into(),
                name: "Macro Pin".into(),
                code: 58,
                handler: "TMacroPin".into(),
                library: "AnaComps.dll".into(),
                symbol: Symbol::Default("58".into()),
                designator: "Pin".into(),
            },
            points[i],
            (0..if i == 0 { pin_count } else { 1 })
                .map(|_| Pin::new("P", Point::new(0, 0)))
                .collect(),
        );
        assert!(sheet.set_properties(id, (*label).into(), String::new()));
        ports.push(id);
    }
    let pins = [1, 2, 0]
        .into_iter()
        .enumerate()
        .map(|(i, terminal)| {
            match (terminal, fault) {
                (0, "missing") => (),
                (0, "stub") => wire(&mut sheet, points[0], points[0].moved(2, 0)),
                _ => wire(&mut sheet, points[terminal], inside[i]),
            }
            PinBinding {
                name: names[terminal].into(),
                terminal,
            }
        })
        .collect();
    if fault == "short" {
        wire(&mut sheet, points[0], points[1]);
    }
    Ok(sheet.project_document().with_macro_interface(Interface {
        name: "Wrapped".into(),
        source: Source::Schematic { ports },
        terminals: names.map(str::to_owned).to_vec(),
        pins,
        library: None,
        device: None,
        layout: Some([0, 1, 1, 1]),
    })?)
}

#[test]
fn schematic_ports_bind_nested_dividers_in_terminal_order_for_dc_and_export() -> Checked<()> {
    verify_cascade(&schematic_divider(1, "")?)?;
    // The active sheet can also be the inside of a block.
    let body = divider()?;
    let mut interface = body.macro_interface().ok_or("missing interface")?.clone();
    interface.source = Source::Schematic {
        ports: body.macro_ports().into_iter().map(|(id, _)| id).collect(),
    };
    interface.layout = Some([0, 1, 1, 1]);
    verify_cascade(&body.with_macro_interface(interface)?)
}

#[test]
fn malformed_schematic_ports_are_named_before_export() -> Checked<()> {
    for (count, fault, message) in [
        (0, "", "IN needs exactly one electrical pin"),
        (2, "", "IN needs exactly one electrical pin"),
        (1, "missing", "IN has no inner wire"),
        (1, "stub", "IN has no inner component"),
        (1, "short", "IN and OUT are shorted"),
    ] {
        let (sheet, _) = cascade(&schematic_divider(count, fault)?)?;
        let why = placed_macro_cards(sheet.document())
            .err()
            .ok_or("accepted a faulty port")?;
        assert!(why.contains(message), "{why}");
    }
    Ok(())
}

#[test]
fn local_and_parent_parameters_remain_independent() -> Checked<()> {
    use tiara_circuit::global_parameters::{GlobalParameterRow, GlobalParameters};
    let params = |name, value| GlobalParameters {
        rows: vec![GlobalParameterRow::new(name, value, true)],
        objects: vec![],
    };
    let mut body = Sheet::holding(divider()?);
    body.set_value(body.document().parts()[3].id, "Upper");
    body.set_global_parameters(params("Upper", "BASE*2"));
    let (mut sheet, [mid, out]) = cascade(body.document())?;
    sheet.set_global_parameters(params("BASE", "1k"));
    let shunt = 1000. * 3000. / (1000. + 3000.);
    let tap = 10. * shunt / (2000. + shunt);
    verify(&sheet, &[(mid, tap), (out, tap / 3.)])?;
    sheet.set_global_parameters(params("upper", "100"));
    assert!(placed_macro_cards(sheet.document()).is_err_and(|e| e.contains("conflicts")));
    Ok(())
}

#[test]
fn failed_child_does_not_publish_any_of_its_devices() -> Checked<()> {
    for bad in ["-3", "missing", "1k\nR2 a b 10", "0"] {
        let mut body = Sheet::holding(divider()?);
        body.set_value(body.document().parts()[4].id, bad);
        let (sheet, _) = cascade(body.document())?;
        let deck = of(sheet.document(), "Rejected");
        assert_eq!(deck.lines.len(), 1);
        assert!(
            deck.wanting.iter().all(|e| e.contains("R2")),
            "{:?}",
            deck.wanting
        );
        assert!(operating_point(&deck).is_err());
        assert!(StockCircuitExporter.validate(sheet.document()).is_err());
    }
    Ok(())
}

#[test]
fn nested_spice_and_ground_inside_an_editable_block() -> Checked<()> {
    let child = Document::default().with_macro_interface(Interface {
        name: "Load".into(),
        source: Source::Spice {
            model: "Load".into(),
            library: "unused.lib".into(),
            defaults: String::new(),
            link: None,
            embedded: Some(
                ".subckt Load A B\nX1 A B Inner\n.subckt Inner P Q\nR1 P Q 1k\n.ends\n.ends".into(),
            ),
        },
        terminals: vec!["A".into(), "B".into()],
        pins: [("A", 0), ("B", 1)]
            .map(|(name, terminal)| PinBinding {
                name: name.into(),
                terminal,
            })
            .to_vec(),
        library: None,
        device: None,
        layout: None,
    })?;
    let mut inner = Sheet::holding(BlockSymbol::body("Source", ["", "OUT", "", ""])?);
    let out = inner.document().parts()[0].at;
    let load = place(&mut inner, child, Point::new(32, 20))?;
    let top = Point::new(10, 20);
    let g = top.moved(0, 6);
    inner.place_pinned_with_value("V", top.moved(0, 3), stock("V")?, "8");
    inner.place_pinned("GND", g, stock("GND")?);
    wire(&mut inner, top, load[0]);
    wire(&mut inner, load[1], out);
    let r = Point::new(30, 40);
    inner.place_pinned_with_value("R", r, stock("R")?, "1k");
    wire(&mut inner, r.moved(-3, 0), out);
    wire(&mut inner, r.moved(3, 0), g);
    let mut sheet = Sheet::default();
    let pin = place(&mut sheet, inner.project_document(), Point::new(0, 0))?[0];
    wire(&mut sheet, pin, pin.moved(6, 0));
    let lines = verify(&sheet, &[(pin, 8. * 1000. / (1000. + 1000.))])?;
    assert_eq!(lines.len(), 3);
    let export = StockCircuitExporter.generate(
        SpiceTarget::Tina,
        MacroMode::Content,
        sheet.document(),
        &StockExportAnalyses::default(),
        &"Inner".into(),
    )?;
    assert_eq!(lines, export.statements);
    Ok(())
}

fn source_block(kind: &str, value: &str) -> Checked<Sheet> {
    let mut body = Sheet::holding(BlockSymbol::body("Bias", ["", "OUT", "", ""])?);
    let out = body.document().parts()[0].at;
    let at = Point::new(31, 24);
    let mut pins = stock(kind)?;
    // A file can store contacts out of order. Polarity follows stock pin identity.
    pins.reverse();
    body.place_pinned_with_value(kind, at, pins, value);
    let g = at.moved(0, 3);
    body.place_pinned("GND", g, stock("GND")?);
    wire(&mut body, out, at.moved(0, -3));
    wire(&mut body, g, g.moved(3, 0));
    let mut sheet = Sheet::default();
    let pin = place(&mut sheet, body.project_document(), Point::new(0, 0))?[0];
    let load = pin.moved(9, 0);
    sheet.place_pinned_with_value("R", load, stock("R")?, "1k");
    let ret = load.moved(9, 0);
    sheet.place_pinned("GND", ret, stock("GND")?);
    wire(&mut sheet, load.moved(-3, 0), pin);
    wire(&mut sheet, load.moved(3, 0), ret);
    Ok(sheet)
}

#[test]
fn stock_polarity_follows_identity_and_export_keeps_source_guards() -> Checked<()> {
    for (kind, value, want) in [("I", "2m", 0.002 * 1000.), ("V", "3", 3.)] {
        let sheet = source_block(kind, value)?;
        let at = sheet.document().parts()[0].pin_places()[0].1;
        verify(&sheet, &[(at, want)])?;
        let convert = |target| {
            StockCircuitExporter.generate(
                target,
                MacroMode::Content,
                sheet.document(),
                &StockExportAnalyses::default(),
                &"Source".into(),
            )
        };
        convert(SpiceTarget::Tina)?;
        if kind == "I" {
            assert!(convert(SpiceTarget::Simplis).is_err());
        }
    }
    let unsupported = source_block("V", "5 AC 1")?;
    assert!(
        StockCircuitExporter
            .validate(unsupported.document())
            .is_err()
    );
    Ok(())
}
