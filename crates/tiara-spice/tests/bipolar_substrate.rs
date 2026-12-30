//! TIARA-klgf.24.5. Independent charge, admittance and topology checks.
use tiara_spice::{
    BipolarDynamics, BipolarModel, BipolarSubstrate, Circuit, Complex64 as C,
    Element::{Bipolar, Current, Voltage},
    Error, Integration, Polarity,
};

const CS: f64 = 2e-12;
const PS: f64 = 0.75;
const RC: f64 = 100.;
const SUB: BipolarSubstrate = BipolarSubstrate {
    cjs: CS,
    vjs: PS,
    mjs: 0.5,
};
const BOTH: [(Polarity, f64); 2] = [(Polarity::Npn, 1.), (Polarity::Pnp, -1.)];

fn fixture(polarity: Polarity, rc: f64, bias: f64) -> Result<Circuit<'static>, Error> {
    let model = BipolarModel {
        polarity,
        collector_resistance: rc,
        saturation_current: 1e-30,
        ..BipolarModel::default()
    };
    Circuit::new([
        ("V", "c", "0", Voltage(0.)),
        ("S", "s", "0", Voltage(bias)),
        ("Q", "c", "0", Bipolar("0", model)),
    ])
}

#[test]
fn substrate_admittance_sees_the_internal_collector() -> Result<(), Error> {
    let hz = 1e9;
    for (polarity, sign) in BOTH {
        for bias in [-5., 0., 0.3, 1.] {
            let cap = CS
                * if bias < 0. {
                    (1. - bias / PS).sqrt().recip()
                } else {
                    1. + bias / (2. * PS)
                };
            let susceptance = std::f64::consts::TAU * hz * cap;
            for r in [0., RC] {
                let net =
                    fixture(polarity, r, sign * bias)?.with_bipolar_substrate("Q", "s", SUB)?;
                let op = net.op()?;
                assert!(op.bipolar_terminal_currents("Q")?[3].abs() < 1e-20);
                let ac = net.ac(hz, &[("S", C::ONE)])?;
                let [ic, ib, ie, is] = ac.bipolar_terminal_currents("Q")?;
                let k = susceptance * r;
                let im = susceptance / k.mul_add(k, 1.);
                // The DC solver also uses minimum junction conductance (1 pS).
                assert!(k.mul_add(-im, is.re).abs() < 3e-12 && (is.im - im).abs() < 3e-12);
                assert!((is + ac.current("S")?).norm() < 1e-14);
                assert!((ic + ac.current("V")?).norm() < 1e-14);
                assert!((ic + ib + ie + is).norm() < 1e-16);
                assert_eq!(ac.bipolar_currents("Q")?, [ic, ib, ie]);
            }
        }
    }
    Ok(())
}

// Closed form integral for MJS = 1/2.
fn charge(v: f64) -> f64 {
    if v < 0. {
        2. * PS * CS * (1. - (1. - v / PS).sqrt())
    } else {
        CS * v * (1. + v / (4. * PS))
    }
}

#[test]
fn step_across_zero_conserves_charge_behind_series_resistance() -> Result<(), Error> {
    let dt = 1e-9;
    for (polarity, sign) in BOTH {
        for r in [0., RC] {
            let net = fixture(polarity, r, -sign)?.with_bipolar_substrate("Q", "s", SUB)?;
            let mut run = net.transient(Integration::Trapezoidal)?;
            let before = run.clone();
            assert!(run.step(dt, &[("S", f64::NAN)]).is_err());
            let point = run.step(dt, &[("S", sign * 0.3)])?;
            assert_eq!(point, before.clone().step(dt, &[("S", sign * 0.3)])?);
            let [ic, ib, ie, is] = point.bipolar_terminal_currents("Q")?;
            // Bisect in branch current. The internal collector rises by R * I.
            let (mut lo, mut hi) = (0_f64, (charge(0.3) - charge(-1.)) / dt);
            for _ in 0..60 {
                let mid = lo.midpoint(hi);
                let trial = (charge((-r).mul_add(mid, 0.3)) - charge(-1.)) / dt;
                if mid < trial {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            assert!(sign.mul_add(-lo, is).abs() < 1e-12);
            assert!((is + point.current("S")?).abs() < 1e-15);
            assert!((ic + ib + ie + is).abs() < 1e-16);
            run.restart();
            let held = run.step(dt * 2., &[("S", sign * 0.3)])?;
            let residual = held.bipolar_terminal_currents("Q")?[3];
            if r == 0. {
                assert!(residual.abs() < 1e-16);
            } else {
                assert!(sign * residual > 0. && residual.abs() < is.abs());
            }
        }
    }
    Ok(())
}

#[test]
fn floating_substrate_only_gets_a_path_in_time_analysis() -> Result<(), Error> {
    let make = |params| {
        Circuit::new([
            ("S", "0", "s", Current(1e-3)),
            ("Q", "0", "0", Bipolar("0", BipolarModel::default())),
        ])?
        .with_bipolar_substrate("Q", "s", params)
    };
    let net = make(BipolarSubstrate { mjs: 0., ..SUB })?;
    assert!(matches!(net.op(), Err(Error::Singular(_))));
    assert!(net.ac(1e6, &[]).is_err());
    let mut run = net.transient_with_ic(Integration::BackwardEuler, &[])?;
    for step in 1..=4 {
        let t = f64::from(step) * 1e-9;
        let result = run.step(t, &[])?;
        assert!((result.voltage("s")? - t * 1e-3 / CS).abs() < 1e-10);
    }
    assert!(
        make(BipolarSubstrate::default())?
            .transient_point(1e9, &[])
            .is_err()
    );
    Ok(())
}

#[test]
fn explicit_ic_resets_substrate_and_supports_the_logarithmic_limit() -> Result<(), Error> {
    let sub = BipolarSubstrate { mjs: 1., ..SUB };
    let net = fixture(Polarity::Npn, 0., -PS)?
        .with_bipolar_substrate("Q", "s", sub)?
        .with_bipolar_dynamics("Q", BipolarDynamics::default())?;
    let mut run = net.transient(Integration::BackwardEuler)?;
    run.set_bipolar_ic("Q", 0., 0.)?;
    let [_, _, _, is] = run.step(1e-9, &[])?.bipolar_terminal_currents("Q")?;
    let expected = -PS * CS * 2_f64.ln() / 1e-9;
    assert!((is - expected).abs() < 1e-14);
    Ok(())
}

#[test]
fn validates_binding_and_keeps_three_terminal_calls_unchanged() -> Result<(), Error> {
    let make = || fixture(Polarity::Npn, RC, 0.);
    for params in [
        BipolarSubstrate { cjs: -CS, ..SUB },
        BipolarSubstrate { vjs: 0., ..SUB },
        BipolarSubstrate { mjs: -0.1, ..SUB },
        BipolarSubstrate {
            mjs: f64::NAN,
            ..SUB
        },
    ] {
        assert!(make()?.with_bipolar_substrate("Q", "s", params).is_err());
    }
    assert!(make()?.with_bipolar_substrate("Q", "absent", SUB).is_err());
    assert!(make()?.with_bipolar_substrate("V", "s", SUB).is_err());
    assert!(
        make()?
            .with_bipolar_substrate("Q", "s", SUB)?
            .with_bipolar_substrate("Q", "0", SUB)
            .is_err()
    );
    let input = [("S", C::ONE), ("V", C::ONE)];
    let plain = make()?.ac(1e6, &input)?;
    assert_eq!(plain.bipolar_terminal_currents("Q")?[3], C::ZERO);
    let zero = make()?.with_bipolar_substrate("Q", "s", BipolarSubstrate::default())?;
    assert_eq!(zero.ac(1e6, &input)?, plain);
    Ok(())
}
