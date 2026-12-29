use super::*;
use std::fs;
use tiara_circuit::schematic_document::{Pin, Sheet, WireKind};

const DIVIDER: &str = ".SUBCKT Divider TOP TAP RET OPTIONAL: VSS=0 VMID=VSS PARAMS: high=3k low=1k
R1 TOP TAP {high}
R2 TAP VMID {low}
R3 RET VMID 1k
.ends Divider";

pub fn path(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("tiara-spice-link-{}-{name}", std::process::id()))
}

pub fn place(editor: &mut Editor, file: &Path) -> Result<u32, Box<dyn std::error::Error>> {
    fs::write(file, DIVIDER)?;
    let owner = editor.wizard_context(&editor.interactive_owner())?;
    let draft = editor.start_wizard(owner, Loaded::read(file)?)?;
    let spec = Spec {
        token: draft.token,
        choice: 0,
        member: None,
        name: "Passive".into(),
        embed: false,
        library: None,
        device: None,
        pins: [("Out", 1), ("Minus", 2), ("Plus", 0)]
            .map(|(name, terminal)| PinBinding {
                name: name.into(),
                terminal,
            })
            .to_vec(),
    };
    let saved = file.with_extension("tsm");
    editor.save_wizard(&spec, &saved)?;
    let placed = editor.place_wizard(&spec.token, Point::new(8, 8))?;
    fs::remove_file(saved)?;
    let id = placed.parts[0].id;
    editor.sheet.select(id, false);
    Ok(id.number())
}

#[test]
fn rejected_changes_leave_the_link_and_prior_snapshot_untouched()
-> Result<(), Box<dyn std::error::Error>> {
    let mut editor = Editor::default();
    let file = path("changes.lib");
    let id = place(&mut editor, &file)?;
    let owner = editor.interactive_owner();
    let target = || editor.spice_target(&owner, id);
    let status = editor.snapshot().spice_link.ok_or("missing link")?;
    assert!(!status.resolved && !status.legacy);
    assert!(editor.spice_target("wrong owner", id).is_err());
    let pending = target()?.read(&file)?;
    fs::write(&file, DIVIDER.replace("{high}", "2k"))?;
    assert!(
        editor
            .apply_spice_refresh(pending)
            .is_err_and(|e| e.contains("source changed"))
    );
    let pending = editor.spice_target(&owner, id)?.read(&file)?;
    editor.sheet.clear_selection();
    assert!(editor.apply_spice_refresh(pending).is_err());
    editor
        .sheet
        .select(editor.sheet.document().parts()[0].id, false);
    let pending = editor.spice_target(&owner, id)?.read(&file)?;
    editor.sheet.place("R", Point::new(80, 80));
    assert!(editor.apply_spice_refresh(pending).is_err());
    editor.sheet.undo();
    editor
        .sheet
        .select(editor.sheet.document().parts()[0].id, false);
    let pending = editor.spice_target(&owner, id)?.read(&file)?;
    let updated = editor.apply_spice_refresh(pending)?;
    assert!(updated.spice_link.ok_or("missing updated link")?.resolved);
    let before = editor.sheet.document().clone();
    for changed in [
        DIVIDER.replace("TOP TAP RET", "TOP RET TAP"),
        DIVIDER.replace("low=1k", "low=2k"),
        DIVIDER.replace("VSS=0 VMID=VSS", "VMID=VSS VSS=0"),
        DIVIDER.replace("VSS=0", "VSS=TOP"),
        DIVIDER.replace("OPTIONAL: VSS=0 VMID=VSS ", ""),
        DIVIDER.replace("Divider", "Another"),
        DIVIDER.replace("R1 TOP TAP {high}", "X1 TOP TAP Missing"),
        DIVIDER.replace("{high}", "{unknown}"),
        format!("{DIVIDER}\n{DIVIDER}"),
        format!(".include denied.lib\n{DIVIDER}"),
    ] {
        fs::write(&file, changed)?;
        assert!(editor.spice_target(&owner, id)?.read(&file).is_err());
        assert_eq!(editor.sheet.document(), &before);
    }
    fs::write(&file, [0xff, 0x80])?;
    assert!(editor.spice_target(&owner, id)?.read(&file).is_err());
    editor.sheet.undo();
    assert!(
        !editor
            .snapshot()
            .spice_link
            .ok_or("undo lost link")?
            .resolved
    );
    editor.sheet.redo();
    assert_eq!(editor.sheet.document(), &before);
    fs::remove_file(file)?;
    Ok(())
}

type Checked<T> = Result<T, Box<dyn std::error::Error>>;

fn stock(kind: &str) -> Vec<Pin> {
    tiara_circuit::draft_symbols::definition(kind)
        .unwrap()
        .pins
        .iter()
        .map(|pin| Pin::new(&pin.name, Point::new(pin.x, pin.y)))
        .collect()
}

fn wired_pair(file: &Path) -> Checked<(Editor, [Point; 2])> {
    let mut editor = Editor::default();
    place(&mut editor, file)?;
    let first = editor.sheet.document().parts()[0].id;
    let body = editor
        .sheet
        .document()
        .macro_body(first)
        .ok_or("missing link")?
        .clone();
    editor.place_macro_body(body, Point::new(44, 8))?;
    editor
        .sheet
        .place_pinned_with_value("V", Point::new(0, 3), stock("V"), "12");
    editor
        .sheet
        .place_pinned("GND", Point::new(0, 6), stock("GND"));
    let mut taps = [Point::default(); 2];
    for (index, tap) in taps.iter_mut().enumerate() {
        let pins = editor.sheet.document().parts()[index].clone();
        for (name, at) in pins.pin_places() {
            let other = match name {
                "Plus" => Point::new(0, 0),
                "Minus" => Point::new(0, 6),
                "Out" => {
                    *tap = at;
                    at.moved(0, 2)
                }
                _ => return Err("wrong divider pin".into()),
            };
            editor.sheet.draw_wire(at, other, WireKind::Wire);
        }
    }
    Ok((editor, taps))
}

fn check_pair(editor: &Editor, taps: [Point; 2], resistances: [f64; 2]) -> Checked<()> {
    use tiara_circuit::spice_netlist::{node_at, of};
    let document = editor.sheet.document();
    let deck = of(document, "Linked dividers");
    assert!(deck.wanting.is_empty(), "{:?}", deck.wanting);
    let point = tiara_simulation::dc_solver::operating_point(&deck)?;
    let mut current = 0.;
    for (at, r) in taps.into_iter().zip(resistances) {
        let node = node_at(document, at).ok_or("missing output")?;
        let i = 12. / (r + 1000.);
        current += i;
        let v = point.column(&format!("V({node})")).ok_or("missing tap")?[0];
        assert!(i.mul_add(-1000., v).abs() < 1e-10, "V({node}) = {v}");
    }
    assert!((point.column("I(V1)").ok_or("missing supply")?[0] + current).abs() < 1e-12);
    Ok(())
}

#[test]
fn linked_parameters_follow_the_sheet_and_reject_a_broken_refresh() -> Checked<()> {
    use tiara_circuit::global_parameters::{GlobalParameterRow, GlobalParameters};
    let file = path("global-divider.lib");
    let (mut editor, taps) = wired_pair(&file)?;
    let globals = |value: &str| GlobalParameters {
        rows: vec![GlobalParameterRow::new("Scale", value, true)],
        ..Default::default()
    };
    editor.sheet.set_global_parameters(globals("2"));
    let first = editor.sheet.document().parts()[0].id;
    let second = editor.sheet.document().parts()[1].id;
    let owner = editor.interactive_owner();
    editor.sheet.select(second, false);
    let pending = editor.spice_target(&owner, second.number())?.read(&file)?;
    editor.apply_spice_refresh(pending)?;
    let source = DIVIDER.replace(
        "R1 TOP TAP {high}",
        ".PARAM adjusted={high / Scale}\nR1 TOP TAP {adjusted}",
    );
    fs::write(&file, &source)?;
    editor.sheet.select(first, false);
    let pending = editor.spice_target(&owner, first.number())?.read(&file)?;
    editor.apply_spice_refresh(pending)?;
    check_pair(&editor, taps, [1500., 3000.])?;
    editor.sheet.set_global_parameters(globals("3"));
    check_pair(&editor, taps, [1000., 3000.])?;
    fs::write(&file, source.replace("Scale", "Missing"))?;
    let before = editor.sheet.document().clone();
    assert!(
        editor
            .spice_target(&owner, first.number())?
            .read(&file)
            .is_err()
    );
    fs::remove_file(file)?;
    assert_eq!(editor.sheet.document(), &before);
    let options = SpiceExportOptions {
        transient: false,
        macro_mode: MacroMode::Content,
        ..Default::default()
    };
    let info = editor.open_spice_export()?;
    let prepared = editor.prepare_spice_export(&info.session, options, Path::new(""))?;
    let cir = path("global-export.cir");
    editor.export_spice(&prepared, Some(&cir), &mut Silent)?;
    let text = fs::read_to_string(&cir)?;
    fs::remove_file(cir)?;
    check_exported_pair(&text, [first, second], [1000., 3000.])
}

#[test]
fn refresh_one_instance_then_solve_and_export_after_removing_the_library() -> Checked<()> {
    let file = path("divider.lib");
    let (mut editor, taps) = wired_pair(&file)?;
    let ids = [
        editor.sheet.document().parts()[0].id,
        editor.sheet.document().parts()[1].id,
    ];
    let refresh = |editor: &mut Editor, index: usize| -> Checked<()> {
        let id = ids[index];
        editor.sheet.select(id, false);
        let target = editor.spice_target(&editor.interactive_owner(), id.number())?;
        editor.apply_spice_refresh(target.read(&file)?)?;
        Ok(())
    };
    // A real, matching library at the stored path must not resolve a link.
    assert!(editor.netlist().contains("unresolved"));
    refresh(&mut editor, 0)?;
    assert!(editor.netlist().contains("unresolved"));
    refresh(&mut editor, 1)?;
    check_pair(&editor, taps, [3000., 3000.])?;
    let options = SpiceExportOptions {
        transient: false,
        macro_mode: MacroMode::Content,
        ..Default::default()
    };
    let prepare = |editor: &mut Editor| {
        let info = editor.open_spice_export()?;
        editor.prepare_spice_export(&info.session, options, Path::new(""))
    };
    let stale = prepare(&mut editor)?;
    fs::write(&file, DIVIDER.replace("{high}", "2k"))?;
    check_pair(&editor, taps, [3000., 3000.])?;
    refresh(&mut editor, 0)?;
    let cir = path("exported.cir");
    assert!(
        editor
            .export_spice(&stale, Some(&cir), &mut Silent)
            .is_err()
    );
    assert!(!cir.exists());
    check_pair(&editor, taps, [2000., 3000.])?;
    let draft = path("reopened.tsm");
    editor.save(&draft)?;
    fs::remove_file(file)?;
    let mut fresh = Editor::default();
    fresh.open(&draft)?;
    fs::remove_file(draft)?;
    check_pair(&fresh, taps, [2000., 3000.])?;
    let prepared = prepare(&mut fresh)?;
    fresh.export_spice(&prepared, Some(&cir), &mut Silent)?;
    let text = fs::read_to_string(&cir)?;
    fs::remove_file(cir)?;
    check_exported_pair(&text, ids, [2000., 3000.])
}

fn check_exported_pair(
    text: &str,
    ids: [tiara_circuit::schematic_document::Id; 2],
    expected: [f64; 2],
) -> Checked<()> {
    assert!(!text.contains(".lib") && !text.contains(".include"));
    for (id, r) in ids.into_iter().zip(expected) {
        let prefix = format!("RXM{}_R1 ", id.number());
        let line = text
            .lines()
            .find(|line| line.starts_with(&prefix))
            .ok_or("missing scoped R1")?;
        let value = line
            .split_whitespace()
            .nth(3)
            .ok_or("missing value")?
            .parse::<f64>()?;
        assert!((value - r).abs() < 1e-10);
    }
    Ok(())
}

use crate::editor::SpiceExportOptions;
use tiara_simulation::spice_export::{MacroMode, ProgressReporter};
struct Silent;
impl ProgressReporter for Silent {
    fn show(&mut self, _: &str) {}
    fn close(&mut self) {}
}

fn wire_cascade(sheet: &mut Sheet) -> Checked<Point> {
    let placed = sheet.document().parts()[0].clone();
    let pin = |name: &str| {
        placed
            .pin_places()
            .into_iter()
            .find(|(n, _)| *n == name)
            .map(|(_, p)| p)
            .ok_or("missing pin")
    };
    let input = pin("A")?;
    let output = pin("B")?;
    let hot = input.moved(-10, 0);
    let ground = hot.moved(0, 10);
    let load = output.moved(6, 0);
    let ret = load.moved(6, 0);
    sheet.place_pinned_with_value("V", hot.moved(0, 3), stock("V"), "10");
    sheet.place_pinned_with_value("R", load.moved(3, 0), stock("R"), "1k");
    sheet.place_pinned("GND", ground, stock("GND"));
    let corner = Point::new(ret.x, ground.y);
    for (a, b) in [
        (hot, input),
        (hot.moved(0, 6), ground),
        (output, load),
        (ret, corner),
        (corner, ground),
    ] {
        sheet.draw_wire(a, b, WireKind::Wire);
    }
    Ok(output)
}

const NESTED: &str = ".SUBCKT TOP A B PARAMS: RL=1k
X1 A M DIV PARAMS: RT={RL} RB=3k
X2 M B DIV RT=2k
.SUBCKT DIV IN OUT PARAMS: RT=1k RB=1k
RT IN OUT {RT}
RB OUT 0 {RB}
.ENDS DIV
.ENDS TOP";

#[test]
fn nested_library_survives_refresh_reopen_and_content_export() -> Checked<()> {
    use tiara_circuit::spice_netlist::{node_at, of};
    let mut editor = Editor::default();
    let file = path("nested.lib");
    fs::write(&file, NESTED)?;
    let owner = editor.wizard_context(&editor.interactive_owner())?;
    let draft = editor.start_wizard(owner, Loaded::read(&file)?)?;
    let spec = Spec {
        token: draft.token,
        choice: 0,
        member: None,
        name: "Cascade".into(),
        embed: false,
        library: None,
        device: None,
        pins: [("A", 0), ("B", 1)]
            .map(|(name, terminal)| PinBinding {
                name: name.into(),
                terminal,
            })
            .to_vec(),
    };
    let saved = file.with_extension("tsm");
    editor.save_wizard(&spec, &saved)?;
    let id = editor.place_wizard(&spec.token, Point::new(23, 5))?.parts[0].id;
    fs::remove_file(saved)?;
    let output = wire_cascade(&mut editor.sheet)?;
    editor.sheet.select(id, false);
    let owner = editor.interactive_owner();
    let target = editor.spice_target(&owner, id.number())?;
    editor.apply_spice_refresh(target.read(&file)?)?;
    let before = editor.sheet.document().clone();
    fs::write(&file, NESTED.replace("RT IN OUT {RT}", "Xloop IN OUT TOP"))?;
    let target = editor.spice_target(&owner, id.number())?;
    assert!(target.read(&file).is_err_and(|e| e.contains("Recursive")));
    assert_eq!(&before, editor.sheet.document());
    let saved = path("cascade.tsm");
    editor.save(&saved)?;
    fs::remove_file(file)?;
    let mut fresh = Editor::default();
    fresh.open(&saved)?;
    fs::remove_file(saved)?;
    let graph = fresh.sheet.document();
    let deck = of(graph, "Nested divider");
    assert!(deck.wanting.is_empty(), "{:?}", deck.wanting);
    let point = tiara_simulation::dc_solver::operating_point(&deck)?;
    let mid = deck
        .lines
        .iter()
        .find(|line| line.contains("_X1_RT "))
        .and_then(|line| line.split_whitespace().nth(2))
        .ok_or("missing internal tap")?;
    let out = node_at(graph, output).ok_or("missing output")?;
    // The second shunt and load are in parallel. This loads the first stage.
    let load = 1000.0 * 1000.0 / (1000.0 + 1000.0);
    let branch = 2000.0 + load;
    let shunt = 3000.0 * branch / (3000.0 + branch);
    let tap = 10.0 * shunt / (1000.0 + shunt);
    for (node, want) in [(mid, tap), (&out, tap * load / branch)] {
        let v = point
            .column(&format!("V({node})"))
            .ok_or("missing voltage")?[0];
        assert!((v - want).abs() < 1e-10, "{node}: {v} vs {want}");
    }
    let info = fresh.open_spice_export()?;
    let options = SpiceExportOptions {
        transient: false,
        macro_mode: MacroMode::Content,
        ..Default::default()
    };
    let prepared = fresh.prepare_spice_export(&info.session, options, Path::new(""))?;
    let cir = path("nested.cir");
    fresh.export_spice(&prepared, Some(&cir), &mut Silent)?;
    let text = fs::read_to_string(&cir)?;
    fs::remove_file(cir)?;
    let mut count = 0;
    for line in deck.lines.iter().filter(|line| line.starts_with("RXM")) {
        assert!(text.lines().any(|actual| actual == line), "{text}");
        count += 1;
    }
    assert_eq!(count, 4);
    assert!(!text.contains(".lib") && !text.contains(".include"));
    Ok(())
}
