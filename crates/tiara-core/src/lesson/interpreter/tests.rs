use super::*;
use std::sync::atomic::AtomicBool;

fn run(program: &str, ac: bool) -> Result<Output, String> {
    evaluate_bound(program, ac, &Bindings::default())
}

#[test]
fn named_results_use_the_captured_circuit_and_leave_no_globals() -> Result<(), String> {
    let mut bindings = Bindings::default();
    bindings.variable("V1", 10.0, "source");
    bindings.variable("R1", 1_000.0, "resistor");
    bindings.variable("R2", 3_000.0, "resistor");
    let draft = evaluate_bound(
        "{ Submit(99 [A]) }\ncurrent := V1 / (R1 + R2)\nResult(current [A])",
        false,
        &bindings,
    )?;
    assert!(!draft.submit);
    let Answer::Dc { value, unit } = draft.answer else {
        return Err("Missing DC draft.".into());
    };
    assert_eq!(unit, "A");
    assert!((value - 10.0 / 4_000.0).abs() < 1e-14);
    assert!(evaluate_bound("Submit(current [A])", false, &bindings).is_err());
    let changed = evaluate_bound("R1 := 5; Submit(R1 [Ohm])", false, &bindings)?;
    assert!(changed.submit);
    let untouched = evaluate_bound("Submit(R1 [Ohm])", false, &bindings)?;
    assert!(matches!(untouched.answer, Answer::Dc {value, ..} if (value - 1000.0).abs() < 1e-12));
    Ok(())
}

#[test]
fn ac_uses_peak_magnitude_and_converts_radians_and_degrees() -> Result<(), String> {
    let program = "z := 10 / (1+j)\nSubmit2(Abs(z) [V], Arc(z) [rad])";
    let submitted = run(program, true)?;
    assert!(submitted.submit);
    let Answer::Ac { value, unit, phase } = submitted.answer else {
        return Err("Missing AC submission.".into());
    };
    assert_eq!(unit, "V");
    assert!((value - 10.0 / 2.0_f64.sqrt()).abs() < 1e-12);
    assert!((phase + 45.0).abs() < 1e-12);
    for angle in ["°", "deg"] {
        let draft = run(&format!("result2(500 [mV], -90 [{angle}])"), true)?;
        assert!(!draft.submit);
        assert!(matches!(draft.answer, Answer::Ac {value, phase, ..}
            if (value - 0.5).abs() < 1e-12 && (phase + 90.0).abs() < 1e-12));
    }
    Ok(())
}

#[test]
fn scaled_units_keep_their_case_and_quantity() -> Result<(), String> {
    for (spelling, expected, base) in [
        ("mA", -1e-3, "A"),
        ("MA", -1e6, "A"),
        ("µF", -1e-6, "F"),
        ("uF", -1e-6, "F"),
        ("μH", -1e-6, "H"),
        ("kΩ", -1e3, "Ohm"),
        ("GHz", -1e9, "Hz"),
        ("W", -1.0, "W"),
    ] {
        let output = run(&format!("Submit(-1 [{spelling}])"), false)?;
        let Answer::Dc { value, unit } = output.answer else {
            return Err("Missing DC submission.".into());
        };
        assert_eq!(unit, base);
        assert!((value - expected).abs() < 1e-14);
    }
    Ok(())
}

#[test]
fn malformed_or_incomplete_runs_never_publish_an_answer() {
    for source in [
        "Submit(1)",
        "Submit(1 [])",
        "Submit(1 [a])",
        "Submit(1 [A V])",
        "Submit(1 [m A])",
        "Submit(1 [A]",
        "Submit(1 [A], 2 [A])",
        "Submit2(1 [V], 2 [deg])",
        "Submit(j [A])",
        "Submit(1e300 [TV])",
        "Submit(no_such_variable [V])",
        "Submit(1 [V]); Submit(2 [V])",
        "Submit(1 [V]); bad := 1/0",
        "Print 1; V1 = [Submit(1)]",
        "Function trick(a); Begin Submit(1 [V]); trick := a End; trick(1)",
        "if 0 then Submit(1 [A])",
    ] {
        assert!(run(source, false).is_err(), "{source}");
    }
    for source in [
        "Result(1 [A])",
        "Submit2(1 [A], 0 [s])",
        "Submit2(-1 [A], 0 [deg])",
        "Submit2(1 [A], j [deg])",
        "Submit2(1 [A], 1e308 [rad])",
        "Submit2(1 [A])",
    ] {
        assert!(run(source, true).is_err(), "{source}");
    }
}

#[test]
fn assessment_preserves_ordinary_interpreter_semantics_and_budgets() -> Result<(), String> {
    let value = run(
        "sumv := 0; for n := 1 to 5 do sumv := sumv + n; if sumv > 0 then Submit(sumv [V])",
        false,
    )?;
    assert!(matches!(value.answer, Answer::Dc {value, ..} if (value - 15.0).abs() < 1e-12));
    assert!(run("while 1 do x := 1; Result(1 [V])", false).is_err());
    assert!(run(&" ".repeat(65_537), false).is_err());
    let normal = |source| crate::interpreter::run(source, false, &AtomicBool::new(false));
    assert!(normal("Submit(1 [V])").is_err());
    assert_eq!(
        normal("Function result(x); Begin result := 2*x End; result(3)"),
        Ok("6".into())
    );
    Ok(())
}
