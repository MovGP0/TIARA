use super::*;
use crate::editor::SpiceExportOptions;
use std::fs;
use tiara_circuit::{
    schematic_document::{Pin, Point, WireKind},
    spice_netlist::{node_at, of},
};
use tiara_simulation::{
    dc_solver::operating_point,
    spice_export::{MacroMode, ProgressReporter},
};

type Checked<T> = Result<T, Box<dyn std::error::Error>>;

fn stock(kind: &str) -> Checked<Vec<Pin>> {
    Ok(tiara_circuit::draft_symbols::definition(kind)
        .ok_or("unknown stock symbol")?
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

fn wire_leaf(sheet: &mut Sheet) -> Checked<()> {
    let ports = sheet.document().parts();
    let (g, b, a) = (ports[0].at, ports[1].at, ports[2].at);
    let r1 = Point::new(g.x, a.y);
    let r2 = Point::new(g.x, g.y + 3);
    sheet.place_pinned_with_value("R", r1, stock("R")?, "1k");
    sheet.place_pinned_with_value("R", r2, stock("R")?, "1k");
    wire(sheet, a, r1.moved(-3, 0));
    wire(sheet, r1.moved(3, 0), b);
    wire(sheet, r1.moved(3, 0), r2.moved(3, 0));
    let corner = Point::new(r2.x - 3, g.y);
    wire(sheet, r2.moved(-3, 0), corner);
    wire(sheet, corner, g);
    Ok(())
}

fn wire_wrapper(sheet: &mut Sheet) -> Checked<()> {
    let parts = sheet.document().parts();
    let (b, g, a) = (parts[0].at, parts[1].at, parts[2].at);
    let pins = parts[3].pin_places();
    let (ret, out, input) = (pins[0].1, pins[1].1, pins[2].1);
    let r = Point::new(input.x - 7, input.y);
    sheet.place_pinned_with_value("R", r, stock("R")?, "1k");
    let left = Point::new(a.x, input.y);
    let right = Point::new(out.x, b.y);
    let mid = Point::new(ret.x, g.y);
    for (from, to) in [
        (a, left),
        (left, r.moved(-3, 0)),
        (r.moved(3, 0), input),
        (out, right),
        (right, b),
        (g, mid),
        (mid, ret),
    ] {
        wire(sheet, from, to);
    }
    Ok(())
}

fn wire_root(sheet: &mut Sheet) -> Checked<Point> {
    let pins = sheet.document().parts()[0].pin_places();
    let (b, g, a) = (pins[0].1, pins[1].1, pins[2].1);
    let hot = a.moved(-10, 0);
    let ground = Point::new(hot.x, g.y + 5);
    let corner = Point::new(g.x, ground.y);
    sheet.place_pinned_with_value("V", hot.moved(0, 3), stock("V")?, "10");
    sheet.place_pinned("GND", ground, stock("GND")?);
    for (p, q) in [
        (hot, a),
        (hot.moved(0, 6), ground),
        (ground, corner),
        (corner, g),
        (b, b.moved(6, 0)),
    ] {
        wire(sheet, p, q);
    }
    Ok(b)
}

fn insert_block(editor: &mut Editor, leaf: bool, at: Point) -> Checked<()> {
    let draft = editor.begin_block(&editor.interactive_owner())?;
    let spec = BlockSpec {
        name: if leaf { "Divider" } else { "Series divider" }.into(),
        top: if leaf { "REF" } else { "" }.into(),
        right: "OUT".into(),
        bottom: if leaf { "" } else { "REF" }.into(),
        left: "IN".into(),
    };
    editor.block_preview(&draft.token, &spec, true)?;
    editor.place_wizard(&draft.token, at)?;
    editor.enter_macro_scope()?;
    Ok(())
}

struct Silent;
impl ProgressReporter for Silent {
    fn show(&mut self, _: &str) {}
    fn close(&mut self) {}
}

#[test]
fn edit_two_levels_save_reopen_solve_and_export() -> Checked<()> {
    let mut editor = Editor::default();
    insert_block(&mut editor, false, Point::new(20, 5))?;
    insert_block(&mut editor, true, Point::new(14, 22))?;
    wire_leaf(&mut editor.sheet)?;
    editor.leave_macro_scope()?;
    wire_wrapper(&mut editor.sheet)?;
    editor.leave_macro_scope()?;
    let output = wire_root(&mut editor.sheet)?;
    let saved =
        std::env::temp_dir().join(format!("tiara-nested-blocks-{}.tsm", std::process::id()));
    editor.save(&saved)?;
    let mut fresh = Editor::default();
    fresh.open(&saved)?;
    fs::remove_file(&saved)?;
    let graph = fresh.sheet.document();
    let deck = of(graph, "Nested blocks");
    assert!(deck.wanting.is_empty(), "{:?}", deck.wanting);
    let output_node = node_at(graph, output).ok_or("missing output")?;
    let internal = deck
        .lines
        .iter()
        .find(|line| line.starts_with("RXM") && !line.contains("_X"))
        .and_then(|line| line.split_whitespace().nth(2))
        .ok_or("missing internal tap")?;
    let solution = operating_point(&deck)?;
    let current = 10. / (1000. + 1000. + 1000.);
    for (node, r) in [(internal, 2000.), (&output_node, 1000.)] {
        let v = solution
            .column(&format!("V({node})"))
            .ok_or("missing voltage")?[0];
        assert!(f64::mul_add(current, -r, v).abs() < 1e-10, "{node}: {v}");
    }
    let info = fresh.open_spice_export()?;
    let options = SpiceExportOptions {
        transient: false,
        macro_mode: MacroMode::Content,
        ..Default::default()
    };
    let cir = saved.with_extension("cir");
    let prepared = fresh.prepare_spice_export(&info.session, options, std::path::Path::new(""))?;
    fresh.export_spice(&prepared, Some(&cir), &mut Silent)?;
    let text = fs::read_to_string(&cir)?;
    fs::remove_file(cir)?;
    assert_eq!(deck.lines.len(), 4);
    for line in &deck.lines {
        assert!(text.lines().any(|actual| actual == line), "{text}");
    }
    Ok(())
}
