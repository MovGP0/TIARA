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

// Propagation delays of the saved TTL models, as documented beside the timing
// model (UGATE TPLHTY and TPHLTY in the half-adder SPICE deck): SN7408 AND,
// SN7404 inverter and SN7432 OR. Rise is low to high, fall is high to low.
const AND_RISE_PS: u64 = 27_000;
const AND_FALL_PS: u64 = 19_000;
const NOT_RISE_PS: u64 = 22_000;
const NOT_FALL_PS: u64 = 15_000;
const OR_RISE_PS: u64 = 15_000;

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
            (second + lag(AND_RISE_PS), true),
            (third + lag(AND_FALL_PS), false),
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
            (first + lag(OR_RISE_PS) + lag(AND_RISE_PS), true),
            (
                second + lag(AND_RISE_PS) + lag(NOT_FALL_PS) + lag(AND_FALL_PS),
                false
            ),
            (
                third + lag(AND_FALL_PS) + lag(NOT_RISE_PS) + lag(AND_RISE_PS),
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
        let expected = checked_traces(&original, ideal)?;
        assert_eq!(checked_traces(reopened.sheet.document(), ideal)?, expected);
    }
    Ok(())
}
