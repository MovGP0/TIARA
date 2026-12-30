//! Native editor commands must expose only the authored coupled-line terminals.
use super::*;

// For LEN=1 the even mode sees 480 nH and 75 pF (80 Ω, 6 ns).
// The odd mode sees 160 nH and 100 pF (40 Ω, 4 ns).
const PAIR: &str = r"Loaded pair
Vin in 0 DC 0 AC 1 PULSE(0 1 1.125n 0 0 30n 60n)
Rs in a 50
Rq b 0 50
p1 a b 0 x y 0 Pair len=1
Rx x 0 50
Ry y 0 50
.model PAIR cPl length=2
+ R=0 0 0
+ L=320n 160n 320n
+ G=0 0 0
+ C=87.5p -12.5p 87.5p
.ac LIN 2 125Meg 375Meg
.tran .25n 9n
.end";

fn column(columns: &[String], name: &str) -> usize {
    columns
        .iter()
        .position(|v| v == name)
        .unwrap_or_else(|| panic!("missing {name} in {columns:?}"))
}

fn near(got: f64, expected: f64) {
    assert!((got - expected).abs() < 2e-10, "{got} vs {expected}");
}

#[test]
fn loaded_pair_recombines_the_ac_modes_at_the_physical_outputs() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, PAIR);
    let task = sweep(&mut state, &info, None);
    let reply = state.finish_run(task).unwrap().unwrap();
    let report = reply.compilation.unwrap();
    let Some(Transfer::AcResults { voltage, current }) = report.transfer else {
        panic!("{}", report.message)
    };
    assert_eq!(current.unwrap().columns, ["frequency", "I(Vin)", "P(Vin)"]);
    assert_eq!(voltage.columns.len(), 1 + 2 * 5);
    assert!(voltage.columns.iter().all(|c| !c.contains('#')));
    assert_eq!(voltage.rows.len(), 3);

    // At 125 and 375 MHz the odd wave travels an odd number of half
    // wavelengths. Its loaded gain is -1/2. The even mode is in quadrature,
    // with loaded gain magnitude Z R / (Z² + R²). At 250 MHz the even
    // and odd gains are -1/2 and +1/2. Only the quiet trace has a signal.
    let quadrature = 80. * 50. / 80.0_f64.mul_add(80., 50. * 50.);
    for (node, sign) in [("x", 1.), ("y", -1.)] {
        let amplitude = column(&voltage.columns, &format!("V({node})"));
        let phase = column(&voltage.columns, &format!("P({node})"));
        let expected = [
            (-sign / 4., quadrature / 2.),
            ((sign - 1.) / 4., 0.),
            (-sign / 4., -quadrature / 2.),
        ];
        for (row, (real, imaginary)) in voltage.rows.iter().zip(expected) {
            let (sine, cosine) = row[phase].to_radians().sin_cos();
            near(row[amplitude] * cosine, real);
            near(row[amplitude] * sine, imaginary);
        }
    }
}

#[test]
fn transient_resolves_two_arrivals_before_the_first_far_end_echo() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, PAIR);
    let task = transient(&mut state, &info, None);
    let reply = state.finish_run(task).unwrap().unwrap();
    let report = reply.compilation.unwrap();
    let Some(Transfer::TransientResults {
        columns,
        rows,
        omitted,
    }) = report.transfer
    else {
        panic!("{}", report.message)
    };
    assert!(omitted.is_empty());
    assert!(columns.iter().all(|c| !c.contains('#')));
    assert_eq!(rows.len(), 37);
    let x = column(&columns, "V(x)");
    let y = column(&columns, "V(y)");
    // Half the step drives each mode through 50 Ω. The first arrival at
    // the load multiplies the launched voltage by 1 + reflection coefficient.
    let front = |z: f64| 0.5 * z / (50. + z) * 100. / (50. + z);
    for row in rows {
        let odd = if row[0] > 5.125e-9 { front(40.) } else { 0. };
        let even = if row[0] > 7.125e-9 { front(80.) } else { 0. };
        near(row[x], even + odd);
        near(row[y], even - odd);
    }
}

#[test]
fn edited_loss_coefficient_selects_only_the_unsupported_entry_and_clears_the_sweep() {
    for (original, edited, token, line) in [
        ("R=0 0 0", "R=0 0 2m", "2m", 9),
        ("G=0 0 0", "G=0 3u 0", "3u", 11),
    ] {
        let mut state = NetlistEditorState::default();
        let info = open(&mut state, PAIR);
        let task = sweep(&mut state, &info, None);
        let ac = state.finish_run(task).unwrap().unwrap();
        assert!(ac.compilation.as_ref().unwrap().transfer.is_some());
        let text = ac.text.replace(original, edited);
        let draft = change(
            &mut state,
            &ac,
            Command::Text {
                text,
                selection: None,
            },
        )
        .unwrap()
        .unwrap();
        let task = transient(&mut state, &draft, None);
        let reply = state.finish_run(task).unwrap().unwrap();
        let report = reply.compilation.unwrap();
        assert!(!report.success && report.transfer.is_none());
        assert!(
            report.message.starts_with(&format!("Line {line} ")),
            "{}",
            report.message
        );
        assert!(
            report
                .message
                .contains("Only lossless CPL lines are supported"),
            "{}",
            report.message
        );
        assert_eq!(
            &reply.text[reply.selection.start..reply.selection.end],
            token
        );
    }
}
