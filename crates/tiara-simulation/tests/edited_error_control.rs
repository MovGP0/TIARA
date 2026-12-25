//! Compare integration against circuit laws independently of other simulators.
use tiara_simulation::{
    editable_netlist::{Diagnostic, TransientRun, compile},
    simulator::Table,
};

fn transient(deck: &str) -> Result<Table, Diagnostic> {
    let TransientRun::Results(table) = compile(deck)?.transient(None)? else {
        panic!("missing transient output");
    };
    Ok(table)
}

fn charging(step: &str, vin: f64, ohms: f64, options: &str) -> Result<(usize, f64), Diagnostic> {
    let tau = 1e-3;
    let farads = tau / ohms;
    let table = transient(&format!(
        "RC\nV1 x 0 {vin:e}\nR1 x out {ohms:e}\nC1 out 0 {farads:e}\n.options {options}\n.tran {step} 5m 0 250u UIC\n.end"
    ))?;
    let fixed = step == "250u";
    if fixed {
        assert_eq!(table.rows.len(), 21);
    }
    let Some(volts) = table.column("V(out)") else {
        panic!("missing output voltage");
    };
    let mut previous = -1.;
    let mut peak = 0_f64;
    for (index, (row, voltage)) in (0_u32..).zip(table.rows.iter().zip(volts)) {
        let t = row[0];
        assert!(t > previous);
        if fixed {
            let time = f64::from(index) * 250e-6;
            assert!((t - time).abs() < 1e-17);
        }
        let expected = -(-t / tau).exp_m1();
        peak = peak.max((voltage / vin - expected).abs());
        previous = t;
    }
    assert!(table.rows[0][0].abs() < 1e-17 && (previous - 0.005).abs() < 1e-17);
    Ok((table.rows.len(), peak))
}

#[test]
fn tighter_truncation_reduces_error_on_both_reporting_grids() -> Result<(), Diagnostic> {
    for step in ["250u", "0"] {
        let (loose_count, loose) = charging(step, 1., 1e3, "TRTOL=50")?;
        let (tight_count, tight) = charging(step, 1., 1e3, "trtol=1")?;
        assert!(tight < loose && loose < 0.002, "{tight} vs {loose}");
        if step == "0" {
            assert!(tight_count > loose_count);
        }
    }
    Ok(())
}

#[test]
fn charge_floor_scales_with_capacitance_at_constant_rc() -> Result<(), Diagnostic> {
    // At 1 µV the voltage error floor can hide changes in stored charge.
    // Reducing C and CHGTOL together restores the same Q error budget.
    for step in ["250u", "0"] {
        let (_, loose) = charging(step, 1e-6, 1e3, "CHGTOL=10f")?;
        let (_, tight) = charging(step, 1e-6, 1e3, "CHGTOL=1e-18")?;
        let (_, small) = charging(step, 1e-6, 1e6, "CHGTOL=1e-18")?;
        let (_, scaled) = charging(step, 1e-6, 1e6, "chgtol=1e-21")?;
        assert!(tight < 0.001 && tight < loose && tight < small);
        assert!((scaled - tight).abs() < 1e-8, "{scaled} vs {tight}");
    }
    Ok(())
}

#[test]
fn accepted_steps_conserve_reverse_junction_charge() -> Result<(), Diagnostic> {
    let table = transient(
        "Diode\nV1 drive 0 -1\nR1 drive out 1k\nD1 out 0 pn\n.model pn D(IS=1e-20 CJO=1u VJ=1 M=0.5)\n.options GMIN=0 TRTOL=7 CHGTOL=1e-14\n.tran 0 1m 0 100u UIC\n.end",
    )?;
    let Some(volts) = table.column("V(out)") else {
        panic!("missing output voltage");
    };
    let mut charge = 0.;
    let mut previous = 0.;
    for (&v, row) in volts.iter().zip(&table.rows) {
        // Backward Euler integrates the right endpoint current. Reverse
        // leakage contributes at most IS * t_stop = 1e-23 C.
        charge -= (1. + v) * (row[0] - previous) / 1e3;
        previous = row[0];
        // Integral of CJO / sqrt(1 - V/VJ) from 0 to v.
        let expected = 2e-6 * (1. - (1. - v).sqrt());
        assert!((charge - expected).abs() < 1e-15, "{row:?}");
    }
    assert!(charge < -1e-7 && (previous - 0.001).abs() < 1e-17);
    Ok(())
}

#[test]
fn an_initial_trial_cannot_skip_a_fast_junction_transient() -> Result<(), Diagnostic> {
    // At 1 s the initial candidate step spans millions of RC constants.
    // The full and two half steps can all end close to the DC solution.
    let table = transient(
        "Fast junction\nV1 drive 0 -1\nR1 drive out 1k\nD1 out 0 pn\n.model pn D(IS=1e-20 CJO=1p VJ=1 M=0.5)\n.options GMIN=0 CHGTOL=1e-16\n.tran 0 1 0 100m UIC\n.end",
    )?;
    assert!(
        table
            .rows
            .iter()
            .any(|row| row[0] < 1e-9 && (-0.8..-0.2).contains(&row[2]))
    );
    Ok(())
}

#[test]
fn charge_floor_never_controls_inductor_current() -> Result<(), Diagnostic> {
    let rl = |value: &str| {
        transient(&format!(
            "RL\nV1 x 0 1u\nR1 x out 1k\nL1 out 0 1\n.options CHGTOL={value}\n.tran 0 5m 0 250u UIC\n.end"
        ))
    };
    let loose = rl("1p")?;
    let tight = rl("1e-21")?;
    assert_eq!(loose.rows, tight.rows);
    Ok(())
}

#[test]
fn invalid_or_repeated_controls_select_the_offending_token() {
    for (option, token) in [
        ("CHGTOL=0", "0"),
        ("TRTOL=-1p", "-1p"),
        ("chgtol=1e999", "1e999"),
        ("trtol=NaN", "NaN"),
        ("CHGTOL=10f\n+ chgtol=1p", "chgtol"),
        ("trtol=7\n.options TrTol=1", "TrTol"),
    ] {
        let deck = format!("µ circuit\nR1 a 0 1k\n.options {option}\n.end");
        let err = compile(&deck).unwrap_err();
        assert_eq!(&deck[err.bytes], token, "{}", err.message);
    }
}
