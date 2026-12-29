//! Exercise the public wizard request, macro storage, insertion into a second
//! document and the same timing diagram path used by the desktop command.
use super::{
    ComponentLibrary, Editor, High, Low, Pin, Point, PulseLevel, Traces, Transition, connect,
    diagram,
};
use crate::editor::macro_wizard::{Loaded, SavedMacro};
use serde_json::json;
use std::{collections::BTreeMap, fs, path::Path};
use tiara_circuit::{
    macro_interface::PinBinding,
    schematic_document::{DigitalBinding, DigitalModel, Document, Sheet},
    schematic_file::digital::{Device, PulseSequence, SINGLE_PULSE},
};

#[path = "digital_counter_tests.rs"]
mod counter;

type Checked<T = ()> = Result<T, Box<dyn std::error::Error>>;
const CAPTURE: &str = include_str!("../../../examples/vhdl/Capture.vhd");
const SHIFT: &str = include_str!("../../../examples/verilog/Shift.v");

fn save_macro(
    path: &Path,
    code: &str,
    ports: &[&str],
    input_count: usize,
    bindings: &[PinBinding],
) -> Checked {
    fs::write(path, code)?;
    let mut wizard = Editor::default();
    let context = wizard.wizard_context(&wizard.interactive_owner())?;
    let draft = serde_json::to_value(wizard.start_wizard(context, Loaded::read(path)?)?)?;
    assert_eq!(draft["choices"][0]["terminals"], json!(ports));
    let inputs = if path
        .extension()
        .is_some_and(|ext| ext == "v" || ext == "sv")
    {
        "verilogInputs"
    } else {
        "vhdlInputs"
    };
    let directions = (0..ports.len())
        .map(|i| i < input_count)
        .collect::<Vec<_>>();
    assert_eq!(draft[inputs], json!(directions));
    let spec = serde_json::from_value(json!({
        "token": draft["token"], "choice": 0, "name": draft["choices"][0]["name"],
        "embed": true, "device": null, "pins": bindings,
    }))?;
    let preview = wizard.wizard_preview(&spec)?;
    let saved = wizard.save_wizard(&spec, &path.with_extension("tsm"))?;
    assert_eq!(saved.part.pins, preview.part.pins);
    fs::remove_file(path)?;
    Ok(())
}

fn place_macro(editor: &mut Editor, saved: &Path, at: Point) -> Checked {
    let context = editor.wizard_context(&editor.interactive_owner())?;
    let placement =
        serde_json::to_value(editor.start_insert_macro(context, SavedMacro::read(saved)?)?)?;
    editor.place_wizard(placement["token"].as_str().ok_or("missing token")?, at)?;
    Ok(())
}

fn drive(name: &str) -> Checked<Vec<(f64, PulseLevel)>> {
    // Both data inputs change after capture and before the falling edge.
    // Assert reset again with the clock high, away from either edge.
    Ok(match name {
        "Clock" => vec![(0., Low), (10e-9, High), (16e-9, Low), (20e-9, High)],
        "Reset" => vec![(0., High), (3e-9, Low), (24e-9, High)],
        "DataA" => vec![(0., High), (14e-9, Low)],
        "DataB" => vec![(0., Low), (14e-9, High)],
        _ => return Err(format!("Unexpected source {name}").into()),
    })
}

fn wire_bench(
    editor: &mut Editor,
    prefixes: &[&str],
    outputs: &[&str],
    stimulus: impl Fn(&str) -> Checked<Vec<(f64, PulseLevel)>>,
) -> Checked {
    let mut pins = Vec::new();
    for (part, prefix) in editor.sheet.document().parts().iter().zip(prefixes) {
        for (name, pin) in part.pin_places() {
            pins.push((format!("{prefix}{name}"), name.to_owned(), pin));
        }
    }
    let mut bindings = BTreeMap::new();
    let mut classes = Vec::new();
    for (label, name, pin) in pins {
        let output = outputs.contains(&name.as_str());
        let at = Point::new(pin.x + if output { 8 } else { -8 }, pin.y);
        let id = editor.sheet.place_pinned(
            if output { "Output" } else { "PSG" },
            at,
            vec![Pin::new("1", Point::default())],
        );
        assert!(editor.sheet.rename(id, label));
        connect(editor, pin, at);
        if !output {
            let pulse = PulseSequence {
                rows: stimulus(&name)?,
                repeat_from: 0,
            };
            let model = DigitalModel::Device(Device::Pulse(pulse));
            classes.push((id.number(), SINGLE_PULSE));
            bindings.insert(
                vec![id.number()],
                (
                    SINGLE_PULSE,
                    DigitalBinding {
                        grid: Some(at),
                        model,
                    },
                ),
            );
        }
    }
    // A native pulse generator needs a verified class in addition to its
    // display name. Populate the draft's class table before binding schedules.
    let mut sheet = serde_json::to_value(editor.sheet.document())?;
    sheet["native_classes"] = json!(classes);
    let document: Document = serde_json::from_value(sheet)?;
    editor.sheet = Sheet::holding(document.with_digital_bindings(bindings)?);
    Ok(())
}

fn run<const N: usize>(
    file: &str,
    code: &str,
    ports: [&str; N],
    mapping: [(&str, usize); N],
) -> Checked<Traces> {
    let root = tempfile::tempdir()?;
    let source = root.path().join(file);
    let bindings = mapping.map(|(name, terminal)| PinBinding {
        name: name.into(),
        terminal,
    });
    save_macro(&source, code, &ports, N - 2, &bindings)?;
    let mut editor = Editor::default();
    let saved = source.with_extension("tsm");
    place_macro(&mut editor, &saved, Point::new(30, 20))?;
    fs::remove_file(saved)?;
    wire_bench(&mut editor, &[""], &["First", "Second"], drive)?;
    let bench = root.path().join("Bench.tsm");
    editor.save(&bench)?;
    let mut reopened = Editor::default();
    reopened.open(&bench)?;
    let sheet = reopened.sheet.document();
    let interface = sheet
        .macro_body(sheet.parts()[0].id)
        .and_then(Document::macro_interface)
        .ok_or("missing embedded interface after reopening")?;
    assert_eq!(interface.terminals, ports);
    assert_eq!(interface.pins, bindings);
    assert_eq!(interface.layout, Some([0, 2, 0, N - 2]));
    let library = ComponentLibrary::at(None);
    let timed = diagram(&mut reopened, &library, "30n", false)?;
    assert_eq!(timed, diagram(&mut reopened, &library, "30n", true)?);
    Ok(timed)
}

fn pulse(traces: &Traces, output: &str, rise: u64, fall: u64) {
    assert_eq!(
        traces[output],
        [
            Transition {
                at_ps: 0,
                level: Low
            },
            Transition {
                at_ps: rise,
                level: High
            },
            Transition {
                at_ps: fall,
                level: Low
            },
        ],
        "{output}"
    );
}

#[test]
fn vhdl_vector_register_reopens_and_captures_by_position_across_opposite_ranges() -> Checked {
    let traces = run(
        "Capture.vhd",
        CAPTURE,
        ["clk", "rst", "D(1)", "D(0)", "Q(0)", "Q(1)"],
        [
            ("Second", 5),
            ("First", 4),
            ("DataB", 3),
            ("Clock", 0),
            ("DataA", 2),
            ("Reset", 1),
        ],
    )?;
    // The leftmost D(1) drives the leftmost Q(0), regardless of pin order.
    pulse(&traces, "First", 10_000, 20_000);
    pulse(&traces, "Second", 20_000, 24_000);
    Ok(())
}

#[test]
fn verilog_vector_shift_register_reopens_with_both_packed_directions() -> Checked {
    let ascending = SHIFT.replace("[1:0]", "[0:1]").replace("q[0]", "q[1]");
    for (code, outputs) in [(SHIFT, ["q[1]", "q[0]"]), (&ascending, ["q[0]", "q[1]"])] {
        let traces = run(
            "Shift.v",
            code,
            ["clk", "rst", "d", outputs[0], outputs[1]],
            [
                ("Second", 4),
                ("First", 3),
                ("DataA", 2),
                ("Clock", 0),
                ("Reset", 1),
            ],
        )?;
        // The serial bit enters on the right, advances exactly one position
        // on the next rising edge and clears on asynchronous reset.
        pulse(&traces, "Second", 10_000, 20_000);
        pulse(&traces, "First", 20_000, 24_000);
    }
    Ok(())
}
