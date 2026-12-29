use super::*;
use std::f64::consts::TAU;

#[test]
fn modulated_carrier_uses_circuit_settings_and_fresh_locals() -> Result<()> {
    let mut b = Bindings::default();
    b.variable("Carrier", 1e6, "Hz");
    b.variable("Depth", 0.5, "modulation");
    let program = SignalProgram::compile(
        "Function envelope(t); Begin envelope:=1+Depth*sin(2*pi*100k*t); End;
        Function Signal(t); Begin wC:=2*pi*Carrier; Signal:=sin(wC*t)*envelope(t); End;",
    )?;
    let points = program.preview(0., 2.5e-6, 10, &b, &AtomicBool::new(false))?;
    assert_eq!(points.len(), 11);
    for [t, y] in points {
        let expected = (TAU * 1e6 * t).sin() * 0.5_f64.mul_add((TAU * 1e5 * t).sin(), 1.);
        assert!((y - expected).abs() < 1e-12);
    }
    Ok(())
}

#[test]
fn reject_invalid_declarations_ranges_side_effects_and_partial_output() -> Result<()> {
    for source in [
        "t:=2",
        "Function Signal(x,y); Begin Signal:=1 End;",
        "Function Signal(t); Begin Signal:=t End; x:=5",
    ] {
        assert!(SignalProgram::compile(source).is_err());
    }
    let b = Bindings::default();
    let stop = AtomicBool::new(false);
    for body in [
        "Signal:=1/(1-t)",
        "Signal:=j",
        "Signal:=t; t=",
        "Draw(t,Curve)",
        "While 1 Do Signal:=0",
    ] {
        let source = format!("Function Signal(t); Begin {body}; End;");
        assert!(
            SignalProgram::compile(&source)?
                .preview(0., 1., 2, &b, &stop)
                .is_err()
        );
    }
    let program = SignalProgram::compile("Function Signal(t); Begin Signal:=t*t; End;")?;
    for (a, z, n) in [
        (-1., 1., 2),
        (0., 0., 1),
        (0., 1., 0),
        (0., 1., 1001),
        (0., f64::INFINITY, 2),
        (1., 1. + f64::EPSILON, 2),
    ] {
        assert!(program.preview(a, z, n, &b, &stop).is_err());
    }
    assert!(
        program
            .preview(0., 1., 1, &b, &AtomicBool::new(true))
            .is_err()
    );
    Ok(())
}
