//! Intrinsic, external and substrate charge plus excess phase (TIARA-klgf.18.7.3).
use tiara_spice::{
    BipolarDynamics, BipolarModel, BipolarSubstrate, Circuit,
    Element::{Bipolar, Voltage},
    Error,
    Integration::Gear,
    Polarity,
};

const BOTH: [(Polarity, f64); 2] = [(Polarity::Npn, 1.), (Polarity::Pnp, -1.)];

fn device(polarity: Polarity, base_resistance: f64) -> Result<Circuit<'static>, Error> {
    let model = BipolarModel {
        polarity,
        base_resistance,
        junction_shunt: 0.,
        saturation_current: 1e-30,
        ..BipolarModel::default()
    };
    Circuit::new([
        ("B", "b", "0", Voltage(0.)),
        ("C", "c", "0", Voltage(0.)),
        ("S", "s", "0", Voltage(0.)),
        ("Q", "c", "0", Bipolar("b", model)),
    ])?
    .with_bipolar_dynamics(
        "Q",
        BipolarDynamics {
            cje: 2e-12,
            cjc: 4e-12,
            mje: 0.,
            mjc: 0.,
            xcjc: 0.75,
            ..BipolarDynamics::default()
        },
    )?
    .with_bipolar_substrate(
        "Q",
        "s",
        BipolarSubstrate {
            cjs: 5e-12,
            ..BipolarSubstrate::default()
        },
    )
}

fn close(got: f64, want: f64) {
    assert!((got - want).abs() < 2e-14, "{got:e} vs {want:e}");
}

#[test]
fn signed_terminal_currents_include_all_four_charge_branches() -> Result<(), Error> {
    // Normalized BE, BC and SC are -0.01, -0.03 and -0.04 times t²,
    // respectively (t in ns). M=0 gives constant junction capacitances.
    for (polarity, sign) in BOTH {
        let c = device(polarity, 0.)?;
        for order in 2..=6 {
            let mut run = c.transient(Gear(order))?;
            for (index, t) in [0.5_f64, 1., 1.6, 2.2, 2.8, 3.4, 4., 4.6]
                .into_iter()
                .enumerate()
            {
                let scale = sign * t * t;
                let values = [
                    ("B", -0.01 * scale),
                    ("C", 0.02 * scale),
                    ("S", -0.02 * scale),
                ];
                let mut saved = run.clone();
                assert!(run.step(t * 1e-9, &[("Q", 0.)]).is_err());
                let point = run.step(t * 1e-9, &values)?;
                assert_eq!(point, saved.step(t * 1e-9, &values)?);
                let [collector, base, emitter, substrate] = point.bipolar_terminal_currents("Q")?;
                let slope = sign * if index == 0 { t } else { 2. * t } / 1e-9;
                let be = -2e-12 * 0.01 * slope;
                let bc = -4e-12 * 0.03 * slope;
                let sub = -5e-12 * 0.04 * slope;
                close(base, be + bc);
                close(emitter, -be);
                close(substrate, sub);
                close(collector, -bc - sub);
                close(collector + base + emitter + substrate, 0.);
            }
        }
    }
    Ok(())
}

#[test]
fn external_base_charge_follows_the_outer_side_of_rb() -> Result<(), Error> {
    const RB: f64 = 100.;
    for (polarity, sign) in BOTH {
        let c = device(polarity, RB)?;
        let mut run = c.transient_with_ic(Gear(2), &[])?;
        let mut earlier = 0.;
        let mut previous = 0.;
        // Prescribe the internal base voltage by adding the exact RB
        // drop. Only CJE and the internal 75% of CJC draw through RB.
        for n in 1..=6 {
            let t = f64::from(n);
            let slope = if n == 1 { 1. } else { 2. * t };
            let inner = -0.01 * t * t;
            let through_rb = -5e-12 * 0.01 * slope / 1e-9;
            let external = RB.mul_add(through_rb, inner);
            let rate = if n == 1 {
                external
            } else {
                1.5_f64.mul_add(external, (-2_f64).mul_add(previous, 0.5 * earlier))
            };
            let outer = 1e-12 * rate / 1e-9;
            let p = run.step(t * 1e-9, &[("B", sign * external)])?;
            let [collector, base, emitter] = p.bipolar_currents("Q")?;
            close(base, sign * (through_rb + outer));
            close(emitter, -sign * 0.4 * through_rb);
            close(collector, -sign * 0.6_f64.mul_add(through_rb, outer));
            earlier = previous;
            previous = external;
        }
    }
    Ok(())
}

#[test]
fn charge_uses_bdf_slope_while_transport_uses_real_delay() -> Result<(), Error> {
    for (polarity, sign) in BOTH {
        let m = BipolarModel {
            polarity,
            junction_shunt: 0.,
            ..BipolarModel::default()
        };
        let c = Circuit::new([
            ("B", "b", "0", Voltage(0.)),
            ("C", "c", "0", Voltage(0.)),
            ("Q", "c", "0", Bipolar("b", m)),
        ])?
        .with_bipolar_dynamics(
            "Q",
            BipolarDynamics {
                tf: 1e-9,
                ptf: 1_f64.to_degrees(),
                ..BipolarDynamics::default()
            },
        )?;
        let mut run = c.transient(Gear(2))?;
        run.step(0.5e-9, &[])?;
        let point = run.step(1.5e-9, &[("B", sign * 0.6), ("C", sign * 1.)])?;
        // At dt=delay the transport factor is 3/(1+3+3), while
        // the slope for a step ratio of two is 5/(3*dt).
        let vt = 1.380_649e-23 * 300.15 / 1.602_176_634e-19;
        let forward = m.saturation_current * (0.6_f64 / vt).exp_m1();
        let reverse = m.saturation_current * (-0.4_f64 / vt).exp_m1();
        let [collector, base, _] = point.bipolar_currents("Q")?;
        close(
            collector,
            sign * (3_f64 / 7.).mul_add(forward, -2. * reverse),
        );
        close(base, sign * (5_f64 / 3. + 0.01).mul_add(forward, reverse));
    }
    Ok(())
}
