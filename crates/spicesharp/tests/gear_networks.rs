//! Network checks for TIARA-klgf.18.4.
use spicesharp::{Circuit, Couplings, Element::*, Error, Integration::Gear, JfetModel};

fn close(value: f64, expected: f64) {
    assert!((value - expected).abs() < 2e-10, "{value} vs {expected}");
}

fn decay() -> Result<Circuit<'static>, Error> {
    Circuit::new([
        ("R", "x", "0", Resistor(1000.)),
        ("C", "x", "0", Capacitor(1e-6)),
        ("RL", "y", "0", Resistor(100.)),
        ("L", "y", "0", Inductor(0.1)),
    ])
}

#[test]
fn irregular_rc_and_rl_decay_restart_and_restore() -> Result<(), Error> {
    // Both time constants are 1 ms. The second step doubles the first.
    let circuit = decay()?;
    for order in 2..=6 {
        let mut run = circuit.transient_with_ic(Gear(order), &[("C", 1.), ("L", -1.)])?;
        let first = run.step(0.0001, &[])?;
        let y1 = 1. / 1.1;
        close(first.voltage("x")?, y1);
        close(first.current("L")?, -y1);
        let mut saved = run.clone();
        assert!(run.step(0.00018, &[("C", 9.)]).is_err());
        let next = run.step(0.0003, &[])?;
        assert_eq!(next, saved.step(0.0003, &[])?);
        // dY/dt * h = 5/3 y2 - 3 y1 + 4/3 y0 at step ratio two.
        let y2 = 3.0_f64.mul_add(y1, -4. / 3.) / (5. / 3. + 0.2);
        close(next.voltage("x")?, y2);
        close(next.current("L")?, -y2);
        let mut restored =
            circuit.resume_transient(Gear(order), 0.0003, [("C", y2, 0.), ("L", -y2, 0.)])?;
        run.restart();
        for r in [&mut run, &mut restored] {
            let after = r.step(0.0005, &[])?;
            close(after.voltage("x")?, y2 / 1.2);
            close(after.current("L")?, -y2 / 1.2);
        }
    }
    Ok(())
}

#[test]
fn prior_flux_includes_both_windings_with_either_dot_convention() -> Result<(), Error> {
    for k in [-0.5, 0.5] {
        let pair = Couplings::new([("Lp", 1.), ("Ls", 4.)], [("K", "Lp", "Ls", k)])?;
        let c = Circuit::new([
            ("I", "p", "0", Current(0.)),
            ("Lp", "p", "0", Inductor(1.)),
            ("Ls", "s", "0", Inductor(4.)),
        ])?
        .with_couplings(&pair)?;
        let mut run = c.transient_with_ic(Gear(6), &[])?;
        for time in [1., 2., 3., 4., 5., 6., 7., 8.] {
            let p = run.step(time, &[("I", -time * time)])?;
            // Only the first difference cannot differentiate t² exactly.
            let slope = if time < 2. { 1. } else { 2. * time };
            close(p.voltage("p")?, slope);
            close(p.voltage("s")?, 2. * k * slope);
            close(p.current("Ls")?, 0.);
        }
    }
    Ok(())
}

#[test]
fn gear_orders_track_both_modes_of_a_lossless_tank() -> Result<(), Error> {
    let circuit = Circuit::new([
        ("C", "x", "0", Capacitor(1.)),
        ("L", "x", "0", Inductor(1.)),
    ])?;
    for order in 1..=6 {
        let mut run = circuit.transient_with_ic(Gear(order), &[("C", 1.)])?;
        for i in 1..=1000 {
            let t = f64::from(i) * 0.001;
            let p = run.step(t, &[])?;
            let bound = if order == 1 { 0.00051 } else { 3e-6 };
            assert!((p.voltage("x")? - t.cos()).abs() < bound);
            assert!((p.current("L")? - t.sin()).abs() < bound);
        }
    }
    Ok(())
}

#[test]
fn bad_order_and_unimplemented_coupled_history_are_explicit() -> Result<(), Error> {
    for order in [0, 7] {
        assert!(decay()?.transient(Gear(order)).is_err());
        assert!(decay()?.transient_with_ic(Gear(order), &[]).is_err());
    }
    let c = Circuit::new([("J1", "d", "0", Jfet("g", JfetModel::default()))])?;
    assert!(
        matches!(c.transient_with_ic(Gear(2), &[]), Err(Error::InvalidValue(name)) if name.contains("J1"))
    );
    Ok(())
}
