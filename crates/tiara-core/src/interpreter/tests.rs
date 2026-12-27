use super::{Diagnostic, run};
use std::sync::atomic::AtomicBool;

fn program(source: &str) -> Result<String, Diagnostic> {
    run(source, false, &AtomicBool::new(false))
}

#[test]
fn fresh_divider_program_and_saved_results() {
    let source = "{ unloaded divider }\r\nBegin\r\n Vin := 12; R1 := 1k; R2 := 2k;\r\n Vout := Vin*R2/(r1+R2);\r\n Vout = [19]\r\nEnd;";
    assert_eq!(program(source), Ok("Vout = [8]".to_owned()));
    assert!(matches!(program("Vout ="),Err(d) if d.message.contains("Vout")));
}

#[test]
fn evaluate_one_expression_only() {
    assert_eq!(
        program("Begin\n  R := 3+\n2;\n  R =\nEnd;"),
        Ok("R = [5]".into())
    );
    let evaluate = |source| run(source, true, &AtomicBool::new(false));
    assert_eq!(evaluate("2^3^2 - 2^-1"), Ok("511.5".into()));
    assert_eq!(evaluate("-2^2"), Ok("-4".into()));
    assert_eq!(evaluate("1M*1u+1k*1m"), Ok("2".into()));
    assert_eq!(evaluate("abs(sin(DegToRad(90)))+max(2,3)"), Ok("4".into()));
    assert!(evaluate("x:=1").is_err());
    assert!(evaluate("2;3").is_err());
    assert!(evaluate("").is_err());
}

#[test]
fn loops_functions_and_conditionals() {
    let source = "
    Function Squares(n);
    Begin
      sum := 0;
      For i := 1 To n Do sum := sum + sqr(i);
      Squares := sum;
    End;

    Function wave(t);
    Begin
      If (0 <= t) and (mod(t,period) < period/2) Then
        wave := 12
      Else wave := 0;
    End;
    period := 4;
    count := 0;
    while count < 3 do begin
      wave(count) =
      count := count + 1
    end;
    Squares(4) =
    ";
    assert_eq!(
        program(source),
        Ok("wave(count) = [12]\nwave(count) = [12]\nwave(count) = [0]\nSquares(4) = [30]".into())
    );
    assert!(program("sum =").is_err());
}

#[test]
fn diagnostic_coordinates_and_arithmetic_failures() {
    let diagnostic = program("{ αβ }\r\n  R := 8/0;");
    assert!(matches!(diagnostic,Err(d) if (d.line,d.column)==(2,9) && d.message.contains("zero")));
    for source in [
        "R:=1bogus",
        "x:=1e-;",
        "sqrt(-1)",
        "max(1,1/0)",
        "begin",
        "{ unfinished",
        "V= [12",
        "f(,)",
        "1+2)",
        "Function f(x); Begin End; f(1)",
    ] {
        assert!(program(source).is_err(), "{source}");
    }
    assert!(matches!(program("Draw(U(t),curve)"),Err(d) if d.message.contains("Draw")));
}

#[test]
fn cancellation_and_limits_even_for_empty_loop_bodies() {
    let stopped = AtomicBool::new(true);
    assert!(matches!(run("4",false,&stopped),Err(d) if d.message.contains("stopped")));
    assert!(matches!(program("While 1 do Begin End"),Err(d) if d.message.contains("step limit")));
    assert!(
        matches!(program("Function f(n); Begin f := f(n+1); End; f(0)"),Err(d) if d.message.contains("depth"))
    );
    assert!(program(&"-".repeat(10_000)).is_err());
    assert!(program(&" ".repeat(65_537)).is_err());
    assert!(matches!(program("For i := 0 To 30000 Do i ="),Err(d) if d.message.contains("output")));
}

#[test]
fn generated_equation_program_is_executable() -> Result<(), String> {
    let source = tiara_text::equation_program::translate("R=3\nU=12\nI=\\f(U,R)")?;
    assert_eq!(program(&source), Ok("I = [4]".into()));
    Ok(())
}

#[test]
fn generated_periodic_response_wraps_at_the_period() -> Result<(), String> {
    let response = "<fbegin>
T=4
<abegin>
wave(t)=
(0 <= t) and (t < T/2) =>
1
(T/2 <= t) and (t < T) =>
-1
<aend>
<fend>";
    let source = tiara_text::equation_program::translate(response)?;
    let probes = format!("{source}\nwave(0) =\nwave(2) =\nwave(5) =");
    assert_eq!(
        program(&probes),
        Ok("wave(0) = [1]\nwave(2) = [-1]\nwave(5) = [1]".into())
    );
    Ok(())
}
