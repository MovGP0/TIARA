//! Independent charge checks for TIARA-klgf.24.4.1.
use spicesharp::{
    BipolarDynamics, BipolarModel, Circuit, Complex64,
    Element::{Bipolar, Voltage},
    Integration, Polarity,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const IS: f64 = 1e-16;
const GMIN: f64 = 1e-12;

fn vt() -> f64 {
    1.380_622_6e-23 * 300.15 / 1.602_191_8e-19
}

/// One junction: depletion `cj, vj, m` and transit time `tau` (TF for BE, TR for BC).
#[derive(Clone, Copy)]
struct Junction {
    cj: f64,
    vj: f64,
    m: f64,
    tau: f64,
}

impl Junction {
    /// Closed-form charge below FC*VJ; the diode current carries GMIN as the model's does.
    /// With m = 0 the depletion term reduces to cj * v, so one formula covers both cases.
    fn charge(self, v: f64) -> f64 {
        let diode = IS.mul_add((v / vt()).exp_m1(), GMIN * v);
        let depletion =
            self.vj * self.cj * (1.0 - (1.0 - v / self.vj).powf(1.0 - self.m)) / (1.0 - self.m);
        self.tau.mul_add(diode, depletion)
    }
    fn zero_bias_capacitance(self) -> f64 {
        self.tau.mul_add(IS / vt() + GMIN, self.cj)
    }
}

// VJE = 1.5 keeps a 0.7 V forward bias below FC*VJE = 0.75, so TF charge is visible.
const LINEAR: [Junction; 2] = [
    Junction {
        cj: 2e-12,
        vj: 1.5,
        m: 0.0,
        tau: 1e-8,
    },
    Junction {
        cj: 1e-12,
        vj: 0.75,
        m: 0.0,
        tau: 5e-8,
    },
];
const GRADED: [Junction; 2] = [
    Junction {
        cj: 2e-12,
        vj: 1.5,
        m: 0.33,
        tau: 1e-8,
    },
    Junction {
        cj: 1e-12,
        vj: 0.75,
        m: 0.5,
        tau: 5e-8,
    },
];
const POLARITIES: [(Polarity, f64); 2] = [(Polarity::Npn, 1.0), (Polarity::Pnp, -1.0)];

fn build(
    polarity: Polarity,
    [be, bc]: [Junction; 2],
) -> Result<Circuit<'static>, Box<dyn std::error::Error>> {
    let model = BipolarModel {
        polarity,
        saturation_current: IS,
        ..BipolarModel::default()
    };
    let params = BipolarDynamics {
        cje: be.cj,
        vje: be.vj,
        mje: be.m,
        tf: be.tau,
        cjc: bc.cj,
        vjc: bc.vj,
        mjc: bc.m,
        tr: bc.tau,
        ..BipolarDynamics::default()
    };
    Ok(Circuit::new([
        ("VC", "c", "0", Voltage(0.0)),
        ("VB", "b", "0", Voltage(0.0)),
        ("Q", "c", "0", Bipolar("b", model)),
    ])?
    .with_bipolar_dynamics("Q", params)?)
}

fn close(actual: f64, expected: f64, scale: f64) -> bool {
    (actual - expected).abs() <= 1e-10 * scale
}

#[test]
fn zero_bias_ac_reactive_currents_follow_junction_capacitances() -> TestResult {
    let hz = 1e6;
    let w = std::f64::consts::TAU * hz;
    for (polarity, _) in POLARITIES {
        for junctions @ [be, bc] in [LINEAR, GRADED] {
            let point = build(polarity, junctions)?.ac(hz, &[("VB", Complex64::ONE)])?;
            let [ic, ib, ie] = point.bipolar_currents("Q")?;
            let (cbe, cbc) = (be.zero_bias_capacitance(), bc.zero_bias_capacitance());
            let scale = w * (cbe + cbc);
            // Polarity flips both the junction voltage and the terminal current: no net sign.
            assert!(close(ib.im, w * (cbe + cbc), scale), "ib {ib}");
            assert!(close(ic.im, -w * cbc, scale), "ic {ic}");
            assert!(close(ie.im, -w * cbe, scale), "ie {ie}");
            assert!((ic + ib + ie).norm() <= 1e-9 * scale, "KCL");
        }
    }
    Ok(())
}

#[test]
fn backward_euler_bias_step_adds_charge_difference_over_step() -> TestResult {
    let step = 1e-9;
    for (polarity, p) in POLARITIES {
        for junctions @ [be, bc] in [LINEAR, GRADED] {
            let bias = [("VB", 0.7 * p), ("VC", 2.0 * p)];
            let circuit = build(polarity, junctions)?;
            // The static currents (BF, GMIN, ...) come from the solver itself and are subtracted.
            let statics = circuit.op_with(&bias)?.bipolar_currents("Q")?;
            let [sc, sb, se] = statics;
            let emitter_charge = be.charge(0.7) - be.charge(0.0);
            let collector_charge = bc.charge(-1.3) - bc.charge(0.0);
            let expected = [
                p.mul_add(-collector_charge / step, sc),
                p.mul_add((emitter_charge + collector_charge) / step, sb),
                p.mul_add(-emitter_charge / step, se),
            ];
            let scale = (emitter_charge.abs() + collector_charge.abs()) / step;
            let static_scale = statics.iter().map(|i| i.abs()).sum::<f64>();
            let mut first: Option<[f64; 3]> = None;
            for _restart in 0..2 {
                let mut run = circuit.transient(Integration::BackwardEuler)?;
                let stepped = run.step(step, &bias)?.bipolar_currents("Q")?;
                let held = run.step(2.0 * step, &bias)?.bipolar_currents("Q")?;
                for (k, (got, want)) in stepped.iter().zip(expected).enumerate() {
                    assert!(
                        close(*got, want, scale),
                        "{polarity:?} step {k}: {got} vs {want}"
                    );
                }
                for (got, want) in held.iter().zip(statics) {
                    assert!(close(*got, want, static_scale), "held {got} vs {want}");
                }
                assert!(stepped.iter().sum::<f64>().abs() <= 1e-9 * scale, "KCL");
                if let Some(previous) = first.replace(stepped) {
                    assert_eq!(
                        previous.map(f64::to_bits),
                        stepped.map(f64::to_bits),
                        "restart"
                    );
                }
            }
        }
    }
    Ok(())
}

#[test]
fn explicit_bias_restart_and_rejected_steps_preserve_history() -> TestResult {
    for (polarity, sign) in POLARITIES {
        let circuit = build(polarity, GRADED)?;
        let mut run = circuit.transient_with_ic(Integration::Trapezoidal, &[])?;
        assert!(run.set_bipolar_ic("V", 0., 0.).is_err());
        assert!(run.set_bipolar_ic("Q", f64::NAN, 0.).is_err());
        run.set_bipolar_ic("Q", sign * 0.68, sign * 2.)?;
        let initial = [("VB", sign * 0.68), ("VC", sign * 2.)];
        let op = circuit.op_with(&initial)?;
        let fixed = run.step(1e-9, &initial)?;
        for (dc, held) in op
            .bipolar_currents("Q")?
            .into_iter()
            .zip(fixed.bipolar_currents("Q")?)
        {
            assert!((dc - held).abs() < 1e-14);
        }
        assert!(run.set_bipolar_ic("Q", 0., 0.).is_err());
        let next = [("VB", sign * 0.7), ("VC", sign * 2.)];
        run.step(2e-9, &next)?;
        let mut checkpoint = run.clone();
        assert!(run.step(3e-9, &[("VB", f64::MAX)]).is_err());
        assert_eq!(run.step(3e-9, &initial)?, checkpoint.step(3e-9, &initial)?);
        run.restart();
        let recovered = run.step(5e-9, &next)?;
        let mut fresh = circuit.transient_with_ic(Integration::BackwardEuler, &[])?;
        fresh.set_bipolar_ic("Q", sign * 0.68, sign * 2.)?;
        let expected = fresh.step(2e-9, &next)?;
        for (a, b) in recovered
            .bipolar_currents("Q")?
            .into_iter()
            .zip(expected.bipolar_currents("Q")?)
        {
            assert!((a - b).abs() < 1e-14);
        }
    }
    Ok(())
}

#[test]
fn steady_bias_survives_phase_delay_and_unequal_time_steps() -> TestResult {
    let params = BipolarDynamics {
        tf: 6e-9,
        ptf: 60.,
        cje: 10e-12,
        cjc: 5e-12,
        xcjc: 0.6,
        ..BipolarDynamics::default()
    };
    let model = BipolarModel {
        base_resistance: 15.,
        ..BipolarModel::default()
    };
    let circuit = Circuit::new([
        ("VC", "c", "0", Voltage(3.)),
        ("VB", "b", "0", Voltage(0.75)),
        ("Q", "c", "0", Bipolar("b", model)),
    ])?
    .with_bipolar_dynamics("Q", params)?;
    let dc = circuit.op()?.bipolar_currents("Q")?;
    let mut run = circuit.transient(Integration::Trapezoidal)?;
    for t in [1e-10, 2e-10, 1e-9, 7e-9, 8e-9] {
        let currents = run.step(t, &[])?.bipolar_currents("Q")?;
        for (got, want) in currents.into_iter().zip(dc) {
            assert!((got - want).abs() < 1e-13, "{got} vs {want}");
        }
    }
    Ok(())
}

#[test]
fn invalid_storage_parameters_and_bindings_are_rejected() -> TestResult {
    let default = BipolarDynamics::default();
    let circuit = || Circuit::new([("Q", "c", "0", Bipolar("b", BipolarModel::default()))]);
    for bad in [
        BipolarDynamics { tf: -1., ..default },
        BipolarDynamics {
            ptf: f64::NAN,
            ..default
        },
        BipolarDynamics {
            cje: -1.,
            ..default
        },
        BipolarDynamics { vjc: 0., ..default },
        BipolarDynamics { fc: 1., ..default },
        BipolarDynamics {
            xcjc: 1.1,
            ..default
        },
        BipolarDynamics { mje: 1., ..default },
        BipolarDynamics {
            tr: f64::INFINITY,
            ..default
        },
    ] {
        assert!(circuit()?.with_bipolar_dynamics("Q", bad).is_err());
    }
    assert!(circuit()?.with_bipolar_dynamics("X", default).is_err());
    assert!(
        circuit()?
            .with_bipolar_dynamics("Q", default)?
            .with_bipolar_dynamics("Q", default)
            .is_err()
    );
    Ok(())
}

#[test]
fn dc_does_not_evaluate_unused_transit_charge() -> TestResult {
    let parts = [
        ("VC", "c", "0", Voltage(0.1)),
        ("VB", "b", "0", Voltage(0.7)),
        ("Q", "c", "0", Bipolar("b", BipolarModel::default())),
    ];
    // This small VTF would overflow the exponential in the charge model.
    let params = BipolarDynamics {
        tf: 1e-9,
        xtf: 1.,
        vtf: 1e-5,
        ..BipolarDynamics::default()
    };
    let circuit = Circuit::new(parts)?.with_bipolar_dynamics("Q", params)?;
    assert_eq!(circuit.op()?, Circuit::new(parts)?.op()?);
    assert!(circuit.transient(Integration::BackwardEuler).is_err());
    Ok(())
}

#[test]
fn external_trials_hold_internal_voltage_and_integrate_signed_charge() -> TestResult {
    use spicesharp::BipolarStep;
    for (polarity, sign) in [(Polarity::Npn, 1.), (Polarity::Pnp, -1.)] {
        let model = BipolarModel {
            polarity,
            base_resistance: 100.,
            ..Default::default()
        };
        let params = BipolarDynamics {
            cje: 2e-12,
            mje: 0.,
            ..Default::default()
        };
        let c = Circuit::new([
            ("VB", "b", "0", Voltage(-sign)),
            ("Q", "0", "0", Bipolar("b", model)),
        ])?
        .with_bipolar_dynamics("Q", params)?;
        let state = c.bipolar_initial("Q", -0.25 * sign, 0.)?;
        let edge = c.bipolar_bias(&[("Q", state, [true, false, false, false])])?;
        assert!((0.0075_f64.mul_add(-sign, edge.point.current("VB")?)).abs() < 1e-14);
        let step = BipolarStep {
            previous: state,
            carry: [0.; 4],
        };
        let solve = |dt| c.transient_trial(dt, 5e9, &[], &[], &[("Q", step)]);
        assert!(solve(-1.).is_err());
        let next = solve(2e-10)?;
        let (charge, derivative) = next.bipolar["Q"].storage();
        // Euler with dt = R*C halves the remaining voltage, apart from GMIN.
        assert!((0.625_f64.mul_add(params.cje, charge[0])).abs() < 1e-21);
        assert!((derivative[0] + 0.00375).abs() < 1e-12);
        assert!((derivative[0].mul_add(sign, next.point.current("VB")?)).abs() < 2e-12);
    }
    Ok(())
}

#[test]
fn external_phase_uses_elapsed_time_even_with_trapezoidal_slope() -> TestResult {
    use spicesharp::BipolarStep;
    let params = BipolarDynamics {
        tf: 1e-9,
        ptf: 1_f64.to_degrees(),
        ..Default::default()
    };
    let c = Circuit::new([
        ("VB", "b", "0", Voltage(0.6)),
        ("VC", "c", "0", Voltage(1.)),
        ("Q", "c", "0", Bipolar("b", BipolarModel::default())),
    ])?
    .with_bipolar_dynamics("Q", params)?;
    let previous = c.bipolar_initial("Q", 0., 0.)?;
    let step = BipolarStep {
        previous,
        ..Default::default()
    };
    let trial = c.transient_trial(1e-9, 2e9, &[], &[], &[("Q", step)])?;
    // At dt equal to the delay the second-order transport weight is 3/(1+3+3).
    let forward = IS.mul_add((0.6 / vt()).exp_m1(), GMIN * 0.6);
    let reverse = IS.mul_add((-0.4 / vt()).exp_m1(), -GMIN * 0.4);
    let want = (3_f64 / 7.).mul_add(forward, -2. * reverse);
    assert!((trial.point.current("Q")? - want).abs() < 1e-15);
    Ok(())
}
