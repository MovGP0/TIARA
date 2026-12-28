use crate::interpreter::{Diagnostic, Drawing, Options, Projection, run, run_with_options};
use std::f64::consts::PI;
use std::sync::atomic::AtomicBool;

fn program(source: &str) -> Result<String, Diagnostic> {
    run(source, false, &AtomicBool::new(false))
}

fn check(value: &str, expected: f64, tolerance: f64) {
    assert!(
        value
            .parse::<f64>()
            .is_ok_and(|v| (v - expected).abs() <= tolerance),
        "Expected {expected} ± {tolerance}, received {value}"
    );
}

#[test]
fn evaluates_the_documented_derivative_and_antiderivative() -> Result<(), Diagnostic> {
    let evaluate = |source| run(source, true, &AtomicBool::new(false));
    check(&evaluate("D(sin(0))")?, 1.0, 0.000_017);
    check(&evaluate("Sum(sin(pi))")?, 2.0, 2.0e-8);
    check(&evaluate("Sum(sqr(-3))")?, -9.0, 1.0e-13);
    check(&evaluate("D(sqr(-2)) + Sum(cos(0))")?, -4.0, 1.0e-12);
    Ok(())
}

#[test]
fn evaluates_complex_slopes_and_antiderivatives_along_a_real_parameter() -> Result<(), Diagnostic> {
    let result = program(
        "Function z(x); Begin z := x*x + j*3*x; End;
         slope := D(z(2));
         area := Sum(z(3));
         Re(slope)
         Im(slope)
         Abs(slope)
         Arc(slope)
         Re(area)
         Im(area)",
    )?;
    let values = result.lines().collect::<Vec<_>>();
    assert_eq!(values.len(), 6);
    // z'(2) = 4 + 3j, and ∫z(x)dx = x³/3 + 3jx²/2.
    check(values[0], 4.0, 1.0e-12);
    check(values[1], 3.0, 1.0e-12);
    check(values[2], 5.0, 1.0e-12);
    check(values[3], 3.0_f64.atan2(4.0), 1.0e-12);
    check(values[4], 3.0_f64.powi(3) / 3.0, 1.0e-12);
    check(values[5], 3.0 * 3.0_f64.powi(2) / 2.0, 1.0e-12);
    Ok(())
}

#[test]
fn integrates_complex_lobes_and_rejects_nonreal_bounds() -> Result<(), Diagnostic> {
    let result = program(
        "angle := j;
         phasor := Integ(cos(angle) + j*sin(angle),0,pi,angle);
         Re(phasor)
         Im(phasor)
         Im(angle)",
    )?;
    let values = result.lines().collect::<Vec<_>>();
    assert_eq!(values.len(), 3);
    check(values[0], 0.0, 1.0e-12);
    check(values[1], 2.0, 2.0e-8);
    check(values[2], 1.0, 0.0);
    for source in [
        "D(cos(j))",
        "Sum(sqr(j))",
        "Integ(t,j,1,t)",
        "Integ(t,0,1+j,t)",
    ] {
        assert!(program(source).is_err(), "{source}");
    }
    Ok(())
}

#[test]
fn expression_integral_uses_callers_limits_with_local_case_insensitive_shadowing()
-> Result<(), Diagnostic> {
    let result = program(
        "Function area(t); Begin area := Integ(sqr(T),0,t,t)+t; End;
         t := 9;
         area(3)
         Integ(t,3,-1,T)
         Integ(Integ(x*y,0,x,y),0,2,x)
         t",
    )?;
    let values = result.lines().collect::<Vec<_>>();
    assert_eq!(values.len(), 4);
    check(values[0], 3.0_f64.powi(3) / 3.0 + 3.0, 1.0e-12);
    check(values[1], (1.0 - 9.0) / 2.0, 1.0e-12);
    check(values[2], 2.0_f64.powi(4) / 8.0, 1.0e-12);
    check(values[3], 9.0, 0.0);
    assert!(matches!(program("Integ(q,0,1,q)\nq"), Err(d) if d.line == 2));
    Ok(())
}

#[test]
fn integrates_a_period_and_differentiates_a_user_function() -> Result<(), Diagnostic> {
    let wave = "Function wave(t); Begin wave := sin(2*t)+sqr(cos(t)); End;";
    let period = program(&format!("{wave}\nInteg(wave(s),-pi,pi,s)"))?;
    check(&period, PI, 1.0e-12);
    let slope = program(&format!("{wave}\nD(wave(pi/4))"))?;
    check(&slope, -1.0, 0.000_07);
    Ok(())
}

#[test]
fn plots_rl_step_response_and_its_slope_on_the_same_time_grid() -> Result<(), Diagnostic> {
    let options = Options {
        drawing: Some(Drawing {
            parameter: "t".into(),
            left: 0.0,
            right: 1.0,
            subdivisions: 100,
            logarithmic: false,
            projection: Projection::Real,
        }),
        ..Options::default()
    };
    let source = "
        R := 4; L := 2; k := R/L;
        Function step(t); Begin step := 1 - exp(-k*t); End;
        Draw(Integ(k*exp(-k*u),0,t,u),Response)
        Draw(D(step(t)),Slope)";
    let report = run_with_options(source, false, &AtomicBool::new(false), &options)?;
    assert_eq!(report.traces.len(), 2);
    for curve in &report.traces {
        assert_eq!(curve.points.len(), 101);
    }
    for ([t, value], [time, slope]) in report.traces[0].points.iter().zip(&report.traces[1].points)
    {
        assert_eq!(t.to_bits(), time.to_bits());
        let decay = (-2.0 * t).exp();
        assert!((value - (1.0 - decay)).abs() < 1.0e-9);
        assert!((slope - 2.0 * decay).abs() < 1.4e-4);
    }
    Ok(())
}

#[test]
fn configured_spacing_and_odd_subdivision_count_keep_both_endpoints() -> Result<(), Diagnostic> {
    let options = Options {
        differentiation_step: 0.25,
        integration_subdivisions: 3,
        ..Options::default()
    };
    let source = "Function cube(x); Begin cube := x^3; End;
                  D(cube(2))
                  Integ(1,2,7,t)
                  Integ(t^4,0,1,t)";
    let result = run_with_options(source, false, &AtomicBool::new(false), &options)?;
    let values = result.output.lines().collect::<Vec<_>>();
    assert_eq!(values.len(), 3);
    // Central differences on x³ give exactly 3x²+h².
    check(values[0], 0.25_f64.mul_add(0.25, 12.0), 1.0e-12);
    check(values[1], 7.0 - 2.0, 1.0e-12);
    // Simpson's error for x⁴ on [0,1] with four subdivisions.
    check(values[2], 0.2 + 2.0 / (15.0 * 4.0_f64.powi(4)), 1.0e-14);
    Ok(())
}

#[test]
fn refuses_invalid_settings_nonfinite_samples_and_unrepresentable_spacing() {
    let invalid = Options {
        differentiation_step: f64::NAN,
        integration_subdivisions: 0,
        ..Options::default()
    };
    for source in ["D(cos(1))", "Sum(cos(1))", "Integ(x,1,2,x)"] {
        assert!(run_with_options(source, true, &AtomicBool::new(false), &invalid).is_err());
    }
    for source in [
        "D(sqr(1e30))",
        "D(sqrt(0))",
        "Sum(exp(1000))",
        "Integ(t,1e16,1e16+2,t)",
        "Integ(1/t,-1,1,t)",
        "Integ(a,0,1,2)",
        "D(sin(1,2))",
        "Sum(1)",
        "Integ(t,1,2)",
    ] {
        assert!(program(source).is_err(), "{source}");
    }
}

#[test]
fn sampling_charges_budget_and_disallows_side_effects() {
    let request = "Integ(Integ(Integ(1,0,1,x),0,1,y),0,1,z)";
    assert!(matches!(program(request), Err(d) if d.message.contains("step limit")));
    for body in ["counter := counter+1", "Print x", "Draw(t,trace)"] {
        let source =
            format!("counter := 0; Function bad(x); Begin {body}; bad := x; End;\nSum(bad(1))");
        assert!(program(&source).is_err(), "{source}");
    }
}
