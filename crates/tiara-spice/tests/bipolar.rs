//! Independent Ebers-Moll oracle (TIARA-klgf.24.1.1). Terminal currents flow in.
const BF: f64 = 125.0;
const BR: f64 = 3.0;
const IS: f64 = 2e-15;
const GMIN: f64 = 1e-12;
const K: f64 = 1.380_649e-23;
const Q: f64 = 1.602_176_634e-19;
const T: f64 = 300.15;

use tiara_spice::{
    BipolarModel, Circuit,
    Element::{Bipolar, Resistor, Voltage},
    Error, Polarity,
};
const VT: f64 = K * T / Q;
/// Junction transport alone, before adding the independent parallel shunt.
fn junction(v: f64) -> f64 {
    IS * (v / VT).exp_m1()
}

/// (ic, ib, ie) into the terminals for node voltages vb, vc, ve.
fn oracle(p: Polarity, vb: f64, vc: f64, ve: f64) -> (f64, f64, f64) {
    let s = match p {
        Polarity::Npn => 1.0,
        Polarity::Pnp => -1.0,
    };
    let (i_f, i_r) = (junction(s * (vb - ve)), junction(s * (vb - vc)));
    let ic = i_f - i_r - i_r / BR;
    let ib = i_f / BF + i_r / BR;
    (
        GMIN.mul_add(vc - vb, s * ic),
        GMIN.mul_add(vb - ve + vb - vc, s * ib),
        GMIN.mul_add(ve - vb, -s * (ic + ib)),
    )
}

fn close(a: f64, b: f64) {
    assert!(
        (a - b).abs() <= 1e-9_f64.mul_add(b.abs(), 1e-16),
        "{a:e} expected {b:e}"
    );
}

fn model(polarity: Polarity) -> BipolarModel {
    BipolarModel {
        polarity,
        forward_beta: BF,
        reverse_beta: BR,
        saturation_current: IS,
        ..BipolarModel::default()
    }
}

#[test]
fn forward_reverse_saturation_and_cutoff_preserve_terminal_kcl() -> Result<(), Error> {
    for (p, s) in [(Polarity::Npn, 1.), (Polarity::Pnp, -1.)] {
        let circuit = Circuit::new([
            ("VB", "b", "0", Voltage(0.)),
            ("VC", "c", "0", Voltage(0.)),
            ("VE", "e", "0", Voltage(0.)),
            ("Q", "c", "e", Bipolar("b", model(p))),
        ])?;
        for (vbe, vbc) in [(0.65, -5.), (-5., 0.65), (0.7, 0.6), (-5., -5.), (0., 0.)] {
            let ve = 1.5;
            let vb = f64::mul_add(s, vbe, ve);
            let vc = (-s).mul_add(vbc, vb);
            let point = circuit.op_with(&[("VB", vb), ("VC", vc), ("VE", ve)])?;
            let (ic, ib, ie) = oracle(p, vb, vc, ve);
            let currents = point.bipolar_currents("Q")?;
            for ((i, want), source) in currents
                .into_iter()
                .zip([ic, ib, ie])
                .zip(["VC", "VB", "VE"])
            {
                close(i, want);
                close(-point.current(source)?, want);
            }
            close(point.current("Q")?, ic);
            close(currents.iter().sum(), 0.);
            assert!(point.bipolar_currents("VB").is_err());
        }
    }
    Ok(())
}
/// Finds the root of a decreasing function by bisection.
fn bisect(mut lo: f64, mut hi: f64, f: impl Fn(f64) -> f64) -> f64 {
    for _ in 0..200 {
        let mid = lo.midpoint(hi);
        if f(mid) > 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo.midpoint(hi)
}

/// 5 V through rb into the base, 10 V through rc into the collector, emitter grounded.
fn biased(rb: f64, rc: f64) -> (f64, f64, f64, f64) {
    let vc_at = |vb: f64| {
        bisect(-1.0, 11.0, |vc| {
            (10.0 - vc) / rc - oracle(Polarity::Npn, vb, vc, 0.0).0
        })
    };
    let vb = bisect(0.0, 1.0, |vb| {
        (5.0 - vb) / rb - oracle(Polarity::Npn, vb, vc_at(vb), 0.0).1
    });
    let vc = vc_at(vb);
    let (ic, ib, _) = oracle(Polarity::Npn, vb, vc, 0.0);
    (vb, vc, ib, ic)
}

#[test]
fn resistor_biased_stage_is_forward_active_then_saturates() -> Result<(), Error> {
    for rc in [1e3, 10e3] {
        let rb = 100e3;
        let stage = Circuit::new([
            ("VB", "input", "0", Voltage(5.)),
            ("VC", "rail", "0", Voltage(10.)),
            ("RB", "input", "b", Resistor(rb)),
            ("RC", "rail", "c", Resistor(rc)),
            ("Q", "c", "0", Bipolar("b", model(Polarity::Npn))),
        ])?;
        let (vb, vc, ib, ic) = biased(rb, rc);
        let point = stage.op()?;
        close(point.voltage("b")?, vb);
        close(point.voltage("c")?, vc);
        close(point.current("RC")?, ic);
        close(point.current("RB")?, ib);
        assert!(if rc < 5e3 {
            vc > vb
        } else {
            vc < 0.2 && ic < BF * ib * 0.5
        });
    }
    Ok(())
}

#[test]
fn invalid_parameters_and_floating_transistors_are_rejected() -> Result<(), Error> {
    let valid = BipolarModel::default();
    for invalid in [
        BipolarModel {
            forward_beta: 0.,
            ..valid
        },
        BipolarModel {
            forward_early: Some(-1.),
            ..valid
        },
        BipolarModel {
            reverse_knee: Some(0.),
            ..valid
        },
        BipolarModel {
            emitter_leakage: f64::NAN,
            ..valid
        },
        BipolarModel {
            reverse_emission: f64::INFINITY,
            ..valid
        },
        BipolarModel {
            base_resistance: -1.,
            ..valid
        },
        BipolarModel {
            minimum_base_resistance: Some(11.),
            base_resistance: 10.,
            ..valid
        },
        BipolarModel {
            collector_resistance: f64::NAN,
            ..valid
        },
        BipolarModel {
            emitter_resistance: -1.,
            ..valid
        },
        BipolarModel {
            half_resistance_current: -1.,
            ..valid
        },
    ] {
        assert!(matches!(
            Circuit::new([("Q", "c", "0", Bipolar("b", invalid))]),
            Err(Error::InvalidValue(_))
        ));
    }
    let floating = Circuit::new([
        ("R", "x", "0", Resistor(1.)),
        ("Q", "c", "e", Bipolar("b", valid)),
    ])?;
    assert!(matches!(floating.op(), Err(Error::Singular(_))));
    assert!(matches!(
        Circuit::new([("Q", "c", "0", Bipolar("", valid))]),
        Err(Error::EmptyName)
    ));
    Ok(())
}

#[test]
fn small_signal_gain_tracks_the_bias_and_load() -> Result<(), Error> {
    use tiara_spice::Complex64 as C;
    for voltage in [0.55, 0.64] {
        let circuit = Circuit::new([
            ("VB", "b", "0", Voltage(voltage)),
            ("VC", "rail", "0", Voltage(9.)),
            ("RC", "rail", "c", Resistor(1000.)),
            ("Q", "c", "0", Bipolar("b", model(Polarity::Npn))),
        ])?;
        let delta = 1e-6;
        let output = |v| circuit.op_with(&[("VB", v)])?.voltage("c");
        let slope = (output(voltage + delta)? - output(voltage - delta)?) / (2. * delta);
        let point = circuit.ac(1e3, &[("VB", C::I)])?;
        let gain = point.voltage("c")?;
        assert!(gain.im < 0. && (gain.im - slope).abs() < 1e-7 * slope.abs());
        close(gain.re, 0.);
        let [ic, ib, ie] = point.bipolar_currents("Q")?;
        close((ic + ib + ie).norm(), 0.);
        close((ic - point.current("RC")?).norm(), 0.);
    }
    Ok(())
}

#[test]
fn transient_recomputes_both_junctions_with_diode_and_capacitive_load() -> Result<(), Error> {
    use tiara_spice::{
        DiodeModel,
        Element::{Capacitor, Diode},
        Integration,
    };
    let circuit = Circuit::new([
        ("V", "s", "0", Voltage(4.)),
        ("RC", "s", "c", Resistor(1000.)),
        ("VB", "b", "0", Voltage(0.)),
        ("Q", "c", "0", Bipolar("b", model(Polarity::Npn))),
        ("D", "0", "c", Diode(DiodeModel::default())),
        ("C", "c", "0", Capacitor(1e-6)),
    ])?;
    let mut previous = circuit.op()?.voltage("c")?;
    let mut run = circuit.transient(Integration::BackwardEuler)?;
    let dt = 1e-4;
    for (i, vb) in (1..).zip([0.63, 0.66, 0.69, 0.66, 0.]) {
        let point = run.step(f64::from(i) * dt, &[("VB", vb)])?;
        let vc = point.voltage("c")?;
        let (ic, ib, _) = oracle(Polarity::Npn, vb, vc, 0.);
        close(point.current("Q")?, ic);
        close(-point.current("VB")?, ib);
        let cap = 1e-6 * (vc - previous) / dt;
        close(point.current("C")?, cap);
        close(point.current("RC")? + point.current("D")?, cap + ic);
        previous = vc;
    }
    Ok(())
}

// TIARA-klgf.24.3.1. Compare private junctions to an independently wired
// resistor network. Reversing all DC sources leaves AC gain unchanged.
#[test]
fn terminal_resistances_match_external_resistors() -> Result<(), Error> {
    use tiara_spice::Complex64 as C;
    let mut mirrored = None;
    for (polarity, sign) in [(Polarity::Npn, 1.), (Polarity::Pnp, -1.)] {
        let q = BipolarModel {
            polarity,
            collector_resistance: 10.,
            base_resistance: 1000.,
            emitter_resistance: 2.,
            ..BipolarModel::default()
        };
        let supplies = [
            ("VC", "c", "0", Voltage(3. * sign)),
            ("VB", "b", "0", Voltage(sign)),
            ("VE", "e", "0", Voltage(0.2 * sign)),
        ];
        let lumped = Circuit::new(
            supplies
                .into_iter()
                .chain([("Q", "c", "e", Bipolar("b", q))]),
        )?;
        let outside = Circuit::new(supplies.into_iter().chain([
            ("RC", "c", "ci", Resistor(10.)),
            ("RB", "b", "bi", Resistor(1000.)),
            ("RE", "e", "ei", Resistor(2.)),
            (
                "Q",
                "ci",
                "ei",
                Bipolar(
                    "bi",
                    BipolarModel {
                        polarity,
                        ..BipolarModel::default()
                    },
                ),
            ),
        ]))?;
        let dc = lumped.op()?;
        assert!(dc.voltage("Q").is_err());
        let driven = [("VB", C::I)];
        let ac = lumped.ac(1000., &driven)?;
        let reference = outside.ac(1000., &driven)?;
        let phasors = ac.bipolar_currents("Q")?;
        assert!(phasors[0].im > 1e-3);
        let npn = *mirrored.get_or_insert(phasors);
        let currents = dc.bipolar_currents("Q")?;
        let expected = outside.op()?.bipolar_currents("Q")?;
        for (i, source) in ["VC", "VB", "VE"].into_iter().enumerate() {
            close(currents[i], expected[i]);
            close(currents[i], -dc.current(source)?);
            close(phasors[i].im, -reference.current(source)?.im);
            close(phasors[i].im, npn[i].im);
            close(phasors[i].re, 0.);
        }
    }
    Ok(())
}

#[test]
fn current_crowding_reduces_the_base_voltage_drop() -> Result<(), Error> {
    for (polarity, sign) in [(Polarity::Npn, 1.), (Polarity::Pnp, -1.)] {
        let q = BipolarModel {
            base_resistance: 1000.,
            minimum_base_resistance: Some(100.),
            half_resistance_current: 10e-6,
            ..model(polarity)
        };
        let circuit = Circuit::new([
            ("VC", "c", "0", Voltage(3. * sign)),
            ("VB", "b", "0", Voltage(0.)),
            ("Q", "c", "0", Bipolar("b", q)),
        ])?;
        let mut previous = q.base_resistance;
        for vb in [0.6, 0.7, 0.8] {
            let point = circuit.op_with(&[("VB", sign * vb)])?;
            let [ic, ib, _] = point.bipolar_currents("Q")?;
            // Recover Vbe from the collector current without using the
            // model's spreading-resistance or current-crowding equations.
            let internal = bisect(0., vb, |b| {
                sign * (ic - oracle(polarity, sign * b, sign * 3., 0.).0)
            });
            let rb = (vb - internal) / (sign * ib);
            assert!(100. < rb && rb < previous, "effective RB = {rb}");
            previous = rb;
        }
    }
    Ok(())
}

#[test]
fn reverse_leakage_and_ac_slope_use_their_own_emission_factor() -> Result<(), Error> {
    let leak = 1e-8;
    let emission = 3.;
    for (p, s) in [(Polarity::Npn, 1.), (Polarity::Pnp, -1.)] {
        let part = BipolarModel {
            collector_leakage: leak,
            collector_leak_emission: emission,
            ..model(p)
        };
        let v = 6. * VT;
        let c = Circuit::new([
            ("VC", "c", "0", Voltage(s * v)),
            ("Q", "c", "0", Bipolar("0", part)),
        ])?;
        let current = |bias| c.op_with(&[("VC", bias)])?.current("Q");
        let want = leak.mul_add(
            -(-v / (emission * VT)).exp_m1(),
            GMIN.mul_add(v, -(1. + 1. / BR) * junction(-v)),
        );
        close(current(s * v)?, s * want);
        let slope = c
            .ac(1., &[("VC", tiara_spice::Complex64::ONE)])?
            .current("Q")?
            .re;
        let h = 1e-6;
        close(
            slope,
            (current(s.mul_add(v, h))? - current(s.mul_add(v, -h))?) / (2. * h),
        );
        close(
            slope,
            (1. + 1. / BR).mul_add(
                IS * (-v / VT).exp() / VT,
                leak * (-v / (emission * VT)).exp() / (emission * VT) + GMIN,
            ),
        );
    }
    Ok(())
}

#[test]
fn dynamic_base_resistance_ac_matches_terminal_dc_derivatives() -> Result<(), Error> {
    for (polarity, sign) in [(Polarity::Npn, 1.), (Polarity::Pnp, -1.)] {
        for half in [0., 20e-6] {
            let part = BipolarModel {
                base_resistance: 200.,
                minimum_base_resistance: Some(20.),
                half_resistance_current: half,
                forward_early: Some(40.),
                forward_knee: Some(0.002),
                ..model(polarity)
            };
            for (vb, vc) in [(0.7, 3.), (-1., -1.64)] {
                let c = Circuit::new([
                    ("VC", "c", "0", Voltage(vc * sign)),
                    ("VB", "b", "0", Voltage(vb * sign)),
                    ("Q", "c", "0", Bipolar("b", part)),
                ])?;
                for (source, v) in [("VB", vb * sign), ("VC", vc * sign)] {
                    let h = 2e-6;
                    let plus = c.op_with(&[(source, v + h)])?.bipolar_currents("Q")?;
                    let minus = c.op_with(&[(source, v - h)])?.bipolar_currents("Q")?;
                    let ac = c
                        .ac(1., &[(source, tiara_spice::Complex64::ONE)])?
                        .bipolar_currents("Q")?;
                    for ((a, b), g) in plus.into_iter().zip(minus).zip(ac) {
                        let slope = (a - b) / (2. * h);
                        assert!(
                            (g.re - slope).abs() < 2e-7_f64.mul_add(slope.abs(), 1e-11),
                            "{source} {half} {g} vs {slope}"
                        );
                    }
                }
            }
        }
    }
    Ok(())
}
