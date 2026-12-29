//! Compare the two independent execution paths for the bundled counter.
use super::{
    Checked, ComponentLibrary, Editor, High, Low, PinBinding, Point, PulseLevel, Traces, diagram,
    place_macro, save_macro, wire_bench,
};
use serde_json::json;
use std::{fs, path::Path};
use tiara_simulation::system_verilog;

const MODEL: &str = include_str!("../../../examples/system-verilog/CounterModel.sv");
const BENCH: &str = include_str!("../../../examples/system-verilog/Counter.sv");
const OUTPUTS: [&str; 3] = ["Low", "Middle", "High"];
const PORTS: [&str; 5] = ["clk", "reset", "q[2]", "q[1]", "q[0]"];

fn stimulus(name: &str) -> Checked<Vec<(f64, PulseLevel)>> {
    match name {
        "Clock" => Ok((0..=13)
            .map(|tick| {
                (
                    f64::from(tick * 5) * 1e-9,
                    if tick % 2 == 0 { Low } else { High },
                )
            })
            .collect()),
        "Reset" => Ok(vec![(0., High), (10e-9, Low)]),
        _ => Err(format!("Unexpected source {name}").into()),
    }
}

fn build(root: &Path, sheet: &Path) -> Checked {
    let source = root.join("CounterModel.sv");
    // Deliberately reverse the display order of the packed output.
    let pins = [
        ("Low", 4),
        ("Middle", 3),
        ("High", 2),
        ("Clock", 0),
        ("Reset", 1),
    ]
    .map(|(name, terminal)| PinBinding {
        name: name.into(),
        terminal,
    });
    save_macro(&source, MODEL, &PORTS, 2, &pins)?;
    let mut editor = Editor::default();
    let saved = source.with_extension("tsm");
    for y in [20, 60] {
        place_macro(&mut editor, &saved, Point::new(30, y))?;
    }
    fs::remove_file(saved)?;
    wire_bench(&mut editor, &["A", "B"], &OUTPUTS, stimulus)?;
    editor.save(sheet)?;
    Ok(())
}

fn edit_second(editor: &mut Editor) -> Checked {
    let id = editor.sheet.document().parts()[1].id;
    editor.sheet.select(id, false);
    let draft = serde_json::to_value(
        editor.begin_macro_properties(&editor.interactive_owner(), id.number())?,
    )?;
    assert_eq!(draft["verilog"], MODEL);
    let spec = serde_json::from_value(json!({
        "token": draft["token"], "name": draft["name"], "label": draft["label"],
        "parameters": draft["parameters"], "embed": false, "verilog": MODEL.replace("3'd1", "3'd2"),
    }))?;
    editor.preview_macro_properties(&spec)?;
    editor.commit_macro_properties(&spec)?;
    Ok(())
}

fn compare(traces: &Traces, prefix: &str, bench: &str) -> Checked {
    let run = system_verilog::simulate(bench, "bench", 80_000)?;
    assert!(run.report.contains("1 passed, 0 failed"));
    assert_eq!(run.timing.end_ps, 66_000);
    for (bit, probe) in OUTPUTS.iter().enumerate() {
        let name = format!("count[{bit}]");
        let lane = run
            .timing
            .lanes
            .iter()
            .find(|lane| lane.name == name)
            .ok_or("Missing bench output")?;
        let label = format!("{prefix}{probe}");
        assert_eq!(
            traces[&label], run.timing.nets[&lane.net],
            "{label} vs {name}"
        );
    }
    Ok(())
}

fn steps(editor: &mut Editor, library: &ComponentLibrary) -> Checked {
    let (_, debug) = editor
        .prepare_digital_timing(library, "66n", false)?
        .execute_debug()?;
    let trace = serde_json::to_value(debug.ok_or("Missing HDL debug trace")?)?;
    let modules = trace["modules"].as_array().ok_or("Missing modules")?;
    assert_eq!(modules.len(), 2);
    assert_ne!(modules[0]["path"], modules[1]["path"]);
    let events = trace["events"].as_array().ok_or("Missing events")?;
    // Seven rising edges, two instances, three simultaneously captured bits.
    assert_eq!(events.len(), 7 * 2 * 3);
    for (index, module) in modules.iter().enumerate() {
        let source = module["source"].as_str().ok_or("Missing source")?;
        let increment = if source == MODEL {
            1
        } else {
            assert_eq!(source, MODEL.replace("3'd1", "3'd2"));
            2
        };
        let signals = module["signals"]
            .as_array()
            .ok_or("Missing counter signals")?;
        for bit in 0..3 {
            let signal = signals
                .iter()
                .find(|s| s["name"] == format!("q[{bit}]"))
                .ok_or("Missing counter bit")?;
            let mut captures = events
                .iter()
                .filter(|event| event["module"] == index)
                .filter_map(|event| {
                    let statement = &module["statements"]
                        [usize::try_from(event["statement"].as_u64()?).ok()?];
                    (statement["net"] == signal["net"]).then_some((event, statement))
                });
            for edge in 0..=6 {
                let (event, statement) = captures.next().ok_or("Missing counter capture")?;
                assert_eq!(event["timePs"], 5_000 + 10_000 * edge);
                assert_eq!(statement["line"], if edge == 0 { 4 } else { 5 });
                let high = (edge * increment) & (1 << bit) != 0;
                assert_eq!(event["value"], if high { "1" } else { "0" });
            }
        }
    }
    Ok(())
}

#[test]
fn counter_model_matches_bench_and_steps_independently() -> Checked {
    assert!(BENCH.lines().take(MODEL.lines().count()).eq(MODEL.lines()));
    let root = tempfile::tempdir()?;
    let path = root.path().join("Counters.tsm");
    build(root.path(), &path)?;
    let library = ComponentLibrary::at(None);
    let mut editor = Editor::default();
    editor.open(&path)?;
    let initial = diagram(&mut editor, &library, "66n", false)?;
    compare(&initial, "A", BENCH)?;
    compare(&initial, "B", BENCH)?;
    let mut example = Editor::default();
    example.open(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/system-verilog/CounterPair.tsm"),
    )?;
    assert_eq!(diagram(&mut example, &library, "66n", false)?, initial);
    edit_second(&mut editor)?;
    let changed = root.path().join("Edited.tsm");
    editor.save(&changed)?;
    let mut reopened = Editor::default();
    reopened.open(&changed)?;
    let traces = diagram(&mut reopened, &library, "66n", false)?;
    compare(&traces, "A", BENCH)?;
    // Six increments by two wrap to four in the three-bit register.
    compare(
        &traces,
        "B",
        &BENCH.replace("3'd1", "3'd2").replace("3'd6", "3'd4"),
    )?;
    steps(&mut reopened, &library)
}
