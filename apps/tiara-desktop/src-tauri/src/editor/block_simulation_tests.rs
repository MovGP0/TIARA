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
fn current_sheet_macro_reorders_saved_ports_before_solving() -> Checked<()> {
    use crate::editor::macro_wizard::{SavedMacro, Spec, linked_tests::path};
    use tiara_circuit::macro_interface::PinBinding;

    let mut source = Editor::default();
    insert_block(&mut source, true, Point::new(0, 0))?;
    wire_leaf(&mut source.sheet)?;
    let draft = source.current_macro_source(&source.interactive_owner())?;
    let spec = Spec {
        token: draft.token,
        choice: 0,
        member: None,
        name: "Divider".into(),
        embed: true,
        library: None,
        device: None,
        pins: [("Y", 1), ("G", 0), ("A", 2)]
            .map(|(name, terminal)| PinBinding {
                name: name.into(),
                terminal,
            })
            .to_vec(),
    };
    let file = path("wizard-divider.tsm");
    source.save_wizard(&spec, &file)?;
    let mut host = Editor::default();
    let context = host.wizard_context(&host.interactive_owner())?;
    let pending = host.start_insert_macro(context, SavedMacro::read(&file)?)?;
    host.place_wizard(&pending.token, Point::new(20, 5))?;
    fs::remove_file(file)?;
    let output = drive_divider(&mut host)?;
    check_divider(&host, output, 1000.)
}

fn drive_divider(host: &mut Editor) -> Checked<Point> {
    let pins = host.sheet.document().parts()[0].joins();
    let (output, reference, input) = (pins[0], pins[1], pins[2]);
    let positive = input.moved(10, 0);
    let ground = positive.moved(0, 6);
    host.sheet
        .place_pinned_with_value("V", positive.moved(0, 3), stock("V")?, "10");
    host.sheet.place_pinned("GND", ground, stock("GND")?);
    wire(&mut host.sheet, input, positive);
    let corner = Point::new(reference.x, ground.y);
    wire(&mut host.sheet, reference, corner);
    wire(&mut host.sheet, corner, ground);
    wire(&mut host.sheet, output, output.moved(-5, 0));
    Ok(output)
}

fn check_divider(host: &Editor, output: Point, upper: f64) -> Checked<()> {
    let graph = host.sheet.document();
    let deck = of(graph, "Saved schematic");
    assert!(deck.wanting.is_empty(), "{:?}", deck.wanting);
    let node = node_at(graph, output).ok_or("missing output")?;
    let solution = operating_point(&deck)?;
    let actual = solution
        .column(&format!("V({node})"))
        .ok_or("missing voltage")?[0];
    let expected = 10. * 1000. / (upper + 1000.);
    assert!((actual - expected).abs() < 1e-10);
    Ok(())
}

#[test]
fn downloaded_divider_keeps_only_the_selected_file_and_solves_after_reopening() -> Checked<()> {
    use crate::editor::macro_wizard::{Loaded, SavedMacro, Spec, linked_tests::path};
    use tiara_circuit::macro_interface::PinBinding;
    use tiara_zip::{File, Package};

    let text = b".subckt Unused X Y\nR3 X Y 1k\n.ends\n.subckt Divider TOP TAP RET params: high=3k\nR1 TOP TAP {high}\nR2 TAP RET 1k\n.ends Divider";
    let zip = Package::pack(
        &[
            File {
                path: "other/part.lib".into(),
                contents: b"unrelated data".to_vec(),
            },
            File {
                path: "analog/part.lib".into(),
                contents: text.to_vec(),
            },
        ],
        b"",
    )?;
    let mut source = Editor::default();
    let loaded = Loaded::downloaded("kit.zip".into(), zip.encode())?;
    let context = source.wizard_context(&source.interactive_owner())?;
    let bundle = source.start_wizard(context, loaded)?;
    let member = source.select_macro_member(&bundle.token, 1)?;
    assert_eq!(member.choices[1].name, "Divider");
    let spec = Spec {
        token: member.token,
        choice: 1,
        member: Some(1),
        name: "Divider".into(),
        embed: true,
        device: None,
        library: None,
        pins: [("Y", 1), ("G", 2), ("A", 0)]
            .map(|(name, terminal)| PinBinding {
                name: name.into(),
                terminal,
            })
            .to_vec(),
    };
    let file = path("downloaded-divider.tsm");
    source.save_wizard(&spec, &file)?;
    assert!(!fs::read_to_string(&file)?.contains("unrelated data"));
    let mut host = Editor::default();
    let context = host.wizard_context(&host.interactive_owner())?;
    let pending = host.start_insert_macro(context, SavedMacro::read(&file)?)?;
    host.place_wizard(&pending.token, Point::new(20, 5))?;
    fs::remove_file(&file)?;
    let id = host.sheet.document().parts()[0].id;
    let output = drive_divider(&mut host)?;
    check_divider(&host, output, 3000.)?;
    host.sheet.select(id, false);
    let draft =
        serde_json::to_value(host.begin_macro_properties(&host.interactive_owner(), id.number())?)?;
    assert_eq!(draft["storage"], "embedded");
    let edit = serde_json::from_value(serde_json::json!({
        "token":draft["token"],"name":draft["name"],"label":"U","parameters":"high=1k","embed":false
    }))?;
    host.commit_macro_properties(&edit)?;
    host.save(&file)?;
    let mut reopened = Editor::default();
    reopened.open(&file)?;
    fs::remove_file(file)?;
    check_divider(&reopened, output, 1000.)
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
