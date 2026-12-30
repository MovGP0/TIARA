//! Verify gate charge separately at the source and drain (TIARA-klgf.18.7.2).
use tiara_spice::{
    Channel, Circuit,
    Element::{Jfet, Voltage},
    Error,
    Integration::Gear,
    JfetModel,
};

fn fixture(channel: Channel) -> Result<Circuit<'static>, Error> {
    // Stay in cutoff. Channel current is zero, leakage below 2e-24 A.
    let model = JfetModel {
        channel,
        cgs: 2e-12,
        cgd: 1e-12,
        vto: 0.1,
        pb: 1.,
        junction_shunt: 0.,
        saturation_current: 1e-24,
        ..JfetModel::default()
    };
    Circuit::new([
        ("D", "d", "0", Voltage(0.)),
        ("G", "g", "0", Voltage(0.)),
        ("J", "d", "0", Jfet("g", model)),
    ])
}

// With PB=1, Q=2*C*(1-sqrt(1-v)). Choosing this bias gives exactly
// Q=-2*C*a*t² for t in ns. Only the Euler startup averages the slope.
fn bias(a: f64, t: f64) -> f64 {
    let root = a.mul_add(t * t, 1.);
    root.mul_add(-root, 1.)
}

#[test]
fn gear_reproduces_quadratic_gate_charges_in_both_directions() -> Result<(), Error> {
    for (channel, sign) in [(Channel::N, 1.), (Channel::P, -1.)] {
        let c = fixture(channel)?;
        for (a, b) in [(0.01, 0.03), (0.03, 0.01)] {
            for order in 2..=6 {
                let mut run = c.transient(Gear(order))?;
                let mut previous = 0.;
                for t in [0.5_f64, 1.1, 1.7, 2.4, 3.0, 3.6, 4.2, 4.8] {
                    let gs = sign * bias(a, t);
                    let gd = sign * bias(b, t);
                    let [id, ig, is] = run
                        .step(1e-9 * t, &[("D", gs - gd), ("G", gs)])?
                        .jfet_currents("J")?;
                    let slope = if previous == 0. { t } else { 2. * t };
                    let source_branch = -sign * 2. * 2e-12 * a * slope / 1e-9;
                    let drain_branch = -sign * 2. * 1e-12 * b * slope / 1e-9;
                    assert!((ig - source_branch - drain_branch).abs() < 1e-15);
                    assert!((id + drain_branch).abs() < 1e-15);
                    assert!((is + source_branch).abs() < 1e-15);
                    previous = t;
                }
            }
        }
    }
    Ok(())
}

#[test]
fn restart_holds_saved_charge_and_discards_only_older_samples() -> Result<(), Error> {
    for (channel, sign) in [(Channel::N, 1.), (Channel::P, -1.)] {
        let c = fixture(channel)?;
        let drive = |x: f64| [("D", 0.), ("G", sign * bias(0.01, x))];
        let mut run = c.transient_with_ic(Gear(6), &[])?;
        run.set_jfet_ic("J", drive(1.)[1].1, 0.)?;
        for i in 1..=12 {
            let time = f64::from(i) * 1e-9;
            if i == 7 {
                run.restart();
            }
            let values = drive(f64::from(i + 1));
            let mut saved = run.clone();
            assert!(run.step(time, &[("J", 1.)]).is_err());
            let point = run.step(time, &values)?;
            assert_eq!(point, saved.step(time, &values)?);
            let slope = if i == 1 || i == 7 {
                f64::from(2 * i + 1)
            } else {
                f64::from(2 * i + 2)
            };
            let expected = -sign * 2. * 3e-12 * 0.01 * slope / 1e-9;
            assert!((point.jfet_currents("J")?[1] - expected).abs() < 1e-15);
        }
    }
    Ok(())
}
