use super::super::{Complex64, Diagnostic, Frame, Names, Options, Runtime, parser, run};
use std::sync::atomic::AtomicBool;

fn program(source: &str) -> Result<String, Diagnostic> {
    run(source, false, &AtomicBool::new(false))
}

fn readings(source: &str) -> Result<Vec<f64>, String> {
    program(source)
        .map_err(|why| why.message)?
        .lines()
        .map(str::parse::<f64>)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|why| why.to_string())
}

#[test]
fn three_series_resistors_match_the_branch_current() -> Result<(), String> {
    let source = "
        Vin := 12; Ra := 1k; Rb := 2k; Rc := 3k;
        Sys A, B
            (Vin-a)/Ra = (A-B)/Rb
            (B-A)/Rb + b/Rc = 0
        End;
        Print A
        Print B
    ";
    let volts = readings(source)?;
    let current = 12.0 / (1000.0 + 2000.0 + 3000.0);
    let expected = [current * (2000.0 + 3000.0), current * 3000.0];
    assert_eq!(volts.len(), expected.len());
    for (measured, reference) in volts.iter().zip(expected) {
        assert!((measured - reference).abs() < 1e-12);
    }
    Ok(())
}

#[test]
fn rc_divider_at_cutoff_solves_for_node_voltage_and_branch_current() -> Result<(), String> {
    let source = "
        Vin := 8*j; R := 1k; C := 1u; omega := 1000;
        Sys Vout, I
            (Vin - Vout)/R = I
            I = Vout*j*omega*C
        End
        Print Re(Vout)
        Print Im(Vout)
        Print Abs(Vout)
        Print Arc(Vout)
        Print Re(I)
        Print Im(I)
    ";
    // At RCω = 1, the low-pass response is (1 - j)/2. A quadrature
    // input gives equal positive output components and a 45 degree phase.
    let component = 8.0 / 2.0;
    let expected = [
        component,
        component,
        8.0 / std::f64::consts::SQRT_2,
        std::f64::consts::FRAC_PI_4,
        -component / 1000.0,
        component / 1000.0,
    ];
    let values = readings(source)?;
    assert_eq!(values.len(), expected.len());
    for (measured, reference) in values.iter().zip(expected) {
        assert!(
            (measured - reference).abs() < 1e-12,
            "{measured} vs {reference}"
        );
    }
    Ok(())
}

#[test]
fn phasors_can_be_scaled_before_taking_their_magnitude() -> Result<(), String> {
    let source = "
        Sys x,y
            (1e-200 - j*1e-200)*y = 2e-200
            (1e200 + j*1e200)*x = 2e200
        End
        Print Re(x)
        Print Im(x)
        Print Re(y)
        Print Im(y)
    ";
    let values = readings(source)?;
    assert_eq!(values.len(), 4);
    for (measured, reference) in values.iter().zip([1.0, -1.0, 1.0, 1.0]) {
        assert!((measured - reference).abs() < 1e-12);
    }
    Ok(())
}

#[test]
fn pivots_and_equilibrates_independent_row_and_column_scales() -> Result<(), String> {
    // The first row needs swapping and the coefficient of y in the other
    // two rows is tiny compared with the coefficient of x.
    let source = "
        Sys x,y,z
            -1e-24*z = 0
            1e18*x + y = 3e18
            x - 1e-18*y = 1
        End
        Print x
        Print y/1e18
        Print z
    ";
    let values = readings(source)?;
    assert_eq!(values.len(), 3);
    assert!((values[0] - 2.0).abs() < 1e-12);
    assert!((values[1] - 1.0).abs() < 1e-12);
    assert!(values[2].abs() < 1e-12);
    Ok(())
}

#[test]
fn unknowns_override_old_values_and_function_parameters_remain_local() {
    let source = "
        Function offset(p);
        Begin
            Sys p, q
                q = p + 1
                2 * p = 8
            End
            offset := q
        End
        x := 100
        Sys x
            2*x + 1 = x + offset(0)
        End
        x =
    ";
    assert_eq!(program(source), Ok("x = [4]".into()));
    assert!(program(&format!("{source}\nq =")).is_err());
}

#[test]
fn scalar_coefficients_use_the_existing_functions_and_constants() {
    let source = "
        Function Gain(v); Begin Gain := v+1 End;
        Sys x,y
            Gain(3)*(x-y) = Sqr(4)
            x^1 + 2*y = 10
        End
        x =
        y =
    ";
    assert_eq!(program(source), Ok("x = [6]\ny = [2]".into()));
}

#[test]
fn calculus_may_supply_a_constant_but_cannot_read_a_stale_unknown() -> Result<(), String> {
    let values = readings("Sys x; Integ(u, 0, 2, u) * x = 6; End; Print x")?;
    assert_eq!(values.len(), 1);
    assert!((values[0] - 3.0).abs() < 1e-10);
    assert!(program("x := 2; Sys x; Integ(x*u, 0, 2, u) * x = 6; End").is_err());
    Ok(())
}

#[test]
fn dependent_and_inconsistent_rows_never_pick_an_arbitrary_answer() {
    for source in [
        "Sys a,b; a+b=2; 2*a+2*b=4; End",
        "Sys a,b; a+b=2; 2*a+2*b=9; End",
        "Sys a,b; a+j*b=2; j*a-b=2*j; End",
        "Sys a; a=a; End",
        "Sys a; a-a=1; End",
    ] {
        assert!(
            matches!(program(source), Err(d) if d.message.contains("unique solution")),
            "{source}"
        );
    }
}

#[test]
fn nonlinear_terms_fail_at_the_operator_even_when_probing_would_miss_them() {
    let source = "Sys X\n  x*(x-1) = 0\nEnd";
    assert!(
        matches!(program(source), Err(d) if (d.line,d.column)==(2,4) && d.message.contains("Nonlinear"))
    );
    for expr in ["1/x", "x^2", "2^x", "sin(x)", "x/0", "1e308*x*2"] {
        assert!(
            program(&format!("Sys x; {expr} = 1; End")).is_err(),
            "{expr}"
        );
    }
}

#[test]
fn invalid_declarations_and_wrong_equation_counts_are_rejected() {
    for source in [
        "Sys a,A; a=1; a=2; End",
        "Sys; x=1; End",
        "Sys a,b; a=1; End",
        "Sys a; a=1; a=2; End",
        "Sys a; a:=1; End",
        "Sys a; a=1",
    ] {
        assert!(program(source).is_err(), "{source}");
    }
    let names = (0..65)
        .map(|i| format!("v{i}"))
        .collect::<Vec<_>>()
        .join(",");
    assert!(matches!(program(&format!("Sys {names}; End")),Err(d) if d.message.contains("64")));
}

#[test]
fn failed_equations_leave_state_unchanged() -> Result<(), Diagnostic> {
    for (equations, steps) in [
        ("x=2; y=3", 5),
        ("x=2; x=3", 100),
        ("x=2; y=1/0", 100),
        ("x=2; y=mutate(0)", 100),
        ("x=2; y=stale(0)", 100),
    ] {
        let source = format!(
            "
            Function mutate(a); Begin saved:=0; mutate:=1 End;
            Function stale(a); Begin stale:=x End;
            Sys x,y; {equations}; End"
        );
        let p = parser::compile(&source, false)?;
        let original = Names::from([
            ("x".into(), Complex64::new(5.0, 2.0)),
            ("y".into(), Complex64::from(7.0)),
            ("saved".into(), Complex64::from(42.0)),
        ]);
        let mut machine = Runtime {
            functions: &p.functions,
            bindings: &crate::interpreter::Bindings::default(),
            options: &Options::default(),
            traces: Vec::new(),
            sampling: 0,
            globals: original.clone(),
            solving: Vec::new(),
            output: String::new(),
            steps,
            nesting: 0,
            cancelled: &AtomicBool::new(false),
        };
        assert!(
            machine.execute(&p.body, &mut Frame::default()).is_err(),
            "{equations}"
        );
        assert_eq!(machine.globals, original);
        assert_eq!(machine.sampling, 0);
        assert!(machine.output.is_empty());
    }
    Ok(())
}
