use super::*;
use crate::editor::{Edit, Editor};
use tiara_circuit::schematic_document::{Pin, Point, WireKind};

fn rc_editor() -> Editor {
    rc_parts("R", "1k", "C", "1u")
}

fn rc_parts(top: &str, top_value: &str, bottom: &str, bottom_value: &str) -> Editor {
    let mut editor = Editor::default();
    for y in [16, 0, 8] {
        editor
            .sheet
            .draw_wire(Point::new(0, y), Point::new(12, y), WireKind::Wire);
    }
    for (kind, value, at, pins) in [
        (
            top,
            top_value,
            Point::new(0, 0),
            vec![
                Pin::new("1", Point::new(0, 0)),
                Pin::new("2", Point::new(0, 8)),
            ],
        ),
        (
            bottom,
            bottom_value,
            Point::new(0, 8),
            vec![
                Pin::new("1", Point::new(0, 0)),
                Pin::new("2", Point::new(0, 8)),
            ],
        ),
        (
            "V",
            "9",
            Point::new(12, 0),
            vec![
                Pin::new("1", Point::new(0, 0)),
                Pin::new("2", Point::new(0, 16)),
            ],
        ),
        (
            "GND",
            "",
            Point::new(0, 16),
            vec![Pin::new("1", Point::new(0, 0))],
        ),
    ] {
        let id = editor.sheet.place_pinned(kind, at, pins);
        editor.sheet.set_value(id, value);
    }
    editor.sheet.mark_saved();
    editor
}

#[test]
fn symbolic_response_keeps_the_previous_equation_on_changed_targets_and_bad_models()
-> Result<(), String> {
    let mut editor = rc_editor();
    let result = editor.prepare_symbolic_transient()?.execute()?;
    let report = editor.finish_symbolic_transfer(result)?;
    assert!(report.text.starts_with("TR Result"));
    assert!(
        report.expression.contains("exp(-1000 * t)"),
        "{}",
        report.expression
    );
    assert_eq!(
        editor.analysis_status().repeat_symbolic,
        Some("symbolicTransient")
    );
    let pending = editor.prepare_symbolic_dc()?.execute()?;
    let id = editor.sheet.document().parts()[0].id.number();
    editor.set_optimization_target(Some(id))?;
    assert!(editor.finish_symbolic_transfer(pending).is_err());
    assert!(editor.current_symbolic_expression().is_none());
    editor.set_optimization_target(None)?;
    assert_eq!(
        editor.current_symbolic_expression(),
        Some(report.expression)
    );
    for prepare in [
        Editor::prepare_symbolic_dc,
        Editor::prepare_semi_symbolic_dc,
        Editor::prepare_symbolic_transient,
    ] {
        let mut pending = prepare(&editor)?;
        pending.netlist.lines.push("D1 2 0 diode".into());
        assert!(pending.execute().unwrap_err().contains("D1"));
        assert_eq!(
            editor.symbolic_result().ok_or("missing previous")?.text,
            report.text
        );
    }
    Ok(())
}

fn run(editor: &mut Editor) -> Result<SymbolicReport, String> {
    let completed = editor.prepare_symbolic_transfer()?.execute()?;
    editor.finish_symbolic_transfer(completed)
}

fn at(report: &SymbolicReport, omega: f64) -> (f64, f64) {
    let SymbolicEquation::Polynomial {
        numerator,
        denominator,
    } = &report.equation
    else {
        panic!("Expected polynomial coefficients");
    };
    let (a, b) = Polynomial(numerator.clone()).at(0.0, omega);
    let (c, d) = Polynomial(denominator.clone()).at(0.0, omega);
    let norm = c.mul_add(c, d * d);
    (a.mul_add(c, b * d) / norm, b.mul_add(c, -a * d) / norm)
}

#[test]
fn semi_symbolic_rc_response_matches_the_independently_derived_time_constant() -> Result<(), String>
{
    let mut editor = rc_editor();
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    let numeric = serde_json::to_value(editor.analysis_status()).unwrap();
    let report = run(&mut editor)?;
    assert_eq!(report.node, "2");
    assert_eq!(report.excitation, "V1");
    assert!(report.text.contains("V(2) / V1 ="));
    for omega in [1.0_f64, 100.0, 1000.0, 10_000.0] {
        let product = omega * 1000.0 * 1e-6;
        let expected_real = 1.0 / f64::mul_add(product, product, 1.0);
        let expected_imaginary = -product / f64::mul_add(product, product, 1.0);
        let (real, imaginary) = at(&report, omega);
        assert!((real - expected_real).abs() < 1e-9, "{omega}: {real}");
        assert!(
            (imaginary - expected_imaginary).abs() < 1e-9,
            "{omega}: {imaginary}"
        );
    }
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    assert_eq!(
        serde_json::to_value(editor.analysis_status()).unwrap(),
        numeric
    );
    assert!(editor.symbolic_result_is_current());
    Ok(())
}

#[test]
fn target_node_overrides_fallback_and_plain_selection_does_not_choose_the_output()
-> Result<(), String> {
    let mut editor = rc_editor();
    let resistor = editor.sheet.document().parts()[0].id;
    editor.set_optimization_target(Some(resistor.number()))?;
    editor.edit(Edit::SelectAll {})?;
    let input = run(&mut editor)?;
    assert_eq!(input.node, "1");
    assert!((at(&input, 1000.0).0 - 1.0).abs() < 1e-9);
    editor.set_optimization_target(None)?;
    assert_eq!(run(&mut editor)?.node, "2");
    Ok(())
}

#[test]
fn divider_transfer_is_a_resistance_ratio_independent_of_source_voltage() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.example();
    let report = run(&mut editor)?;
    assert!((at(&report, 10.0).0 - 1000.0 / (1000.0 + 1000.0)).abs() < 1e-9);
    let source = editor
        .sheet
        .document()
        .parts()
        .iter()
        .find(|part| part.kind == "V")
        .ok_or("Source")?
        .id;
    editor.edit(Edit::Value {
        id: source.number(),
        value: "25".into(),
    })?;
    let repeated = run(&mut editor)?;
    assert!((at(&repeated, 10.0).0 - 1000.0 / (1000.0 + 1000.0)).abs() < 1e-9);
    Ok(())
}

#[test]
fn stale_circuit_or_target_completion_keeps_the_previous_successful_report() -> Result<(), String> {
    let mut editor = rc_editor();
    let old = run(&mut editor)?.text;
    let completed = editor.prepare_symbolic_transfer()?.execute()?;
    let resistor = editor.sheet.document().parts()[0].id;
    editor.set_optimization_target(Some(resistor.number()))?;
    assert!(
        editor
            .finish_symbolic_transfer(completed)
            .unwrap_err()
            .contains("target changed")
    );
    assert_eq!(editor.symbolic_result().ok_or("Previous report")?.text, old);
    editor.set_optimization_target(None)?;
    let completed = editor.prepare_symbolic_transfer()?.execute()?;
    editor.edit(Edit::SelectAll {})?;
    assert!(editor.finish_symbolic_transfer(completed).is_ok());
    let completed = editor.prepare_symbolic_transfer()?.execute()?;
    editor.edit(Edit::Move { dx: 1, dy: 0 })?;
    assert!(editor.finish_symbolic_transfer(completed).is_err());
    assert_eq!(editor.symbolic_result().ok_or("Retained report")?.text, old);
    assert!(!editor.symbolic_result_is_current());
    editor.new_document();
    assert!(editor.symbolic_result().is_none());
    Ok(())
}

#[test]
fn identical_macro_bodies_cannot_accept_each_others_symbolic_results() -> Result<(), String> {
    let body = rc_editor().sheet.project_document();
    let mut editor = Editor::default();
    let first = editor.sheet.place("Macro", Point::new(0, 0));
    let second = editor.sheet.place("Macro", Point::new(20, 0));
    editor.sheet.set_macro_body(first, body.clone());
    editor.sheet.set_macro_body(second, body);
    editor.sheet.select(first, false);
    editor.enter_macro_scope()?;
    let completed = editor.prepare_symbolic_transfer()?.execute()?;
    editor.leave_macro_scope()?;
    editor.sheet.select(second, false);
    editor.enter_macro_scope()?;
    assert!(editor.finish_symbolic_transfer(completed).is_err());
    assert!(editor.symbolic_result().is_none());
    Ok(())
}

#[test]
fn unsupported_excitation_parts_and_native_identity_are_refused_by_name() -> Result<(), String> {
    let mut editor = rc_editor();
    let source = editor
        .sheet
        .document()
        .parts()
        .iter()
        .find(|part| part.kind == "V")
        .ok_or("Source")?
        .id;
    editor.sheet.select(source, false);
    editor.sheet.delete_selection();
    assert!(
        editor
            .prepare_symbolic_transfer()
            .unwrap_err()
            .contains("voltage source")
    );
    let mut editor = rc_editor();
    let diode = editor.sheet.place_pinned(
        "D",
        Point::new(0, 8),
        vec![
            Pin::new("1", Point::new(0, 0)),
            Pin::new("2", Point::new(0, 8)),
        ],
    );
    editor.sheet.set_value(diode, "D");
    assert!(
        editor
            .prepare_symbolic_transfer()
            .unwrap_err()
            .contains("diode model")
    );
    let mut editor = rc_editor();
    let part = editor.sheet.document().parts()[0].clone();
    let mut saved = serde_json::to_value(editor.sheet.document()).unwrap();
    saved["native_classes"] = serde_json::json!([[part.id.number(), 0x20a]]);
    editor.sheet =
        tiara_circuit::schematic_document::Sheet::holding(serde_json::from_value(saved).unwrap());
    assert!(
        editor
            .prepare_symbolic_transfer()
            .unwrap_err()
            .contains("native component")
    );
    Ok(())
}

#[test]
fn non_finite_or_zero_denominator_results_cannot_be_presented() {
    for ratio in [
        Ratio {
            above: Polynomial::of(f64::INFINITY),
            below: Polynomial::of(1.0),
        },
        Ratio {
            above: Polynomial::of(1.0),
            below: Polynomial::of(f64::NAN),
        },
        Ratio {
            above: Polynomial::of(1.0),
            below: Polynomial::zero(),
        },
    ] {
        assert!(report_of("2".into(), "V1".into(), Vec::new(), ratio).is_err());
    }
}

#[test]
fn reopening_the_same_unchanged_project_cannot_accept_an_earlier_document_result()
-> Result<(), String> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
        "../../../.temp/symbolic-reopen-{}.tsm",
        std::process::id()
    ));
    let mut editor = rc_editor();
    editor.save(&path)?;
    run(&mut editor)?;
    let completed = editor.prepare_symbolic_transfer()?.execute()?;
    let before = editor.sheet.project_document();
    editor.open(&path)?;
    assert!(before.same_contents(&editor.sheet.project_document()));
    assert!(editor.symbolic_result().is_none());
    assert!(editor.finish_symbolic_transfer(completed).is_err());
    assert!(editor.symbolic_result().is_none());
    std::fs::remove_file(path).map_err(|error| error.to_string())?;
    Ok(())
}

fn poles(editor: &mut Editor) -> Result<SymbolicReport, String> {
    let completed = editor.prepare_poles_and_zeros()?.execute()?;
    editor.finish_symbolic_transfer(completed)
}

#[test]
fn rc_poles_and_high_pass_zero_follow_the_time_constant() -> Result<(), String> {
    for mut editor in vec![rc_editor(), rc_parts("C", "1u", "R", "1k")] {
        let high_pass = editor.sheet.document().parts()[0].kind == "C";
        let before = serde_json::to_value(editor.snapshot()).unwrap();
        let result = poles(&mut editor)?;
        let found = result.poles.ok_or("Poles")?;
        let zeros = result.zeros.ok_or("Zeros")?;
        assert_eq!(found.len(), 1);
        let expected = -1.0 / (1000.0 * 1e-6_f64);
        assert!((found[0].real - expected).abs() < expected.abs() * 1e-4);
        assert!(found[0].imaginary.abs() < expected.abs() * 1e-4);
        assert_eq!(zeros.len(), usize::from(high_pass));
        if high_pass {
            assert!(zeros[0].real.abs() < 1e-9 && zeros[0].imaginary.abs() < 1e-9);
        }
        assert!(result.text.contains("Poles and Zeros") && result.text.contains("[1/s]"));
        assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    }
    Ok(())
}

#[test]
fn a_resistor_divider_has_no_poles_or_zeros() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.example();
    let result = poles(&mut editor)?;
    assert!(result.poles.ok_or("Poles")?.is_empty());
    assert!(result.zeros.ok_or("Zeros")?.is_empty());
    assert!(result.text.contains("Poles: none") && result.text.contains("Zeros: none"));
    Ok(())
}

fn rlc_editor() -> Editor {
    let mut editor = Editor::default();
    for y in [24, 0, 8, 16] {
        editor
            .sheet
            .draw_wire(Point::new(0, y), Point::new(20, y), WireKind::Wire);
    }
    for (kind, value, y) in [("R", "10", 0), ("L", "1m", 8), ("C", "1u", 16)] {
        let id = editor.sheet.place_pinned(
            kind,
            Point::new(0, y),
            vec![
                Pin::new("1", Point::new(0, 0)),
                Pin::new("2", Point::new(0, 8)),
            ],
        );
        editor.sheet.set_value(id, value);
    }
    editor.sheet.place_pinned_with_value(
        "V",
        Point::new(20, 0),
        vec![
            Pin::new("1", Point::new(0, 0)),
            Pin::new("2", Point::new(0, 24)),
        ],
        "1",
    );
    editor.sheet.place_pinned(
        "GND",
        Point::new(0, 24),
        vec![Pin::new("1", Point::new(0, 0))],
    );
    editor
}

#[test]
fn rlc_poles_match_the_independently_derived_damped_conjugate_pair() -> Result<(), String> {
    let result = poles(&mut rlc_editor())?;
    let found = result.poles.ok_or("RLC poles")?;
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(result.zeros.ok_or("RLC zeros")?.is_empty());
    let expected_real = -10.0_f64 / (2.0 * 1e-3);
    let expected_imaginary = expected_real
        .mul_add(-expected_real, 1.0 / (1e-3 * 1e-6))
        .sqrt();
    for pole in &found {
        assert!(
            (pole.real - expected_real).abs() < expected_real.abs() * 1e-3,
            "{found:?}"
        );
        assert!(
            (pole.imaginary.abs() - expected_imaginary).abs() < expected_imaginary * 1e-3,
            "{found:?}"
        );
    }
    assert!(found[0].imaginary * found[1].imaginary < 0.0);
    Ok(())
}

#[test]
fn stale_pole_results_and_non_finite_roots_cannot_replace_a_successful_report() -> Result<(), String>
{
    let mut editor = rc_editor();
    let old = run(&mut editor)?.text;
    let completed = editor.prepare_poles_and_zeros()?.execute()?;
    let id = editor.sheet.document().parts()[0].id;
    editor.set_optimization_target(Some(id.number()))?;
    assert!(editor.finish_symbolic_transfer(completed).is_err());
    assert_eq!(editor.symbolic_result().ok_or("Previous report")?.text, old);
    for root in [
        symbolic::Root {
            real: f64::INFINITY,
            imaginary: 0.0,
        },
        symbolic::Root {
            real: 0.0,
            imaginary: f64::NAN,
        },
    ] {
        assert!(root_values(vec![root]).is_err());
    }
    Ok(())
}

fn named(editor: &mut Editor) -> Result<SymbolicReport, String> {
    let completed = editor.prepare_algebraic_transfer()?.execute()?;
    editor.finish_symbolic_transfer(completed)
}

fn named_at(report: &SymbolicReport, values: &[(&str, f64)]) -> f64 {
    let SymbolicEquation::Multivariate {
        numerator,
        denominator,
        ..
    } = &report.equation
    else {
        panic!("Expected component names in the equation");
    };
    // Evaluate the DTO terms, independently of the core algebra implementation.
    let expression = |terms: &[SymbolicTerm]| {
        terms
            .iter()
            .map(|term| {
                term.powers
                    .iter()
                    .fold(term.factor, |product, (name, power)| {
                        let value = values.iter().find(|(key, _)| *key == name).unwrap().1;
                        product * value.powi(i32::try_from(*power).unwrap())
                    })
            })
            .sum::<f64>()
    };
    expression(numerator) / expression(denominator)
}

#[test]
fn fully_symbolic_rc_keeps_names_and_allows_independent_value_substitution() -> Result<(), String> {
    let mut editor = rc_editor();
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    let numeric = serde_json::to_value(editor.analysis_status()).unwrap();
    let report = named(&mut editor)?;
    let encoded = serde_json::to_value(&report).unwrap();
    assert_eq!(encoded["equationType"], "multivariate");
    assert_eq!(encoded["symbols"], serde_json::json!(["C1", "R1", "s"]));
    assert!(report.text.contains("Fully symbolic AC transfer") && report.text.contains("R1"));
    assert_eq!(report.node, "2");
    assert_eq!(report.excitation, "V1");
    assert!(report.poles.is_none());
    for (r, c) in [(2200.0, 4.7e-6), (47.0, 220e-9), (1e6, 1e-9)] {
        for s in [0.01_f64, 10.0, 1000.0] {
            let expected = 1.0 / (s * r).mul_add(c, 1.0);
            let actual = named_at(&report, &[("R1", r), ("C1", c), ("s", s)]);
            assert!((actual - expected).abs() < 1e-9, "{actual} vs {expected}");
        }
    }
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    assert_eq!(
        serde_json::to_value(editor.analysis_status()).unwrap(),
        numeric
    );
    let resistor = editor.sheet.document().parts()[0].id;
    editor.edit(Edit::Value {
        id: resistor.number(),
        value: "10k".into(),
    })?;
    let changed = named(&mut editor)?;
    assert_eq!(
        serde_json::to_value(changed.equation).unwrap(),
        serde_json::to_value(report.equation).unwrap()
    );
    Ok(())
}

#[test]
fn fully_symbolic_divider_and_rlc_match_derived_formulas() -> Result<(), String> {
    let divider = named(&mut rc_parts("R", "1k", "R", "2k"))?;
    for (top, bottom) in [(2200.0, 4700.0), (47.0, 100.0), (1e6, 220.0)] {
        let actual = named_at(&divider, &[("R1", top), ("R2", bottom)]);
        assert!((actual - bottom / (top + bottom)).abs() < 1e-9);
    }
    let rlc = named(&mut rlc_editor())?;
    for (r, l, c) in [(10.0, 1e-3, 1e-6), (47.0, 2.2e-3, 4.7e-6)] {
        for s in [1.0_f64, 100.0, 10_000.0] {
            let expected = 1.0 / (s * s * l).mul_add(c, (s * r).mul_add(c, 1.0));
            let actual = named_at(&rlc, &[("R1", r), ("L1", l), ("C1", c), ("s", s)]);
            assert!((actual - expected).abs() < 1e-9, "{actual} vs {expected}");
        }
    }
    Ok(())
}

#[test]
fn fully_symbolic_target_and_context_boundaries_retain_the_previous_report() -> Result<(), String> {
    let mut editor = rc_editor();
    let resistor = editor.sheet.document().parts()[0].id;
    editor.set_optimization_target(Some(resistor.number()))?;
    editor.edit(Edit::SelectAll {})?;
    let input = named(&mut editor)?;
    assert_eq!(input.node, "1");
    assert!((named_at(&input, &[("R1", 100.0), ("C1", 2e-6), ("s", 10.0)]) - 1.0).abs() < 1e-9);
    let completed = editor.prepare_algebraic_transfer()?.execute()?;
    editor.set_optimization_target(None)?;
    assert!(editor.finish_symbolic_transfer(completed).is_err());
    assert_eq!(editor.symbolic_result().unwrap().text, input.text);
    let output = named(&mut editor)?;
    assert_eq!(output.node, "2");
    let completed = editor.prepare_algebraic_transfer()?.execute()?;
    editor.edit(Edit::SelectAll {})?;
    assert!(editor.finish_symbolic_transfer(completed).is_ok());
    let completed = editor.prepare_algebraic_transfer()?.execute()?;
    editor.edit(Edit::Move { dx: 1, dy: 0 })?;
    assert!(editor.finish_symbolic_transfer(completed).is_err());
    assert_eq!(editor.symbolic_result().unwrap().text, output.text);
    let body = rc_editor().sheet.project_document();
    editor.new_document();
    let first = editor.sheet.place("Macro", Point::new(0, 0));
    let second = editor.sheet.place("Macro", Point::new(20, 0));
    editor.sheet.set_macro_body(first, body.clone());
    editor.sheet.set_macro_body(second, body);
    editor.sheet.select(first, false);
    editor.enter_macro_scope()?;
    let completed = editor.prepare_algebraic_transfer()?.execute()?;
    editor.leave_macro_scope()?;
    editor.sheet.select(second, false);
    editor.enter_macro_scope()?;
    assert!(editor.finish_symbolic_transfer(completed).is_err());
    assert!(editor.symbolic_result().is_none());
    Ok(())
}

#[test]
fn fully_symbolic_errors_keep_named_unsupported_and_complexity_refusals() -> Result<(), String> {
    let mut editor = rc_parts("R", "1k", "D", "D");
    assert!(
        editor
            .prepare_algebraic_transfer()
            .unwrap_err()
            .contains("diode model")
    );
    editor = rc_editor();
    let mut prepared = editor.prepare_algebraic_transfer()?;
    prepared.netlist.lines = vec!["V1 1 0 1".into()];
    for at in 1..40 {
        prepared
            .netlist
            .lines
            .push(format!("R{at} {at} {} 1k", at + 1));
        prepared
            .netlist
            .lines
            .push(format!("C{at} {} 0 1u", at + 1));
    }
    prepared.netlist.lines.push("R99 40 0 1k".into());
    assert!(prepared.execute().unwrap_err().contains("fully symbolic"));
    for ratio in [
        algebra::Ratio {
            above: algebra::Expression::of(f64::INFINITY),
            below: algebra::Expression::of(1.0),
        },
        algebra::Ratio {
            above: algebra::Expression::of(1.0),
            below: algebra::Expression::zero(),
        },
    ] {
        assert!(algebraic_report_of("2".into(), "V1".into(), Vec::new(), ratio).is_err());
    }
    let numeric = run(&mut editor)?;
    assert_eq!(
        serde_json::to_value(numeric).unwrap()["equationType"],
        "polynomial"
    );
    Ok(())
}

#[test]
fn reopened_identical_document_cannot_receive_an_old_fully_symbolic_result() -> Result<(), String> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
        "../../../.temp/algebraic-reopen-{}.tsm",
        std::process::id()
    ));
    let mut editor = rc_editor();
    editor.save(&path)?;
    named(&mut editor)?;
    let completed = editor.prepare_algebraic_transfer()?.execute()?;
    editor.open(&path)?;
    assert!(editor.finish_symbolic_transfer(completed).is_err());
    assert!(editor.symbolic_result().is_none());
    std::fs::remove_file(path).map_err(|error| error.to_string())?;
    Ok(())
}

#[test]
fn equation_editor_can_copy_only_a_current_symbolic_expression() -> Result<(), String> {
    let mut editor = rc_editor();
    assert!(editor.current_symbolic_expression().is_none());
    for prepare in [
        Editor::prepare_symbolic_transfer,
        Editor::prepare_algebraic_transfer,
        Editor::prepare_poles_and_zeros,
    ] {
        let before = serde_json::to_value(editor.snapshot()).unwrap();
        let completed = prepare(&editor)?.execute()?;
        let report = editor.finish_symbolic_transfer(completed)?;
        assert!(report.expression.starts_with("V(2) / V1 = "));
        assert_eq!(
            editor.current_symbolic_expression(),
            Some(report.expression.clone())
        );
        assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
        let id = editor.sheet.document().parts()[0].id;
        editor.set_optimization_target(Some(id.number()))?;
        assert!(editor.current_symbolic_expression().is_none());
        assert_eq!(
            editor.symbolic_result().unwrap().expression,
            report.expression
        );
        editor.set_optimization_target(None)?;
        assert!(editor.current_symbolic_expression().is_some());
        editor.edit(Edit::SelectAll {})?;
        assert!(editor.current_symbolic_expression().is_some());
        editor.edit(Edit::Move { dx: 1, dy: 0 })?;
        assert!(editor.current_symbolic_expression().is_none());
        editor.edit(Edit::Undo {})?;
    }
    editor.new_document();
    assert!(editor.current_symbolic_expression().is_none());
    Ok(())
}
