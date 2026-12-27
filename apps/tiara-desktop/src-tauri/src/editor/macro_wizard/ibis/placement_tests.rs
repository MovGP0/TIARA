use super::*;
use std::fs;
use tiara_circuit::schematic_document::{Pin, Point, WireKind};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

/// Exercise the actual embedded macro and its private node bindings after
/// the original IBIS file has been removed. V1 drives SIG or the 50 Ω load.
fn place(
    kind: &str,
    component: &str,
    number: &str,
    model: &str,
    levels: &[(&str, &str)],
) -> TestResult<Editor> {
    let path = std::env::temp_dir().join(format!("tiara-{model}-{}.ibs", std::process::id()));
    let dest = path.with_extension("tsm");
    let fixture = Path::new(env!("TIARA_TEST_FIXTURES")).join(format!("IBIS/{kind}.ibs"));
    fs::copy(fixture, &path)?;
    let mut editor = Editor::default();
    let ground = Point::new(-40, 0);
    editor
        .sheet
        .draw_wire(ground, ground.moved(2, 0), WireKind::Wire);
    editor
        .sheet
        .place_pinned("GND", ground, vec![Pin::new("0", Point::default())]);
    let ctx = editor.wizard_context(&editor.interactive_owner())?;
    let draft = editor.start_ibis(ctx, Loaded::read(&path)?)?;
    let spec = Selection {
        token: draft.token,
        component: component.into(),
        pin: number.into(),
        model: model.into(),
        corner: Process::Typical,
    };
    let details = serde_json::to_value(editor.inspect_ibis(&spec)?)?;
    if kind == "io" {
        assert_eq!(details["kind"], "driver");
        assert_eq!(details["bidirectional"], true);
        assert_eq!(details["inputLow"], 0.8);
        assert_eq!(details["inputHigh"], 2.);
        assert_eq!(details["enableActiveHigh"], true);
    } else {
        assert_eq!(details["kind"], kind);
    }
    editor.stage_ibis(&spec)?;
    editor.place_wizard(&spec.token, Point::default())?;
    let positions: Vec<_> = editor
        .sheet
        .document()
        .parts()
        .last()
        .ok_or("missing device")?
        .pin_places()
        .into_iter()
        .map(|(name, at)| (name.to_owned(), at))
        .collect();
    assert_eq!(positions.len(), levels.len());
    for ((name, at), &(expected, value)) in positions.into_iter().zip(levels) {
        assert_eq!(name, expected);
        editor.sheet.draw_wire(at, at.moved(1, 0), WireKind::Wire);
        let source = if name == "SIG" && matches!(kind, "driver" | "io") {
            let load = Point::new(-30, 20);
            editor
                .sheet
                .draw_wire(load, load.moved(1, 0), WireKind::Wire);
            editor.sheet.place_pinned_with_value(
                "R",
                Point::default(),
                vec![Pin::new("1", at), Pin::new("2", load)],
                "50",
            );
            load
        } else {
            at
        };
        editor.sheet.place_pinned_with_value(
            "V",
            Point::default(),
            vec![Pin::new("+", source), Pin::new("-", ground)],
            value,
        );
    }
    let deck = editor.netlist();
    editor.save(&dest)?;
    fs::remove_file(path)?;
    let mut fresh = Editor::default();
    fresh.open(&dest)?;
    fs::remove_file(dest)?;
    assert_eq!(fresh.netlist(), deck);
    Ok(fresh)
}

fn current(editor: &Editor, expected: f64) -> TestResult {
    // Operating-point display text rounds to six places. Compare the
    // unrounded branch current to the independent circuit calculation.
    let net = tiara_circuit::spice_netlist::of(editor.sheet.document(), "IBIS load");
    assert!(net.wanting.is_empty(), "{:?}", net.wanting);
    let point = tiara_core::dc_solver::operating_point(&net).map_err(|why| why.to_string())?;
    let actual = point.column("I(V1)").ok_or("missing current")?[0];
    assert!((actual - expected).abs() < 1e-10, "{actual} vs {expected}");
    Ok(())
}

#[test]
fn split_and_package_only_terminators_preserve_bias() -> TestResult {
    let term = place(
        "terminator",
        "Line",
        "1",
        "Split",
        &[("SIG", "1.02"), ("LO", "0"), ("HI", "3")],
    )?;
    // At 1 V on the die, the 100 Ω and 200 Ω branches cancel. The
    // 10 mA clamp current drops a further 20 mV across the pin.
    current(&term, -0.01)?;
    let pad = place(
        "terminator",
        "Line",
        "2",
        "TERM",
        &[("SIG", "1.02"), ("LO", "0")],
    )?;
    current(&pad, 0.)
}

#[test]
fn three_state_driver_releases_and_reacquires_a_biased_bus() -> TestResult {
    let mut editor = place(
        "driver",
        "Demo",
        "2",
        "TRI",
        &[
            ("SIG", "1"),
            ("LO", "0"),
            ("HI", "3"),
            ("DATA", "1"),
            ("EN", "1"),
        ],
    )?;
    current(&editor, 0.)?;
    // A 50 Ω driver and 50 Ω load to 1 V are in series while enabled.
    for (name, value, amps) in [("V5", "0", 0.02), ("V4", "0", -0.01), ("V5", "1", 0.)] {
        let id = editor.sheet.part_called(name).ok_or("missing control")?;
        editor.sheet.set_value(id, value);
        current(&editor, amps)?;
    }
    Ok(())
}

#[test]
fn output_rises_and_falls_into_a_fifty_ohm_load() -> TestResult {
    use crate::editor::analysis::AnalysisRequest;
    use tiara_simulation::analysis_request::TransientSettings;
    let mut editor = place(
        "driver",
        "Demo",
        "1",
        "TX",
        &[("SIG", "0"), ("LO", "0"), ("HI", "3"), ("DATA", "0")],
    )?;
    let id = editor.sheet.part_called("V4").ok_or("missing DATA")?;
    editor
        .sheet
        .set_value(id, "PWL(0 0 1n 0 1.01n 1 11n 1 11.01n 0 30n 0)");
    let run = editor
        .prepare_analysis(AnalysisRequest::Transient {
            settings: TransientSettings {
                end_display: "30n".into(),
                ..Default::default()
            },
        })?
        .execute_with_fallback(|_, why| Err(why.to_owned()))?;
    let current = run
        .table
        .columns
        .iter()
        .position(|key| key == "I(V1)")
        .ok_or("no load current")?;
    // With equal resistances the final current is 3 V / 100 Ω.
    // Verify both exponential edges, allowing a single time step of error.
    for (index, expected) in [
        (0, 0.),
        (67, 0.03 * (1. - (-1_f64).exp())),
        (333, 0.03),
        (433, 0.03 * (-1_f64).exp()),
        (1000, 0.),
    ] {
        assert!(
            (run.table.rows[index][current] - expected).abs() < 0.001,
            "sample {index}: {} vs {expected}",
            run.table.rows[index][current]
        );
    }
    Ok(())
}

#[test]
fn same_io_pin_changes_direction_without_losing_its_package() -> TestResult {
    let mut editor = place(
        "io",
        "Demo",
        "1",
        "IO",
        &[
            ("SIG", "1"),
            ("LO", "0"),
            ("HI", "3"),
            ("DATA", "1"),
            ("EN", "0"),
        ],
    )?;
    current(&editor, 0.)?;
    // The series path includes the same 10 Ω package in both directions.
    for (name, value, amps) in [
        ("V5", "1", 2. / 110.),
        ("V4", "0", -1. / 110.),
        ("V5", "0", 0.),
    ] {
        let id = editor
            .sheet
            .part_called(name)
            .ok_or("missing I/O control")?;
        editor.sheet.set_value(id, value);
        current(&editor, amps)?;
    }
    Ok(())
}
