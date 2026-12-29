use super::{TempMacro, TestResult, edges, fixture_editor, lane, timing};
use std::path::Path;
use tiara_circuit::{
    macro_interface::{Interface, PinBinding, Source},
    schematic_document::{Document, Pin, Point, Rotation, Sheet, WireKind},
};
use tiara_core::macro_file::{self, Macro};

fn contact(doc: &Document, name: &str) -> Point {
    doc.parts()
        .iter()
        .find(|p| p.label == name)
        .unwrap()
        .pin_places()[0]
        .1
}

fn board() -> Document {
    let mut editor = fixture_editor();
    editor
        .open(&Path::new(env!("TIARA_TEST_FIXTURES")).join("digital/board-adder.tsc"))
        .unwrap();
    editor.sheet.project_document()
}

fn terminal(sheet: &mut Sheet, at: Point, label: &str) {
    sheet.place_with_pins(
        "BlockPin",
        at,
        Rotation::None,
        false,
        label,
        vec![Pin::new(label, Point::new(0, 0))],
    );
}

fn pins() -> Vec<Pin> {
    // Deliberately swap the visible order relative to the source terminals.
    vec![
        Pin::new("Q", Point::new(10, 0)),
        Pin::new("D", Point::new(0, 0)),
    ]
}

fn declare(sheet: &Sheet) -> Document {
    let ports = sheet
        .document()
        .macro_ports()
        .iter()
        .map(|(id, _)| *id)
        .collect();
    sheet
        .project_document()
        .with_macro_interface(Interface {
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
        })
        .unwrap()
}

fn stage() -> Document {
    let original = board();
    let mut sheet = Sheet::holding(original.clone());
    let a = original
        .parts()
        .iter()
        .find(|part| part.label == "A")
        .unwrap()
        .id;
    sheet.select(a, true);
    sheet.delete_selection();
    terminal(&mut sheet, contact(&original, "SW0"), "In");
    terminal(&mut sheet, contact(&original, "LED0"), "Out");
    declare(&sheet)
}

fn wrapper(child: Document) -> Document {
    let mut sheet = Sheet::default();
    sheet
        .place_macro(child, pins(), Point::new(10, 10))
        .unwrap();
    sheet.draw_wire(Point::new(5, 10), Point::new(10, 10), WireKind::Wire);
    sheet.draw_wire(Point::new(20, 10), Point::new(25, 10), WireKind::Wire);
    terminal(&mut sheet, Point::new(5, 10), "In");
    terminal(&mut sheet, Point::new(25, 10), "Out");
    declare(&sheet)
}

#[test]
fn nested_macro_instances_share_only_the_external_stimulus_and_replay_from_tsm() -> TestResult {
    let mut sheet = Sheet::holding(board());
    let input = contact(sheet.document(), "SW0");
    let child = wrapper(stage());
    for (i, y) in [240, 260].into_iter().enumerate() {
        let at = Point::new(300, y);
        sheet.place_macro(child.clone(), pins(), at)?;
        sheet.draw_wire(input, at, WireKind::Wire);
        sheet.draw_wire(Point::new(310, y), Point::new(315, y), WireKind::Wire);
        sheet.place_with_pins(
            "Output",
            Point::new(315, y),
            Rotation::None,
            false,
            format!("Result{i}"),
            vec![Pin::new("1", Point::new(0, 0))],
        );
    }
    let file = TempMacro::new("two-instances");
    let model = Macro {
        circuit: sheet.project_document(),
        ..Macro::default()
    };
    macro_file::write(&file.0, &model)?;
    let reloaded = macro_file::read(&file.0)?;
    for document in [&model.circuit, &reloaded.circuit] {
        let baseline = timing::analyze(document, &|_| None, 1e-6, false)?;
        let shared = *baseline
            .inputs
            .iter()
            .find(|(_, s)| s.as_str() == "A")
            .ok_or("root")?
            .0;
        let inside: Vec<_> = baseline
            .inputs
            .iter()
            .filter(|(_, name)| name.ends_with("/B"))
            .collect();
        assert_eq!(inside.len(), 2);
        assert_ne!(inside[0].0, inside[1].0);
        assert_ne!(inside[0].1, inside[1].1);
        let changes = timing::Waveforms::from([
            (shared, edges(&[(0, false), (200_000, true)])),
            (*inside[0].0, edges(&[(0, false), (100_000, true)])),
        ]);
        let plot = timing::analyze_with_inputs(document, &|_| None, 1e-6, false, &changes)?;
        let stepped = timing::step_sequence(document, &|_| None, &changes, 0)?;
        for result in [&plot, &stepped] {
            assert_eq!(
                lane(result, "Result0")?,
                edges(&[(0, false), (130_000, true), (222_000, false)])
            );
            assert_eq!(
                lane(result, "Result1")?,
                edges(&[(0, false), (230_000, true)])
            );
        }
    }
    let mut editor = fixture_editor();
    editor.open(&file.0)?;
    let nodes = editor.digital_steps(
        &crate::ComponentLibrary::at(None),
        &editor.interactive_owner(),
        &timing::Waveforms::new(),
    )?;
    assert_eq!(
        nodes
            .iter()
            .filter(|node| node.input && node.at.is_none())
            .count(),
        2
    );
    Ok(())
}

#[test]
fn excess_macro_depth_is_rejected_before_timing() {
    let mut body = stage();
    for _ in 0..33 {
        body = wrapper(body);
    }
    let error = timing::analyze(&body, &|_| None, 1e-6, false).unwrap_err();
    assert!(error.contains("hierarchy limit"), "{error}");
}
