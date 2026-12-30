use super::{near, run_transient};

#[test]
fn switch_probes_and_adaptive_retries_preserve_a_mixed_line_front() {
    // The gate crosses VT + VH at 1.25 ns, then returns to the hold band.
    // The independent 100 ps RC ramp starts 10 ps before that crossing.
    // A coarse trial switches on, but the RC error forces a retry from OFF.
    let circuit = "Switched cascade
Vin in 0 1
Vg g 0 PWL(0 0 2n 2 3n 1)
S1 in a g 0 key
.model key SW(VT=1 VH=.25 RON=50 ROFF=150)
T1 a 0 x 0 Z0=50 TD=1n
O1 x 0 y 0 series
Y1 y 0 b 0 matched LEN=.6
.model series LTRA(R=10 L=250n C=100p LEN=.4)
.model matched TXL(R=5 L=250n G=2m C=100p LENGTH=2)
Rl b 0 50
Vr r 0 PWL(0 1 1.24n 1 1.34n 1.01)
Rr r monitor 100k
Cr monitor 0 1f";
    // At DC T is a short, O adds 4 ohms and the matched Y presents 50.
    // Y attenuates even DC by exp(-sqrt(RG) l). For the jump all three
    // impedances are 50 ohms, so the change in switch drop launches half
    // (Roff - Ron) I0. O contributes exp(-R l / (2 Z0)) at the front.
    let bias_current = 1. / (150. + 4. + 50.);
    let gain = (-0.06_f64).exp();
    let bias = 50. * bias_current * gain;
    let launch = 0.5 * (150. - 50.) * bias_current;
    let front = launch * (-0.04_f64).exp() * gain;
    let arrival = (1.25 + 1. + 2. + 3.) * 1e-9;
    for (interval, options) in [
        (".483334n", ""),
        (".483334n", ".options TRTOL=7\n"),
        ("0", ".options TRTOL=7\n"),
    ] {
        // Stop 10 fs after the nominal front, beyond the switch bisection
        // tolerance but before the dispersive tail appreciably changes it.
        let deck = format!("{circuit}\n{options}.tran {interval} 7.25001n 0 .125n\n.end");
        let table = run_transient(&deck);
        let near_port = table.column("V(a)").unwrap();
        let current = table.column("I(Vin)").unwrap();
        let far = table.column("V(b)").unwrap();
        assert!(table.rows.windows(2).all(|pair| pair[0][0] < pair[1][0]));
        for (i, row) in table.rows.iter().enumerate() {
            let time = row[0];
            if time < 1.25e-9 - 2e-16 {
                near(current[i], -bias_current);
            } else if time > 1.25e-9 + 2e-16 {
                near(near_port[i], 50.0_f64.mul_add(current[i], 1.));
            }
            if time < arrival - 2e-16 {
                near(far[i], bias);
            }
        }
        if interval == "0" {
            assert!(
                table
                    .rows
                    .iter()
                    .any(|r| r[0] > 1.2401e-9 && r[0] < 1.25e-9)
            );
            let threshold = front.mul_add(0.5, bias);
            let first = far.iter().position(|v| *v > threshold).unwrap();
            assert!((table.rows[first][0] - arrival).abs() < 2e-16);
            near(far[first], bias + front);
        } else {
            assert_eq!(table.rows.len(), 16);
            for (i, row) in (0..=15).zip(&table.rows) {
                let expected = f64::from(i) * 0.483_334e-9;
                assert!((row[0] - expected).abs() < 1e-22);
            }
        }
        assert!((table.rows.last().unwrap()[0] - 7.25001e-9).abs() < 1e-22);
        assert!((far.last().unwrap() - bias - front).abs() < 1e-7);
    }
}
