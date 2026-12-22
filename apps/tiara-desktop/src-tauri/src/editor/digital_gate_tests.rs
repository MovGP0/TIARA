use super::*;
use std::path::{Path, PathBuf};
use tiara_core::diagram_persistence::tdr;

type Traces = BTreeMap<String, Vec<Transition>>;

fn example(name: &str) -> PathBuf {
    Path::new(env!("TIARA_EXAMPLES"))
        .join("MEAS/Digital/Digital circuits")
        .join(name)
}

fn diagram(
    editor: &mut Editor,
    library: &ComponentLibrary,
    end: &str,
    ideal: bool,
) -> Result<Traces, String> {
    let (prepared, pages) = editor
        .prepare_digital_timing(library, end, ideal)?
        .execute()?;
    let result = editor
        .finish_result_archive(&prepared, pages)?
        .result
        .unwrap();
    let archive = serde_json::to_value(result.archive.unwrap()).unwrap();
    let mut traces = Traces::new();
    for lane in archive["plots"][0]["digital"].as_array().unwrap() {
        let name = lane["name"].as_str().unwrap();
        let mut edges = Vec::new();
        for event in lane["events"].as_array().unwrap() {
            let at_ps = timing::picoseconds(event["time"].as_f64().unwrap())?;
            let level = match event["value"].as_str().unwrap() {
                "0" => Low,
                "1" => High,
                value => return Err(format!("Unexpected {name} state {value}")),
            };
            edges.push(Transition { at_ps, level });
        }
        assert!(traces.insert(name.to_owned(), edges).is_none());
    }
    Ok(traces)
}

fn delayed(
    editor: &mut Editor,
    library: &ComponentLibrary,
    end: &str,
    seconds: f64,
) -> Result<Traces, String> {
    let steps = editor.digital_steps(library, &editor.interactive_owner(), &Waveforms::new())?;
    let traces = diagram(editor, library, end, false)?;
    let limit = timing::picoseconds(seconds)?;
    for (name, edges) in &traces {
        let node = steps.iter().find(|node| node.name == *name).unwrap();
        let count = node.edges.partition_point(|edge| edge.at_ps <= limit);
        assert_eq!(edges, &node.edges[..count], "{name}");
    }
    Ok(traces)
}

fn compare_capture(traces: &Traces, file: &str, names: &[&str]) {
    let bytes = std::fs::read(example(file)).unwrap();
    let archive = tdr::decode(&bytes).unwrap();
    let provider = archive
        .objects
        .iter()
        .find(|object| {
            matches!(
                object.kind,
                tdr::ObjectKind::Provider {
                    signals: tdr::Signals::Digital,
                    ..
                }
            )
        })
        .unwrap();
    for (channel, &name) in names.iter().enumerate() {
        let expected = provider
            .digital_transitions(channel)
            .unwrap()
            .into_iter()
            .map(|event| Transition {
                at_ps: timing::picoseconds(event.time).unwrap(),
                level: match event.state {
                    tdr::DigitalState::Low => Low,
                    tdr::DigitalState::High => High,
                    state => panic!("{name} unexpected {state:?}"),
                },
            })
            .take_while(|edge| edge.at_ps <= 790_000_000_000)
            .collect::<Vec<_>>();
        assert_eq!(traces[name], expected, "{file} {name}");
    }
}

#[test]
fn digital_xor_matches_recorded_logic_and_adder_and_delays_both_edges() -> Result<(), String> {
    let Some(home) = std::env::var_os("TIARA_TINA_HOME") else {
        return Ok(());
    };
    let library = ComponentLibrary::at(Some(Path::new(&home)));
    let mut editor = Editor::default();
    editor.open(&example("TC-01030000 Logic Gates.TSC"))?;
    let ideal = diagram(&mut editor, &library, "790m", true)?;
    compare_capture(
        &ideal,
        "TC-01030000 Logic Gates_meas_digital_1.tdr",
        &[
            "AND",
            "NAND",
            "OR",
            "NOR",
            "NOT",
            "XOR",
            "XNOR",
            "AND-OR-INVERT",
            "A",
            "B",
            "C",
            "D",
        ],
    );
    let real = delayed(&mut editor, &library, "790m", 0.79)?;
    // A and B exchange levels simultaneously at 100 ms. There is no XOR glitch.
    assert_eq!(
        real["XOR"][1],
        Transition {
            at_ps: 50_000_000_000 + 30_000,
            level: High
        }
    );
    assert_eq!(
        real["XOR"][2],
        Transition {
            at_ps: 150_000_000_000 + 22_000,
            level: Low
        }
    );

    editor.open(&example("TC-01030200 2-bit Full adder.TSC"))?;
    let ideal = diagram(&mut editor, &library, "790m", true)?;
    compare_capture(
        &ideal,
        "TC-01030200 Full adder_meas_digital_1.tdr",
        &[
            "Sum_H0", "Carry_H0", "Carry_H1", "Sum_F0", "Carry_F0", "Sum_F1", "Carry_F1", "Sum_H1",
            "A0", "B0", "C0", "A1", "B1", "ADD/SUB",
        ],
    );
    let real = delayed(&mut editor, &library, "790m", 0.79)?;
    assert_eq!(real["Sum_F0"][1].at_ps, 200_000_000_000 + 30_000 + 22_000);

    editor.open(&example("TC-01030100 2-bit Binary comparator.TSC"))?;
    let ideal = diagram(&mut editor, &library, "790m", true)?;
    for word in 0..16_u64 {
        let a = word & 1 | (word >> 1 & 2);
        let b = word >> 1 & 1 | (word >> 2 & 2);
        for (name, high) in [("Ya=b", a == b), ("Ya>b", a > b), ("Ya<b", a < b)] {
            let edges = &ideal[name];
            let end = edges.partition_point(|e| e.at_ps <= word * 50_000_000_000);
            assert_eq!(
                edges[end - 1].level,
                PulseLevel::from(high),
                "{a} {name} {b}"
            );
        }
    }
    Ok(())
}

#[test]
fn digital_nand4_selects_multiplexer_inputs_and_replays_the_capture() -> Result<(), String> {
    let Some(home) = std::env::var_os("TIARA_TINA_HOME") else {
        return Ok(());
    };
    let library = ComponentLibrary::at(Some(Path::new(&home)));
    let mut editor = Editor::default();
    editor.open(&example("TC-01030300 Multiplexer.TSC"))?;
    let ideal = diagram(&mut editor, &library, "890m", true)?;
    let tick = 100_000_000_000;
    for interval in 0..=8 {
        let at = |name: &str| {
            let edges = &ideal[name];
            let end = edges.partition_point(|e| e.at_ps <= interval * tick);
            edges[end - 1].level == High
        };
        let address = usize::from(at("A")) + 2 * usize::from(at("B"));
        let selected = !at("~G~") && at(&format!("C{address}"));
        for i in 0..4 {
            assert_eq!(at(&format!("Y{i}")), !(selected && i == address));
        }
        assert_eq!(at("Y"), selected);
    }
    let real = delayed(&mut editor, &library, "890m", 0.89)?;
    // C0 drops before the new address propagates through the inverters.
    assert_eq!(real["Y0"][1].at_ps, tick + 22_000);
    assert_eq!(
        real["Y"][1],
        Transition {
            at_ps: tick + 22_000 + 15_000,
            level: Low
        }
    );
    assert_eq!(
        real["Y"][2],
        Transition {
            at_ps: tick + 15_000 + 22_000 + 15_000 + 22_000,
            level: High
        }
    );

    // The separate measurement uses four constant high inputs, unlike
    // the saved PSG program. Replay that stimulus in memory only.
    for i in 0..4 {
        let suffix = format!(",C{i}");
        let part = editor
            .sheet
            .document()
            .parts()
            .iter()
            .find(|p| p.kind == "PSG" && p.label.ends_with(&suffix))
            .unwrap();
        editor
            .sheet
            .set_pulse_properties(part.id, part.label.clone(), vec![(0.0, High)])?;
    }
    let replay = diagram(&mut editor, &library, "790m", true)?;
    compare_capture(
        &replay,
        "TC-01030300 Multiplexer_meas_digital_1.tdr",
        &["Y0", "Y1", "Y2", "Y3", "Y"],
    );
    Ok(())
}

#[test]
fn digital_4082_uses_the_counter_clock_and_fixed_digital_delay() -> Result<(), String> {
    let Some(home) = std::env::var_os("TIARA_TINA_HOME") else {
        return Ok(());
    };
    let library = ComponentLibrary::at(Some(Path::new(&home)));
    let mut editor = Editor::default();
    editor.open(&example("TC-01030700 Synchronous Counter.TSC"))?;
    // Isolate the rotated native 4082 and 100 Hz clock from the JK stages.
    let doc = editor.sheet.document();
    let remove = doc
        .parts()
        .iter()
        .filter(|part| {
            !(matches!(doc.native_component_class(part.id), Some(0x0aee | 0x05ff))
                || (part.kind == "GND" && part.at == Point::new(10, 50)))
        })
        .map(|p| p.id)
        .chain(doc.wires().iter().map(|w| w.id))
        .collect::<Vec<_>>();
    editor.sheet.clear_selection();
    for id in remove {
        editor.sheet.select(id, true);
    }
    editor.sheet.delete_selection();
    assert_eq!(editor.sheet.document().parts().len(), 3);
    for x in [44, 45, 47, 48] {
        connect(&mut editor, Point::new(10, 45), Point::new(x, 21));
    }
    let end = Point::new(46, 30);
    let probe = editor
        .sheet
        .place_pinned("Output", end, vec![Pin::new("1", Point::default())]);
    editor.sheet.rename(probe, "Q");
    connect(&mut editor, Point::new(46, 27), end);
    for (traces, lag) in [
        (diagram(&mut editor, &library, "12m", true)?, 0),
        (delayed(&mut editor, &library, "12m", 0.012)?, 210_000),
    ] {
        assert_eq!(
            traces["Q"],
            [
                Transition {
                    at_ps: 0,
                    level: Low
                },
                Transition {
                    at_ps: 5_000_000_000 + lag,
                    level: High
                },
                Transition {
                    at_ps: 10_000_000_000 + lag,
                    level: Low
                },
            ]
        );
    }
    Ok(())
}
