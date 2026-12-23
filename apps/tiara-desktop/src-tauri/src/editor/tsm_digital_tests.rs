//! Export the native half adder through the editor, then exercise the reopened
//! devices with and without propagation delays (TIARA-2jcv.6).
use super::Editor;
use std::collections::BTreeMap;
use std::error::Error;
use std::path::{Path, PathBuf};
use tiara_circuit::schematic_document::Document;
use tiara_circuit::schematic_file::{self, digital};
use tiara_simulation::digital_solver::timing::{self, PulseLevel, TimingResult, Transition};

type TestResult = Result<(), Box<dyn Error>>;

// Rise and fall times from each model's General record, in picoseconds.
// The half adder switches its OR output only on the first rising edge.
#[derive(Clone, Copy)]
struct AdderDelays {
    and_rise: u64,
    and_fall: u64,
    not_rise: u64,
    not_fall: u64,
    or_rise: u64,
}

const TTL: AdderDelays = AdderDelays {
    and_rise: 27_000,
    and_fall: 19_000,
    not_rise: 22_000,
    not_fall: 15_000,
    or_rise: 15_000,
};
const HC: AdderDelays = AdderDelays {
    and_rise: 15_000,
    and_fall: 20_000,
    not_rise: 15_000,
    not_fall: 15_000,
    or_rise: 18_000,
};

/// One millisecond, the acquisition window used by the timing tests.
const END_SECONDS: f64 = 1e-3;

fn half_adder() -> PathBuf {
    Path::new(env!("TIARA_EXAMPLES")).join("HALF_ADD.TSC")
}

/// A per-process `.tsm` path under the system temporary folder that is
/// removed again even when an assertion fails.
struct TempMacro(PathBuf);

impl TempMacro {
    fn new(tag: &str) -> Self {
        Self(std::env::temp_dir().join(format!("tiara-2jcv3-{tag}-{}.tsm", std::process::id())))
    }
}

impl Drop for TempMacro {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn lane<'a>(result: &'a TimingResult, name: &str) -> Result<&'a [Transition], String> {
    let lane = result
        .lanes
        .iter()
        .find(|lane| lane.name == name)
        .ok_or_else(|| format!("missing {name} probe"))?;
    result
        .nets
        .get(&lane.net)
        .map(Vec::as_slice)
        .ok_or_else(|| format!("{name} has no trace"))
}

fn high_at(edges: &[Transition], at_ps: u64) -> Result<bool, String> {
    match edges.iter().rev().find(|edge| edge.at_ps <= at_ps) {
        Some(edge) if edge.level == PulseLevel::High => Ok(true),
        Some(edge) if edge.level == PulseLevel::Low => Ok(false),
        other => Err(format!("no two-state level at {at_ps} ps: {other:?}")),
    }
}

fn edges(rows: &[(u64, bool)]) -> Vec<Transition> {
    rows.iter()
        .map(|&(at_ps, high)| Transition {
            at_ps,
            level: high.into(),
        })
        .collect()
}

/// Run the probes and compare them with the equations. Returns the traces by
/// probe name, since net numbers may legitimately change on reopen.
fn checked_traces(
    document: &Document,
    delays: AdderDelays,
    ideal: bool,
) -> Result<BTreeMap<String, Vec<Transition>>, Box<dyn Error>> {
    let result = timing::analyze(document, &|_| None, END_SECONDS, ideal)?;
    let names: Vec<_> = result.lanes.iter().map(|lane| lane.name.as_str()).collect();
    assert_eq!(names, ["Input_A", "Input_B", "Sum", "Carry"]);
    // Rows 00, 10, 11 and 01 in that order: A rises, B rises, A falls.
    let (first, third) = match lane(&result, "Input_A")? {
        [
            Transition {
                at_ps: 0,
                level: PulseLevel::Low,
            },
            Transition {
                at_ps: rise,
                level: PulseLevel::High,
            },
            Transition {
                at_ps: fall,
                level: PulseLevel::Low,
            },
        ] => (*rise, *fall),
        other => return Err(format!("unexpected A stimulus {other:?}").into()),
    };
    let second = match lane(&result, "Input_B")? {
        [
            Transition {
                at_ps: 0,
                level: PulseLevel::Low,
            },
            Transition {
                at_ps: rise,
                level: PulseLevel::High,
            },
        ] => *rise,
        other => return Err(format!("unexpected B stimulus {other:?}").into()),
    };
    assert!(0 < first && first < second && second < third);
    let lag = |ps: u64| if ideal { 0 } else { ps };
    let carry = lane(&result, "Carry")?;
    let sum = lane(&result, "Sum")?;
    assert_eq!(
        carry,
        edges(&[
            (0, false),
            (second + lag(delays.and_rise), true),
            (third + lag(delays.and_fall), false),
        ]),
        "carry, ideal {ideal}"
    );
    // A rising: the OR rises, then the sum AND. B rising: the carry AND
    // rises, the inverter falls, then the sum AND falls. A falling: the
    // carry AND falls, the inverter rises, then the sum AND rises. The OR
    // stays high from B throughout the last two changes.
    assert_eq!(
        sum,
        edges(&[
            (0, false),
            (first + lag(delays.or_rise) + lag(delays.and_rise), true),
            (
                second + lag(delays.and_rise) + lag(delays.not_fall) + lag(delays.and_fall),
                false
            ),
            (
                third + lag(delays.and_fall) + lag(delays.not_rise) + lag(delays.and_rise),
                true
            ),
        ]),
        "sum, ideal {ideal}"
    );
    // Once settled inside each row the outputs follow the truth table.
    let inputs_a = lane(&result, "Input_A")?;
    let inputs_b = lane(&result, "Input_B")?;
    for at_ps in [
        first / 2,
        first.midpoint(second),
        second.midpoint(third),
        third.midpoint(result.end_ps),
    ] {
        let (a, b) = (high_at(inputs_a, at_ps)?, high_at(inputs_b, at_ps)?);
        assert_eq!(high_at(sum, at_ps)?, a ^ b, "sum at {at_ps} ps");
        assert_eq!(high_at(carry, at_ps)?, a && b, "carry at {at_ps} ps");
    }
    Ok(result
        .lanes
        .iter()
        .map(|lane| {
            (
                lane.name.clone(),
                result.nets.get(&lane.net).cloned().unwrap_or_default(),
            )
        })
        .collect())
}

fn export(editor: &mut Editor, path: &Path) -> TestResult {
    editor.sheet.select_all();
    editor.enter_macro_scope()?;
    let prepared = editor.prepare_macro_export()?;
    editor
        .export_macro(&prepared, Some(path))?
        .ok_or("cancelled export")?;
    editor.leave_macro_scope()?;
    assert!(!editor.snapshot().modified);
    Ok(())
}

#[test]
fn half_adder_devices_survive_without_an_installed_library() -> TestResult {
    let path = half_adder();
    let original = schematic_file::read(&path)?;
    let expected = digital::devices(&original)?;
    assert_eq!(expected.len(), 6);
    let mut editor = Editor {
        symbols: tiara_circuit::symbol_library::SymbolLibrary::default(),
        ..Editor::default()
    };
    editor.open(&path)?;
    let file = TempMacro::new("models");
    export(&mut editor, &file.0)?;
    editor.open(&file.0)?;
    assert_eq!(digital::devices(editor.sheet.document())?, expected);
    assert!(!editor.snapshot().modified);
    Ok(())
}

#[test]
fn installed_half_adder_preserves_ideal_and_delayed_truth_tables() -> TestResult {
    if std::env::var_os("TIARA_TINA_HOME").is_none() {
        return Ok(());
    }
    let mut editor = Editor::default();
    editor.open(&half_adder())?;
    let original = editor.sheet.project_document();
    let file = TempMacro::new("timing");
    export(&mut editor, &file.0)?;
    let mut reopened = Editor::default();
    reopened.open(&file.0)?;
    for ideal in [true, false] {
        let expected = checked_traces(&original, TTL, ideal)?;
        assert_eq!(
            checked_traces(reopened.sheet.document(), TTL, ideal)?,
            expected
        );
    }
    Ok(())
}

fn check_register(
    editor: &mut Editor,
    library: &crate::ComponentLibrary,
    rise: u64,
    fall: u64,
) -> TestResult {
    // At 50 Hz the first positive edge is at 10 ms. DI goes high at
    // 60 ms and low at 160 ms, so stages sample at 70/170 ms + n periods.
    let ms = 1_000_000_000;
    let owner = editor.interactive_owner();
    let nodes = editor.digital_steps(library, &owner, &timing::Waveforms::new())?;
    for ideal in [true, false] {
        let (prepared, pages) = editor
            .prepare_digital_timing(library, "250m", ideal)?
            .execute()?;
        let shown = editor
            .finish_result_archive(&prepared, pages)?
            .result
            .ok_or("missing diagram")?;
        let archive = serde_json::to_value(shown.archive.ok_or("missing archive")?)?;
        let lanes = archive["plots"][0]["digital"]
            .as_array()
            .ok_or("missing lanes")?;
        for stage in 0..4 {
            let name = format!("QF{}", stage + 1);
            let start = (70 + stage * 20) * ms;
            let stop = start + 100 * ms;
            let delayed = edges(&[(0, false), (start + rise, true), (stop + fall, false)]);
            let node = nodes
                .iter()
                .find(|node| node.name == name)
                .ok_or("missing step")?;
            assert!(!node.input);
            assert_eq!(node.edges, delayed);
            let expected = if ideal {
                edges(&[(0, false), (start, true), (stop, false)])
            } else {
                delayed
            };
            let signal = lanes
                .iter()
                .find(|lane| lane["name"] == name)
                .ok_or("missing plot")?;
            let events = signal["events"].as_array().ok_or("missing events")?;
            assert_eq!(events.len(), expected.len());
            for (event, edge) in events.iter().zip(expected) {
                assert_eq!(
                    timing::picoseconds(event["time"].as_f64().ok_or("time")?)?,
                    edge.at_ps
                );
                assert_eq!(
                    event["value"],
                    if edge.level == PulseLevel::High {
                        "1"
                    } else {
                        "0"
                    }
                );
            }
        }
    }
    Ok(())
}

#[test]
fn installed_shift_register_preserves_clocked_stages_and_distinct_model_delays() -> TestResult {
    let Some(home) = std::env::var_os("TIARA_TINA_HOME") else {
        return Ok(());
    };
    let library = crate::ComponentLibrary::at(Some(Path::new(&home)));
    let mut editor = Editor::default();
    editor.open(
        &Path::new(env!("TIARA_EXAMPLES"))
            .join("MEAS/Digital/Digital circuits/TC-01030800 Shift Register.TSC"),
    )?;
    let file = TempMacro::new("register");
    export(&mut editor, &file.0)?;
    check_register(&mut editor, &library, 25_000, 30_000)?;
    let mut reopened = Editor::default();
    reopened.open(&file.0)?;
    check_register(&mut reopened, &library, 25_000, 30_000)?;

    // Swap only the four saved LS devices for each variant on the
    // same netlist. The drawing and visible names are unchanged.
    let draft = std::fs::read_to_string(&file.0)?;
    assert_eq!(draft.matches("SN74LS74").count(), 4);
    for (number, rise, fall) in [("SN7474", 25_000, 40_000), ("SN74HC74", 30_000, 30_000)] {
        let variant = TempMacro::new(number);
        std::fs::write(&variant.0, draft.replace("SN74LS74", number))?;
        let mut alternate = Editor::default();
        alternate.open(&variant.0)?;
        check_register(&mut alternate, &library, rise, fall)?;
    }
    Ok(())
}

#[test]
fn installed_jk_counter_draft_replays_manual_inhibit_and_clear() -> TestResult {
    let Some(home) = std::env::var_os("TIARA_TINA_HOME") else {
        return Ok(());
    };
    let library = crate::ComponentLibrary::at(Some(Path::new(&home)));
    let mut editor = Editor::default();
    editor.open(
        &Path::new(env!("TIARA_EXAMPLES"))
            .join("MEAS/Digital/Digital circuits/TC-01030700 Synchronous Counter.TSC"),
    )?;
    let file = TempMacro::new("jk-counter");
    export(&mut editor, &file.0)?;
    let mut reopened = Editor::default();
    reopened.open(&file.0)?;
    let original = timing::analyze(editor.sheet.document(), &|_| None, 0.335, false)?;
    let restored = timing::analyze(reopened.sheet.document(), &|_| None, 0.335, false)?;
    for signal in &original.lanes {
        assert_eq!(
            lane(&original, &signal.name)?,
            lane(&restored, &signal.name)?
        );
    }
    let owner = reopened.interactive_owner();
    let nodes = reopened.digital_steps(&library, &owner, &timing::Waveforms::new())?;
    let input = |name: &str| {
        nodes
            .iter()
            .find(|node| node.name == name && node.input)
            .map(|node| node.net)
            .ok_or("missing input")
    };
    let ms = 1_000_000_000;
    // Inhibit at 35 ms with the register holding 0011. Clear the
    // register between clock edges without editing the saved pulse rows.
    let changes = timing::Waveforms::from([
        (input("ENP")?, edges(&[(35 * ms, false)])),
        (input("CLR")?, edges(&[(65 * ms, false)])),
    ]);
    let controlled = reopened.digital_steps(&library, &owner, &changes)?;
    let output = |name: &str| {
        controlled
            .iter()
            .find(|node| node.name == name)
            .map(|node| node.edges.as_slice())
            .ok_or("missing output")
    };
    let q = |tick: u64| tick * ms + 20_000;
    assert_eq!(
        output("QF1")?,
        edges(&[
            (0, false),
            (q(10), true),
            (q(20), false),
            (q(30), true),
            (q(65), false)
        ])
    );
    assert_eq!(
        output("QF2")?,
        edges(&[(0, false), (q(20), true), (q(65), false)])
    );
    for name in ["QF3", "QF4"] {
        assert_eq!(output(name)?, edges(&[(0, false)]));
    }
    let replay = reopened.digital_step_page(&library, &owner, &changes, 65 * ms + 1)?;
    let first = replay
        .nodes
        .iter()
        .find(|node| node.name == "QF1")
        .ok_or("missing QF1")?;
    assert_eq!(first.edges, edges(&[(q(30), true), (q(65), false)]));
    assert!(!reopened.snapshot().modified);
    Ok(())
}

#[test]
fn reopened_74100_distinguishes_manual_data_and_enable_events_during_step_replay() -> TestResult {
    let Some(home) = std::env::var_os("TIARA_TINA_HOME") else {
        return Ok(());
    };
    let library = crate::ComponentLibrary::at(Some(Path::new(&home)));
    let mut original = Editor::default();
    original.open(
        &Path::new(env!("TIARA_EXAMPLES"))
            .join("MEAS/Digital/Digital circuits/TC-01030500 Flip-Flops.TSC"),
    )?;
    let file = TempMacro::new("mixed-storage");
    export(&mut original, &file.0)?;
    let mut editor = Editor::default();
    editor.open(&file.0)?;
    let owner = editor.interactive_owner();
    let nodes = editor.digital_steps(&library, &owner, &timing::Waveforms::new())?;
    let input = nodes
        .iter()
        .find(|n| n.name == "A" && n.input)
        .ok_or("missing A")?;
    let ms = 1_000_000_000;
    // Open 24.5 to 49 ms. Hold the third data change until E reopens.
    let changes = timing::Waveforms::from([(
        input.net,
        edges(&[(30 * ms, true), (40 * ms, false), (60 * ms, true)]),
    )]);
    let controlled = editor.digital_steps(&library, &owner, &changes)?;
    let q = controlled
        .iter()
        .find(|n| n.name == "DG_Q")
        .ok_or("missing latch Q")?;
    let mut expected = vec![Transition {
        at_ps: 0,
        level: PulseLevel::DontCare,
    }];
    expected.extend(edges(&[
        (49 * ms / 2 + 7_000, false),
        (30 * ms + 16_000, true),
        (40 * ms + 14_000, false),
        (147 * ms / 2 + 16_000, true),
    ]));
    assert_eq!(q.edges, expected);
    // Resume in the middle of the data-to-Q fall delay.
    let replay = editor.digital_step_page(&library, &owner, &changes, 40 * ms + 1)?;
    let next = replay
        .nodes
        .iter()
        .find(|n| n.name == "DG_Q")
        .ok_or("missing replay")?;
    assert_eq!(next.edges, expected[2..]);
    assert!(!editor.snapshot().modified);
    Ok(())
}

#[test]
fn fpga_counter_draft_accepts_reset_edits_without_changing_the_clock_or_fixed_high() -> TestResult {
    let Some(home) = std::env::var_os("TIARA_TINA_HOME") else {
        return Ok(());
    };
    let library = crate::ComponentLibrary::at(Some(Path::new(&home)));
    let mut editor = Editor::default();
    editor.open(&Path::new(env!("TIARA_EXAMPLES")).join("FPGA/counter/Binary_Counter.TSC"))?;
    let file = TempMacro::new("fpga-counter");
    export(&mut editor, &file.0)?;
    let mut reopened = Editor::default();
    reopened.open(&file.0)?;
    let owner = reopened.interactive_owner();
    let nodes = reopened.digital_steps(&library, &owner, &timing::Waveforms::new())?;
    let inputs = nodes.iter().filter(|n| n.input).collect::<Vec<_>>();
    assert_eq!(inputs.len(), 1);
    assert_eq!(inputs[0].name, "PS");
    let ms = 1_000_000_000;
    assert_eq!(inputs[0].edges, edges(&[(0, false), (100_000, true)]));
    let edits = timing::Waveforms::from([(
        inputs[0].net,
        edges(&[(750 * ms, false), (1750 * ms, true)]),
    )]);
    let controlled = reopened.digital_steps(&library, &owner, &edits)?;
    let qa = controlled
        .iter()
        .find(|n| n.name == "QA")
        .ok_or("missing QA")?;
    assert_eq!(
        &qa.edges[..4],
        edges(&[
            (0, false),
            (500 * ms + 25_000, true),
            (750 * ms + 40_000, false),
            (2500 * ms + 25_000, true)
        ])
    );
    let clk = controlled
        .iter()
        .find(|n| n.name == "CLK")
        .ok_or("missing CLK")?;
    let forbidden = timing::Waveforms::from([(clk.net, edges(&[(750 * ms, false)]))]);
    assert!(
        reopened
            .digital_steps(&library, &owner, &forbidden)
            .is_err()
    );
    assert!(!reopened.snapshot().modified);
    Ok(())
}

#[test]
fn installed_hc_half_adder_preserves_timing_and_step_inputs_with_a_vcc_supply() -> TestResult {
    let Some(home) = std::env::var_os("TIARA_TINA_HOME") else {
        return Ok(());
    };
    let library = crate::ComponentLibrary::at(Some(Path::new(&home)));
    let mut editor = Editor::default();
    editor.open(&Path::new(env!("TIARA_EXAMPLES")).join("HALFAVCC.TSC"))?;
    let original = editor.sheet.project_document();
    let file = TempMacro::new("hc-adder");
    export(&mut editor, &file.0)?;
    let mut reopened = Editor::default();
    reopened.open(&file.0)?;
    for ideal in [true, false] {
        let expected = checked_traces(&original, HC, ideal)?;
        assert_eq!(
            checked_traces(reopened.sheet.document(), HC, ideal)?,
            expected
        );
    }
    let owner = reopened.interactive_owner();
    let nodes = reopened.digital_steps(&library, &owner, &timing::Waveforms::new())?;
    let inputs = nodes
        .iter()
        .filter(|n| n.input)
        .map(|n| n.name.as_str())
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(inputs, ["Input_A", "Input_B"].into_iter().collect());
    let a = nodes
        .iter()
        .find(|n| n.name == "Input_A")
        .ok_or("missing A")?;
    let changes = timing::Waveforms::from([(a.net, edges(&[(0, false)]))]);
    let controlled = reopened.digital_step_page(&library, &owner, &changes, 0)?;
    let carry = controlled
        .nodes
        .iter()
        .find(|n| n.name == "Carry")
        .ok_or("missing Carry")?;
    assert_eq!(carry.edges, edges(&[(0, false)]));
    let sum = controlled
        .nodes
        .iter()
        .find(|n| n.name == "Sum")
        .ok_or("missing Sum")?;
    assert_eq!(
        sum.edges,
        edges(&[(0, false), (400_000_000 + HC.or_rise + HC.and_rise, true)])
    );
    assert!(!reopened.snapshot().modified);
    Ok(())
}

#[test]
fn installed_mixed_ls_and_hc_gate_draft_keeps_each_propagation_delay() -> TestResult {
    if std::env::var_os("TIARA_TINA_HOME").is_none() {
        return Ok(());
    }
    let mut editor = Editor::default();
    editor.open(&half_adder())?;
    let file = TempMacro::new("ls-hc-adder");
    export(&mut editor, &file.0)?;
    let mut record: serde_json::Value = serde_json::from_slice(&std::fs::read(&file.0)?)?;
    for row in record["digitalModels"]
        .as_array_mut()
        .ok_or("missing models")?
    {
        let Some(number) = row["model"]["data"]["number"].as_str() else {
            continue;
        };
        row["model"]["data"]["number"] = match number {
            "SN7404" => "SN74LS04",
            "SN7408" => "SN74LS08",
            "SN7432" => "SN74HC32",
            _ => return Err(format!("unexpected {number}").into()),
        }
        .into();
    }
    record["version"] = 20.into();
    std::fs::write(&file.0, serde_json::to_vec(&record)?)?;
    editor.open(&file.0)?;
    let mixed = AdderDelays {
        and_rise: 13_000,
        and_fall: 11_000,
        not_rise: 10_000,
        not_fall: 10_000,
        ..HC
    };
    let saved = TempMacro::new("ls-hc-reopened");
    export(&mut editor, &saved.0)?;
    let mut reopened = Editor::default();
    reopened.open(&saved.0)?;
    for ideal in [true, false] {
        let expected = checked_traces(editor.sheet.document(), mixed, ideal)?;
        assert_eq!(
            checked_traces(reopened.sheet.document(), mixed, ideal)?,
            expected
        );
    }
    Ok(())
}

// SHFT4 drives all four positive-edge LS74s through one LS04 inverter.
// Their sampling edges therefore follow each falling edge of CLK.
const MS: u64 = 1_000_000_000;

fn ten_hertz_until(end_ps: u64) -> Vec<Transition> {
    let half = 50 * MS;
    let mut rows = vec![(0, false)];
    let mut at = half;
    let mut high = true;
    while at <= end_ps {
        rows.push((at, high));
        at += half;
        high = !high;
    }
    edges(&rows)
}

fn check_inverted_shift(doc: &Document, ideal: bool) -> TestResult {
    let result = timing::analyze(doc, &|_| None, 1.8, ideal)?;
    let names: Vec<_> = result.lanes.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(names, ["D", "CLK", "PRE", "CLR", "Q1", "Q2", "Q3", "Q4"]);
    assert_eq!(lane(&result, "CLK")?, ten_hertz_until(result.end_ps));
    assert_eq!(lane(&result, "PRE")?, edges(&[(0, true)]));
    assert_eq!(
        lane(&result, "D")?,
        edges(&[
            (0, false),
            (250 * MS, true),
            (750 * MS, false),
            (1350 * MS, true)
        ])
    );
    assert_eq!(
        lane(&result, "CLR")?,
        edges(&[
            (0, false),
            (100 * MS, true),
            (400 * MS, false),
            (420 * MS, true)
        ])
    );
    let lag = |ps| if ideal { 0 } else { ps };
    // At 300 ms only Q1 has sampled high. The clear pulse at 400 ms
    // overrides the clock, so Q2 never sees that bit. Starting at 500 ms
    // three consecutive ones move through the register, then another
    // rising D at 1350 ms reaches Q1 on the 1400 ms clock.
    for stage in 0..4 {
        let mut expected = vec![(0, false)];
        let rise = lag(10_000 + 25_000);
        let fall = lag(10_000 + 30_000);
        if stage == 0 {
            expected.extend([(300 * MS + rise, true), (400 * MS + lag(30_000), false)]);
        }
        let offset = stage * 100 * MS;
        expected.extend([
            (500 * MS + offset + rise, true),
            (800 * MS + offset + fall, false),
            (1400 * MS + offset + rise, true),
        ]);
        let name = format!("Q{}", stage + 1);
        assert_eq!(
            lane(&result, &name)?,
            edges(&expected),
            "{name} ideal {ideal}"
        );
    }
    Ok(())
}

#[test]
fn shft4_replays_the_inverted_clock_clear_and_preset_after_export() -> TestResult {
    let Some(home) = std::env::var_os("TIARA_TINA_HOME") else {
        return Ok(());
    };
    let library = crate::ComponentLibrary::at(Some(Path::new(&home)));
    let mut editor = Editor::default();
    editor.open(&Path::new(env!("TIARA_EXAMPLES")).join("SHFT4.TSC"))?;
    let original = editor.sheet.project_document();
    let file = TempMacro::new("shft4");
    export(&mut editor, &file.0)?;
    let mut reopened = Editor::default();
    reopened.open(&file.0)?;
    for ideal in [true, false] {
        check_inverted_shift(&original, ideal)?;
        check_inverted_shift(reopened.sheet.document(), ideal)?;
    }
    let owner = reopened.interactive_owner();
    let nodes = reopened.digital_steps(&library, &owner, &timing::Waveforms::new())?;
    let net = |name: &str| {
        nodes
            .iter()
            .find(|n| n.name == name)
            .map(|n| n.net)
            .ok_or_else(|| format!("missing {name}"))
    };
    assert_eq!(nodes.iter().filter(|n| n.input).count(), 2);
    for fixed in ["PRE", "CLK"] {
        let forbidden = timing::Waveforms::from([(net(fixed)?, edges(&[(150 * MS, false)]))]);
        assert!(
            reopened
                .digital_steps(&library, &owner, &forbidden)
                .is_err()
        );
    }
    // Hold CLR low from 750 ms as three ones travel down the register.
    let edits = timing::Waveforms::from([(net("CLR")?, edges(&[(750 * MS, false)]))]);
    let page = reopened.digital_step_page(&library, &owner, &edits, 750 * MS + 30_000)?;
    for name in ["Q1", "Q2", "Q3", "Q4"] {
        let q = page
            .nodes
            .iter()
            .find(|n| n.name == name)
            .ok_or("missing Q")?;
        // Q4 has been low since startup. Only Q1 to Q3 fall on clear.
        let last_change = if name == "Q4" { 0 } else { 750 * MS + 30_000 };
        assert_eq!(q.edges, edges(&[(last_change, false)]), "{name}");
    }
    assert!(!reopened.snapshot().modified);
    Ok(())
}

#[test]
fn one_pin_reference_names_leave_counter_timing_and_input_roles_intact() -> TestResult {
    let Some(home) = std::env::var_os("TIARA_TINA_HOME") else {
        return Ok(());
    };
    let library = crate::ComponentLibrary::at(Some(Path::new(&home)));
    let mut editor = Editor::default();
    editor.open(&Path::new(env!("TIARA_EXAMPLES")).join("FPGA/counter/Binary_Counter.TSC"))?;
    let file = TempMacro::new("counter-references");
    export(&mut editor, &file.0)?;
    let mut record: serde_json::Value = serde_json::from_slice(&std::fs::read(&file.0)?)?;
    for row in record["digitalModels"]
        .as_array_mut()
        .ok_or("missing records")?
    {
        let reference = match row["model"]["type"].as_str() {
            Some("pulse") => "DGND",
            Some("clock") => "GND",
            _ => continue,
        };
        row["model"]["data"]["reference"] = reference.into();
    }
    record["version"] = 22.into();
    std::fs::write(&file.0, serde_json::to_vec(&record)?)?;
    let mut reopened = Editor::default();
    reopened.open(&file.0)?;
    let traces = |editor: &Editor| -> Result<BTreeMap<_, _>, String> {
        Ok(editor
            .digital_steps(
                &library,
                &editor.interactive_owner(),
                &timing::Waveforms::new(),
            )?
            .into_iter()
            .map(|n| (n.name, (n.input, n.edges)))
            .collect())
    };
    let expected = traces(&editor)?;
    let actual = traces(&reopened)?;
    for signal in ["PS", "CLK", "QA", "QB", "QC", "QD"] {
        let (input, edges) = actual.get(signal).ok_or("missing channel")?;
        assert_eq!(*input, signal == "PS");
        assert!(edges.len() >= 2, "{signal}");
        assert_eq!(actual[signal], expected[signal], "{signal}");
    }
    Ok(())
}
