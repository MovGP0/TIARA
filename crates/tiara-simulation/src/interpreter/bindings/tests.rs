use super::Bindings;
use crate::interpreter::{AtomicBool, Drawing, Options, Projection, Result, run_bound};

fn eval(data: &Bindings, source: &str) -> Result<String> {
    run_bound(
        source,
        true,
        &AtomicBool::new(false),
        &Options::default(),
        data,
    )
    .map(|r| r.output)
}

#[test]
fn duplicates_keep_both_limits_and_gaps_are_never_bridged() -> Result<()> {
    for direction in [1.0, -1.0] {
        let mut b = Bindings::default();
        b.curve(
            "TR_result1",
            "t",
            "Output",
            vec![
                Some([0., 0.]),
                Some([direction, 2.]),
                Some([direction, -4.]),
                Some([2. * direction, 2.]),
                None,
                Some([3. * direction, 5.]),
            ],
        );
        for (x, y) in [(0.5, "1"), (1., "-4"), (1.5, "-1"), (3., "5")] {
            assert_eq!(eval(&b, &format!("tr_RESULT1({})", x * direction))?, y);
        }
        for x in [-1., 2.5, 4.] {
            assert!(eval(&b, &format!("TR_result1({})", x * direction)).is_err());
        }
        for expr in ["TR_result1(j)", "TR_result1", "TR_result1(1,2)"] {
            assert!(eval(&b, expr).is_err());
        }
    }
    Ok(())
}

#[test]
fn draw_uses_snapshot_then_discards_assignments() -> Result<()> {
    let mut b = Bindings::default();
    b.variable("R", 250.0, "Resistance");
    b.curve(
        "TR_result1",
        "t",
        "Output",
        vec![Some([0., -5.]), Some([2., 5.])],
    );
    let options = Options {
        drawing: Some(Drawing {
            parameter: "t".into(),
            left: 0.,
            right: 2.,
            subdivisions: 2,
            logarithmic: false,
            projection: Projection::Real,
        }),
        ..Options::default()
    };
    let result = run_bound(
        "Draw(Sqr(TR_result1(t))/R,Power); R:=10; R=",
        false,
        &AtomicBool::new(false),
        &options,
        &b,
    )?;
    assert_eq!(
        result.traces[0].points,
        [[0., 25. / 250.], [1., 0.], [2., 25. / 250.]]
    );
    assert!(result.output.contains("10"));
    assert_eq!(eval(&b, "r")?, "250");
    Ok(())
}

#[test]
fn unavailable_or_conflicting_inputs_only_fail_when_read() -> Result<()> {
    let mut b = Bindings::default();
    b.variable("R 4", 0.0, "bad name");
    b.variable("D", f64::NAN, "invalid");
    b.curve(
        "Broken",
        "x",
        "",
        vec![Some([0., 2.]), Some([2., 0.]), Some([1., 1.])],
    );
    b.curve("Empty", "x", "", vec![None]);
    b.variable("A", 10.0, "shared");
    b.curve("a", "t", "", vec![Some([0., 0.])]);
    assert_eq!(b.symbols().len(), 4);
    assert!(b.symbols().iter().all(|s| s.error.is_some()));
    for expr in ["D", "Broken(0)", "Empty(0)", "A", "a(0)"] {
        assert!(eval(&b, expr).is_err());
    }
    assert_eq!(eval(&b, "3+4")?, "7");
    Ok(())
}

#[test]
fn sys_unknowns_hide_bound_inputs_inside_coefficients() {
    let mut b = Bindings::default();
    b.variable("R", 5.0, "Resistance");
    let source = "Function stale(x); Begin stale:=R End; Sys R; stale(0)*R=10; End";
    assert!(
        run_bound(
            source,
            false,
            &AtomicBool::new(false),
            &Options::default(),
            &b
        )
        .is_err_and(|e| e.message.contains("coefficient"))
    );
}
