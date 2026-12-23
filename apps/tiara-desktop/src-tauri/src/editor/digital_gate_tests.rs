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
                "X" => DontCare,
                "Z" => HighImpedance,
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

const MS: u64 = 1_000_000_000;
const STAGE: u64 = 20_000;

fn high_at(traces: &Traces, name: &str, tick: u64) -> bool {
    let events = &traces[name];
    let last = events.partition_point(|edge| edge.at_ps <= tick) - 1;
    match events[last].level {
        Low => false,
        High => true,
        other => panic!("unexpected {name} state {other:?}"),
    }
}

fn check_count(traces: &Traces, tick: u64, count: u64) {
    for bit in 0..4 {
        let name = format!("QF{}", bit + 1);
        assert_eq!(
            high_at(traces, &name, tick),
            count & (1 << bit) != 0,
            "{name} at {tick} ps"
        );
    }
}

fn compare_counter_capture(traces: &Traces) {
    let bytes = std::fs::read(example(
        "TC-01030700 Synchronous Counter_meas_digital_1.tdr",
    ))
    .unwrap();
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
    // The archived input channels do not reproduce the saved clock and
    // clear indices. Compare only the settled output sequence before ENP
    // changes. The capture quantizes some edges 0.2 ms before the tick.
    let clock = provider.digital_transitions(15).unwrap();
    assert_eq!(clock.len(), 1);
    assert_eq!(clock[0].state, tdr::DigitalState::Low);
    assert!(high_at(traces, "CLK", 6 * MS));
    for (channel, name) in ["QF1", "QF2", "QF3", "QF4", "RCO", "TF2", "TF3", "TF4"]
        .into_iter()
        .enumerate()
    {
        let saved = provider.digital_transitions(channel).unwrap();
        for count in 0..20 {
            let at = (count * 10 + 5) * MS;
            let sample = saved
                .iter()
                .rev()
                .find(|e| timing::picoseconds(e.time).unwrap() <= at)
                .unwrap();
            let level = if high_at(traces, name, at) {
                tdr::DigitalState::High
            } else {
                tdr::DigitalState::Low
            };
            assert_eq!(sample.state, level, "{name} at {at} ps");
        }
    }
}

#[test]
fn synchronous_counter_samples_together_and_inhibits_after_the_enable_gate() -> Result<(), String> {
    let Some(home) = std::env::var_os("TIARA_TINA_HOME") else {
        return Ok(());
    };
    let library = ComponentLibrary::at(Some(Path::new(&home)));
    let mut editor = Editor::default();
    editor.open(&example("TC-01030700 Synchronous Counter.TSC"))?;
    let traces = delayed(&mut editor, &library, "335m", 0.335)?;
    let ideal = diagram(&mut editor, &library, "295m", true)?;
    assert!(!high_at(&traces, "CLR", 4 * MS));
    assert!(high_at(&traces, "CLR", 5 * MS));
    // ENP falls at the 30th clock edge. The 7408 takes another
    // 19 ns to reach the JK inputs. The 30th edge still counts.
    for n in 0..=33 {
        let tick = n * 10 * MS;
        let count = n.min(30);
        let sample = tick + MS;
        check_count(&traces, sample, count);
        if n > 0 {
            check_count(&traces, tick + STAGE - 1, (n - 1).min(30));
            check_count(&traces, tick + STAGE, count);
        }
        if n < 30 {
            check_count(&ideal, tick, n);
        }
        assert_eq!(high_at(&traces, "ENP", sample), n < 30);
        assert!(high_at(&traces, "ENT", sample));
        for (mask, name) in [(1, "TF2"), (3, "TF3"), (7, "TF4")] {
            assert_eq!(
                high_at(&traces, name, sample),
                n < 30 && count & mask == mask
            );
        }
        assert_eq!(high_at(&traces, "RCO", sample), count & 15 == 15);
    }
    // TF4 follows the four-input 4082. RCO follows two levels
    // of TTL AND gates from Q. Both rise and fall paths matter.
    for (name, start, finish, rise, fall) in [
        ("TF2", 10, 20, 27_000, 19_000),
        ("TF3", 30, 40, 27_000, 19_000),
        ("TF4", 70, 80, 210_000, 210_000),
        ("RCO", 150, 160, 2 * 27_000, 2 * 19_000),
    ] {
        assert_eq!(
            traces[name][1],
            Transition {
                at_ps: start * MS + STAGE + rise,
                level: High
            }
        );
        assert_eq!(
            traces[name][2],
            Transition {
                at_ps: finish * MS + STAGE + fall,
                level: Low
            }
        );
    }
    compare_counter_capture(&traces);
    Ok(())
}

#[test]
fn native_ripple_counters_count_with_cascaded_delays_and_asynchronous_preset() -> Result<(), String>
{
    let Some(home) = std::env::var_os("TIARA_TINA_HOME") else {
        return Ok(());
    };
    let library = ComponentLibrary::at(Some(Path::new(&home)));
    for (file, modulus) in [
        ("TC-01030600 Asynchronous binary counter.TSC", 16),
        ("TC-01030600 Asynchronous counter.TSC", 16),
        ("TC-01030600 Asynchronous decade counter.TSC", 10),
    ] {
        let mut editor = Editor::default();
        editor.open(&example(file))?;
        let traces = delayed(&mut editor, &library, "1950m", 1.95)?;
        // Clear passes through a NAND and is still active at the
        // first falling edge. Count starts with the second edge.
        check_count(&traces, 101 * MS, 0);
        for n in 1..=17 {
            check_count(&traces, ((n + 1) * 100 + 1) * MS, n % modulus);
        }
        if modulus == 16 {
            // Carry through four Q outputs at the 7 -> 8 transition.
            for stage in 1..=4 {
                let name = format!("QF{stage}");
                let tick = 900 * MS + stage * STAGE;
                assert_eq!(high_at(&traces, &name, tick - 1), stage != 4);
                assert_eq!(high_at(&traces, &name, tick), stage == 4);
            }
        }
        // The active-low preset follows a 7400 falling delay.
        assert!(!high_at(&traces, "PR", 1899 * MS));
        assert!(high_at(&traces, "PR", 1900 * MS));
        check_count(&traces, 1900 * MS + 15_000 + STAGE, 15);
    }
    Ok(())
}

#[test]
fn mixed_storage_measures_every_latch_and_flip_flop_output() -> Result<(), String> {
    let Some(home) = std::env::var_os("TIARA_TINA_HOME") else {
        return Ok(());
    };
    let library = ComponentLibrary::at(Some(Path::new(&home)));
    let mut editor = Editor::default();
    editor.open(&example("TC-01030500 Flip-Flops.TSC"))?;
    let timed = delayed(&mut editor, &library, "1350m", 1.35)?;
    let ideal = diagram(&mut editor, &library, "1350m", true)?;
    for (traces, ns) in [(&timed, 1_000), (&ideal, 0)] {
        let check = |name: &str, initial, changes: &[(u64, u64, PulseLevel)]| {
            let mut expected = vec![Transition {
                at_ps: 0,
                level: initial,
            }];
            expected.extend(changes.iter().map(|&(at, delay, level)| Transition {
                at_ps: at + delay * ns,
                level,
            }));
            assert_eq!(traces[name], expected, "{name} at {ns} ps/ns");
        };
        // A changes at 100 and 500 ms while E is low. DG_Q is unknown
        // until CLK opens the latch, even though the flip-flops start clear.
        let open = |cycle: u64| (2 * cycle + 1) * 49 * MS / 2;
        check(
            "DG_Q",
            DontCare,
            &[(open(0), 7, Low), (open(2), 16, High), (open(10), 7, Low)],
        );
        // The D flip-flop also samples A, but has asynchronous controls.
        // PR asserts at 1 s. The next rising edge after release is at 1.1025 s.
        for (name, zero, one, rise, fall) in
            [("D_Q", Low, High, 25, 40), ("~D_Q~", High, Low, 40, 25)]
        {
            check(
                name,
                zero,
                &[
                    (open(2), rise, one),
                    (open(10), fall, zero),
                    (1000 * MS, rise, one),
                    (open(22), fall, zero),
                ],
            );
        }
        // JK sees J=A and K=B. Both are high for falling edges 7..=10.
        // The T stage has J=K=A. PR and CLR override both stages.
        let fall = |cycle: u64| cycle * 49 * MS;
        for (name, zero, one) in [("JK_Q", Low, High), ("~JK_Q~", High, Low)] {
            check(
                name,
                zero,
                &[
                    (fall(3), 20, one),
                    (fall(7), 20, zero),
                    (fall(8), 20, one),
                    (fall(9), 20, zero),
                    (fall(10), 20, one),
                    (fall(11), 20, zero),
                    (1000 * MS, 20, one),
                    (1200 * MS, 20, zero),
                ],
            );
        }
        let mut toggles = (3..=10)
            .map(|i| (fall(i), 20, if i % 2 == 1 { High } else { Low }))
            .collect::<Vec<_>>();
        toggles.extend([(1000 * MS, 20, High), (1200 * MS, 20, Low)]);
        check("T_Q", Low, &toggles);
        // Both NAND outputs are high while A and B are both low.
        check("RS_Q", High, &[(100 * MS, 10, Low), (500 * MS, 10, High)]);
        check("~RS_Q~", High, &[(500 * MS, 20, Low), (600 * MS, 10, High)]);
    }
    Ok(())
}

#[test]
fn fpga_ripple_counter_divides_the_one_pin_clock_and_wraps() -> Result<(), String> {
    let Some(home) = std::env::var_os("TIARA_TINA_HOME") else {
        return Ok(());
    };
    let library = ComponentLibrary::at(Some(Path::new(&home)));
    let mut editor = Editor::default();
    editor.open(&Path::new(env!("TIARA_EXAMPLES")).join("FPGA/counter/Binary_Counter.TSC"))?;
    let timed = delayed(&mut editor, &library, "16", 16.0)?;
    let ideal = diagram(&mut editor, &library, "16", true)?;
    for (traces, ns) in [(&timed, 1_000), (&ideal, 0)] {
        assert_eq!(traces.len(), 5);
        let half = 500 * MS;
        let clock = (0..=32)
            .map(|i| Transition {
                at_ps: i * half,
                level: if i % 2 == 0 { Low } else { High },
            })
            .collect::<Vec<_>>();
        assert_eq!(traces["CLK"], clock);
        for (stage, name) in (0u64..).zip(["QA", "QB", "QC", "QD"]) {
            let mut expected = vec![Transition {
                at_ps: 0,
                level: Low,
            }];
            // Each /Q rise clocks the next stage after 25 ns. The
            // observed Q then rises after 25 ns or falls after 40 ns.
            for count in 1u64..=16 {
                let mask = 1 << stage;
                if count % mask == 0 {
                    let high = count & mask != 0;
                    let delay = stage * 25 + if high { 25 } else { 40 };
                    expected.push(Transition {
                        at_ps: (2 * count - 1) * half + delay * ns,
                        level: if high { High } else { Low },
                    });
                }
            }
            assert_eq!(traces[name], expected, "{name}");
        }
    }
    Ok(())
}
