//! TIARA-8a4.2.95.9.8.2: pick the 1N4001 card out of a mixed library and solve
//! .OP with the diode forward and reversed. The expected values are worked out
//! by scalar bisection, not copied from an earlier run.
use super::{AcSweep, Kind, Network, ac_sweep, operating_point};
use tiara_circuit::proteus::operating_point::Branch;
use tiara_format_spice_library::selection::select;

const LIBRARY: &str = "* original synthetic diode library\n\
.model DZX D(IS=1p N=1 VENDOR_UNKNOWN=1)\n\
.model 1N4001 D(IS=10n N=1.5 RS=3)\n";
const K: f64 = 1.380_649e-23;
const Q: f64 = 1.602_176_634e-19;
const T: f64 = 300.15;
const VT: f64 = K * T / Q;
const IS: f64 = 10e-9;
const N: f64 = 1.5;
const RS: f64 = 3.0;
const R: f64 = 1000.0;
const VS: f64 = 9.0;
const GMIN: f64 = 1e-12;

fn selected_model() -> Result<String, String> {
    let cards = select([LIBRARY], ["1N4001"])
        .map_err(|error| error.to_string())?
        .ok_or("1N4001 was not selected")?;
    let text = cards.join("\n");
    let upper = text.to_ascii_uppercase();
    if !upper.contains(".MODEL 1N4001") {
        return Err(format!("target card missing: {text}"));
    }
    for refused in ["<ENCRYPTED", "DZX", "VENDOR_UNKNOWN="] {
        if upper.contains(refused) {
            return Err(format!("selection holds {refused}: {text}"));
        }
    }
    Ok(text)
}

fn fixture(ends: [usize; 2]) -> Result<Network, String> {
    Ok(Network {
        nets: 3,
        ground: 2,
        sources: [(0, 0)].into(),
        branches: vec![
            Branch {
                ends: [0, 2],
                kind: Kind::Voltage(VS),
            },
            Branch {
                ends: [0, 1],
                kind: Kind::Resistance(R),
            },
            Branch {
                ends,
                kind: Kind::Diode(0),
            },
        ],
        cards: vec![selected_model()?],
    })
}

fn simulate(ends: [usize; 2]) -> Result<(f64, f64), String> {
    let v = operating_point(&fixture(ends)?)?;
    let [src, out, 0.0] = v.as_slice() else {
        return Err("Missing net or incorrect ground.".into());
    };
    Ok((*src, *out))
}

/// Shockley current through the intrinsic junction, with gmin across it.
fn junction_current(vd: f64) -> f64 {
    GMIN.mul_add(vd, IS * (vd / (N * VT)).exp_m1())
}

/// Bisection on the intrinsic junction voltage. `s` is +1 when the anode is
/// at `out` and -1 when it is at ground. Returns (vd, v(out)).
fn expected_out(s: f64) -> Result<(f64, f64), String> {
    let out_of = |vd: f64| s * junction_current(vd).mul_add(RS, vd);
    let residual = |vd: f64| (-s).mul_add(junction_current(vd), (VS - out_of(vd)) / R);
    let (mut lo, mut hi) = (-VS, VS);
    let low_positive = residual(lo).is_sign_positive();
    if low_positive == residual(hi).is_sign_positive() {
        return Err("KCL residual does not change sign".into());
    }
    for _ in 0..200 {
        let mid = lo.midpoint(hi);
        if residual(mid).is_sign_positive() == low_positive {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let vd = lo.midpoint(hi);
    let out = out_of(vd);
    if vd.is_finite() && out.is_finite() {
        Ok((vd, out))
    } else {
        Err("nonfinite KCL solution".into())
    }
}

#[test]
fn forward_1n4001_matches_bisected_kcl() -> Result<(), String> {
    let (src, out) = simulate([1, 2])?;
    let (_, expected) = expected_out(1.0)?;
    let (current, expected_current) = ((src - out) / R, (VS - expected) / R);
    if (src - VS).abs() > 1e-9 || current <= 1e-3 || expected_current <= 1e-3 {
        return Err(format!(
            "forward current {current} A, expected {expected_current} A"
        ));
    }
    if (out - expected).abs() > 1e-6 {
        return Err(format!("v(out) {out} V, expected {expected} V"));
    }
    Ok(())
}

#[test]
fn reversed_1n4001_leaks_saturation_current() -> Result<(), String> {
    let (src, out) = simulate([2, 1])?;
    let (vd, expected) = expected_out(-1.0)?;
    let tolerance = 1e-5 * IS; // also covers a cubic reverse tail below 1e-5 IS
    let expected_leakage = (VS - expected) / R;
    if (expected_leakage + GMIN.mul_add(vd, -IS)).abs() > tolerance {
        return Err(format!(
            "bisection {expected_leakage} A misses the -IS + gmin*v asymptote"
        ));
    }
    if (expected_leakage - IS).abs() > GMIN.mul_add(VS, tolerance) {
        return Err(format!(
            "expected leakage {expected_leakage} A is not near IS"
        ));
    }
    let leakage = (src - out) / R;
    if (leakage - expected_leakage).abs() > tolerance {
        return Err(format!(
            "leakage {leakage} A, expected {expected_leakage} A"
        ));
    }
    Ok(())
}

#[test]
fn rejects_encrypted_and_unsupported_cards() -> Result<(), String> {
    assert!(select(["<Encrypted Library>\n.model 1N4001 D"], ["1N4001"]).is_err());

    let mut net = fixture([1, 2])?;
    for bad in [
        ".model 1N4001 D(VENDOR_UNKNOWN=1)",
        ".model 1N4001 NPN",
        ".model D1 D\n.model D2 D",
        ".model D1 D(IS=-1)",
    ] {
        net.cards[0] = bad.into();
        assert!(operating_point(&net).is_err());
    }
    net.cards.clear();
    assert!(operating_point(&net).is_err());
    Ok(())
}

#[test]
fn incomplete_topology_never_returns_partial_voltages() -> Result<(), String> {
    for ends in [[1, 1], [1, 3]] {
        assert!(operating_point(&fixture(ends)?).is_err());
    }
    let mut net = fixture([1, 2])?;
    net.ground = 3;
    assert!(operating_point(&net).is_err());
    net.nets = 4;
    assert!(operating_point(&net).is_err());
    net.ground = 2;
    assert!(operating_point(&net).is_err());
    net.nets = 3;
    net.branches[1].kind = Kind::Resistance(1e-14);
    assert!(operating_point(&net).is_err());
    Ok(())
}

#[test]
fn npn_cards_check_aliases_parameter_ranges_and_family() -> Result<(), String> {
    let card = ".model 2n2222 NpN(IS=2f BF=125 BR=3 NF=1.02 NR=1.05 VA=80 VB=30 IK=3M IKR=1m ISE=2e-13 ISC=5e-14 NE=1.55 NC=1.8 rc=12 RE=1.5 RB=0.1k rbm=10 IRB=20u)";
    let super::Selected::Npn(model, _, _) = super::selected(card)? else {
        return Err("NPN expected".into());
    };
    assert_eq!(model.forward_knee, Some(0.003));
    assert_eq!(model.forward_early, Some(80.));
    assert_eq!(model.reverse_early, Some(30.));
    assert_eq!(model.minimum_base_resistance, Some(10.));
    assert!((model.collector_resistance - 12.).abs() < 1e-14);
    assert!((model.emitter_resistance - 1.5).abs() < 1e-14);
    assert!((model.base_resistance - 100.).abs() < 1e-14);
    assert!((model.half_resistance_current - 20e-6).abs() < 1e-18);
    for args in [
        "VA=10 VAF=20",
        "IK=1m IKF=1m",
        "bf=2 BF=3",
        "BF=0",
        "IS=-1p",
        "NR=NaN",
        "CJS=-1p",
        "VJS=0",
        "MJS=-0.01",
        "CJS=1p ccs=2p",
        "PS=1 vjs=0.8",
        "MJS=0.2 ms=0.1",
        "CJS=1p UNSUPPORTED=1",
        "RB=-5",
        "RB=10 RBM=15",
        "RB=10 RBM=-5",
        "irb=10u IRB=10u",
        "IRB=-5m",
        "RC=-1",
        "RE=-1",
        "TF=-1n",
        "CJE=-1p",
        "VJE=0",
        "VJC=0.8 PC=0.9",
        "PE=1 VJE=1",
        "MJE=0.4 me=0.45",
        "MJC=1",
        "XCJC=1.1",
        "TR=-1p",
        "FC=1",
        "PTF=-1",
        "XTF=-0.1",
        "ITF=-1m",
        "VTF=-2",
        "IKR=-1",
        "ISC=-1p",
    ] {
        assert!(
            super::selected(&format!(".model 2N2222 NPN({args})")).is_err(),
            "{args}"
        );
    }
    let mut net = fixture([1, 2])?;
    net.cards[0] = card.into();
    assert!(operating_point(&net).is_err());
    net.branches[2].kind = Kind::Npn { group: 0, base: 3 };
    assert!(operating_point(&net).is_err());
    net.cards[0] = ".model D1 D".into();
    net.branches[2].kind = Kind::Npn { group: 0, base: 1 };
    assert!(operating_point(&net).is_err());
    Ok(())
}

#[test]
fn dynamic_model_parameters_keep_units_and_aliases() -> Result<(), String> {
    let card = ".model 2N2222 NPN(cje=12p CJC=8p PE=0.8 pc=0.72 ME=0.4 mc=0.35 XCJC=0.6 FC=0.45 TF=4n TR=20n PTF=35 XTF=1.2 VTF=1.5 ITF=100u)";
    let super::Selected::Npn(_, p, _) = super::selected(card)? else {
        return Err("NPN expected".into());
    };
    for (got, want) in [
        (p.cje, 12e-12),
        (p.cjc, 8e-12),
        (p.vje, 0.8),
        (p.vjc, 0.72),
        (p.mje, 0.4),
        (p.mjc, 0.35),
        (p.xcjc, 0.6),
        (p.fc, 0.45),
        (p.tf, 4e-9),
        (p.tr, 20e-9),
        (p.ptf, 35.),
        (p.xtf, 1.2),
        (p.vtf, 1.5),
        (p.itf, 100e-6),
    ] {
        assert!((got - want).abs() < 1e-12 * want);
    }
    Ok(())
}

const FREQUENCIES: AcSweep = AcSweep {
    source: 0,
    output: 1,
    start: 10.,
    stop: 100_000.,
    points: 3,
    logarithmic: true,
};

#[test]
fn ac_uses_the_biased_junction_and_its_series_resistance() -> Result<(), String> {
    let net = fixture([1, 2])?;
    let (vd, _) = expected_out(1.)?;
    let conductance = (IS / (N * VT)).mul_add((vd / (N * VT)).exp(), GMIN);
    let load = RS + conductance.recip();
    let rows = ac_sweep(&net, FREQUENCIES)?;
    assert_eq!(rows.len(), 3);
    for ([hz, re, im], freq) in rows.into_iter().zip([10., 1000., 100_000.]) {
        assert!((hz - freq).abs() < 1e-10);
        assert!((re - load / (R + load)).abs() < 1e-11 && im.abs() < 1e-14);
    }
    Ok(())
}

#[test]
fn ac_rejects_invalid_source_net_resolution_and_card() -> Result<(), String> {
    let mut net = fixture([1, 2])?;
    for sweep in [
        AcSweep {
            source: 1,
            ..FREQUENCIES
        },
        AcSweep {
            output: 2,
            ..FREQUENCIES
        },
        AcSweep {
            output: 3,
            ..FREQUENCIES
        },
        AcSweep {
            start: 0.,
            ..FREQUENCIES
        },
        AcSweep {
            start: f64::NAN,
            ..FREQUENCIES
        },
        AcSweep {
            stop: 5.,
            ..FREQUENCIES
        },
        AcSweep {
            stop: f64::INFINITY,
            ..FREQUENCIES
        },
        AcSweep {
            start: 1.,
            stop: 1_f64.next_up(),
            ..FREQUENCIES
        },
        AcSweep {
            points: 1,
            ..FREQUENCIES
        },
        AcSweep {
            points: 1002,
            ..FREQUENCIES
        },
    ] {
        assert!(ac_sweep(&net, sweep).is_err(), "{sweep:?}");
    }
    net.sources.insert(4, 1);
    assert!(
        ac_sweep(
            &net,
            AcSweep {
                source: 4,
                ..FREQUENCIES
            }
        )
        .is_err()
    );
    net.cards[0] = ".model D1 D(UNKNOWN=1)".into();
    assert!(ac_sweep(&net, FREQUENCIES).is_err());
    Ok(())
}

// TIARA-8a4.2.95.10.1. Compare against scalar admittance, including the
// sign of the voltage produced by each current source direction.
#[test]
fn loaded_rc_and_both_current_directions() -> Result<(), String> {
    let mut net = fixture([1, 2])?;
    net.cards.clear();
    net.branches[2].kind = Kind::Resistance(R);
    net.branches.push(Branch {
        ends: [1, 2],
        kind: Kind::Capacitance(1e-6),
    });
    let corner = 1. / (std::f64::consts::TAU * R * 1e-6);
    let sweep = AcSweep {
        start: corner,
        stop: 3. * corner,
        logarithmic: false,
        ..FREQUENCIES
    };
    let rows = ac_sweep(&net, sweep)?;
    let [hz, re, im] = rows[1];
    assert!((2_f64.mul_add(-corner, hz)).abs() < 1e-10);
    assert!((re - 0.25).abs() < 1e-12 && (im + 0.25).abs() < 1e-12);
    assert!((operating_point(&net)?[1] - VS / 2.).abs() < 1e-12);
    // Keep the first supply connected but feed only the current source.
    net.branches[1].kind = Kind::Current(0.002);
    net.sources.insert(9, 1);
    for (ends, sign) in [([2, 1], 1.), ([1, 2], -1.)] {
        net.branches[1].ends = ends;
        let result = ac_sweep(&net, AcSweep { source: 9, ..sweep })?;
        let [_, x, y] = result[0];
        assert!((x - sign * R / 2.).abs() < 1e-10 && (y + sign * R / 2.).abs() < 1e-10);
        assert!((sign.mul_add(-2., operating_point(&net)?[1])).abs() < 1e-12);
    }
    Ok(())
}

#[test]
fn zero_bias_junction_charge_and_parallel_conductance() -> Result<(), String> {
    let mut net = fixture([1, 2])?;
    net.cards[0] = ".model D1 D(IS=1p CJO=1n)".into();
    net.branches[0].kind = Kind::Voltage(0.);
    for (resistance, start) in [(1e3, 1e5), (1e10, 0.01)] {
        net.branches[1].kind = Kind::Resistance(resistance);
        let rows = ac_sweep(
            &net,
            AcSweep {
                start,
                stop: start * 100.,
                ..FREQUENCIES
            },
        )?;
        for [hz, re, im] in rows {
            let a = resistance.mul_add(1e-12 / VT + GMIN, 1.);
            let b = resistance * std::f64::consts::TAU * hz * 1e-9;
            let denom = a.mul_add(a, b * b);
            assert!((re - a / denom).abs() < 1e-11 && (im + b / denom).abs() < 1e-11);
        }
    }
    Ok(())
}

mod transient_tests {
    use super::{Kind, R, fixture};
    use crate::proteus::{Excitation, Integration, TransientRequest, transient};

    fn request() -> TransientRequest {
        TransientRequest {
            source: 0,
            output: 1,
            stop: 0.003,
            intervals: 300,
            waveform: Excitation::Constant { value: 5. },
            method: Integration::Trapezoidal,
            zero_storage: false,
        }
    }

    #[test]
    fn pulse_inserts_exact_corners_and_charges_from_low_level() -> Result<(), String> {
        let mut net = fixture([1, 2])?;
        net.branches[2].kind = Kind::Capacitance(1e-6);
        let tau = R * 1e-6;
        let delay = 1.055e-3;
        let rise = 0.1e-3;
        let waveform = Excitation::Pulse {
            low: 0.,
            high: 5.,
            delay,
            rise,
            width: 0.002,
            fall: rise,
            period: 0.003,
        };
        let rows = transient(
            &net,
            TransientRequest {
                waveform,
                ..request()
            },
        )?;
        assert_eq!(rows.len(), 303);
        assert!(rows.windows(2).all(|p| p[1][0] > p[0][0]));
        for edge in [0., delay, delay + rise, request().stop] {
            assert!(rows.iter().any(|r| (r[0] - edge).abs() < 1e-16));
        }
        for [t, drive, v] in rows {
            let u = (t - delay).max(0.);
            let ramp = u.min(rise);
            let expected = 5. / rise * (tau.mul_add((-ramp / tau).exp_m1(), ramp));
            let target = (5. - expected).mul_add(-(-(u - ramp) / tau).exp(), 5.);
            assert!((5.0f64.mul_add(-(ramp / rise), drive)).abs() < 1e-12);
            assert!((v - target).abs() < 1e-3, "{t} {v} {target}");
        }
        Ok(())
    }

    #[test]
    fn dc_and_zero_storage_use_different_rc_histories() -> Result<(), String> {
        let mut net = fixture([1, 2])?;
        net.branches[2].kind = Kind::Capacitance(1e-6);
        let biased = transient(&net, request())?;
        assert_eq!(biased.len(), 301);
        assert!(biased.iter().all(|row| (row[2] - 5.).abs() < 1e-8));
        for method in [Integration::Trapezoidal, Integration::BackwardEuler] {
            let cfg = TransientRequest {
                zero_storage: true,
                method,
                intervals: 6,
                ..request()
            };
            let r = cfg.stop / f64::from(cfg.intervals) / (R * 1e-6);
            let mut remaining = 5.;
            let rows = transient(&net, cfg)?;
            assert_eq!(rows.len(), 6);
            for (i, [t, _, v]) in rows.into_iter().enumerate() {
                assert!(t > 0.);
                remaining *= if i == 0 || method == Integration::BackwardEuler {
                    1. / (1. + r)
                } else {
                    (2. - r) / (2. + r)
                };
                assert!((v - (5. - remaining)).abs() < 1e-9);
            }
        }
        net.branches[2].kind = Kind::Inductance(1.);
        let rows = transient(
            &net,
            TransientRequest {
                zero_storage: true,
                ..request()
            },
        )?;
        for [t, _, v] in rows {
            assert!((5.0f64.mul_add(-(-t * R).exp(), v)).abs() < 1e-3);
        }
        Ok(())
    }

    #[test]
    fn current_sine_respects_direction_and_device_index() -> Result<(), String> {
        let mut net = fixture([1, 2])?;
        net.branches[0].kind = Kind::Current(0.);
        net.sources = [(7, 0)].into();
        net.branches[2].kind = Kind::Resistance(R);
        let waveform = Excitation::Sine {
            offset: 1e-3,
            peak: 2e-3,
            frequency: 1000.,
        };
        for [t, drive, v] in transient(
            &net,
            TransientRequest {
                source: 7,
                waveform,
                ..request()
            },
        )? {
            let expected = 2.0f64.mul_add((std::f64::consts::TAU * 1000. * t).sin(), 1.);
            assert!((drive.mul_add(R, -expected)).abs() < 1e-9 && (v + expected).abs() < 1e-9);
        }
        Ok(())
    }

    #[test]
    fn refuses_invalid_and_excessive_runs() -> Result<(), String> {
        let net = fixture([1, 2])?;
        let pulse = |rise| Excitation::Pulse {
            low: 0.,
            high: 5.,
            delay: 0.,
            rise,
            width: 1e-8,
            fall: 1e-8,
            period: 5e-8,
        };
        for cfg in [
            TransientRequest {
                stop: f64::NAN,
                ..request()
            },
            TransientRequest {
                intervals: 10_001,
                ..request()
            },
            TransientRequest {
                source: 1,
                ..request()
            },
            TransientRequest {
                output: 2,
                ..request()
            },
            TransientRequest {
                waveform: pulse(1e-8),
                ..request()
            },
            TransientRequest {
                waveform: pulse(0.),
                ..request()
            },
            TransientRequest {
                waveform: Excitation::Sine {
                    offset: 0.,
                    peak: 1.,
                    frequency: 1e6,
                },
                ..request()
            },
        ] {
            assert!(transient(&net, cfg).is_err());
        }
        Ok(())
    }
}

#[test]
fn three_pin_npn_cards_load_the_collector_to_ground_in_ac_and_time() -> Result<(), String> {
    // Hold B at ground and tie E to the supply so emitter and substrate
    // are distinguishable. Both active junctions stay reverse biased.
    let mut net = fixture([1, 0])?;
    net.branches[2].kind = Kind::Npn { group: 0, base: 2 };
    let cap = 1e-9;
    for args in ["CJS=1n VJS=0.8 MJS=0", "ccs=1n ps=0.8 mS=0"] {
        net.cards[0] = format!(".model Q1 NPN({args})");
        assert!((operating_point(&net)?[1] - VS).abs() < 1e-6);
        for [hz, re, im] in ac_sweep(&net, FREQUENCIES)? {
            let k = std::f64::consts::TAU * hz * R * cap;
            let gain = k.mul_add(k, 1.).recip();
            assert!((re - gain).abs() < 1e-7 && k.mul_add(gain, im).abs() < 1e-7);
        }
        let trace = super::transient(
            &net,
            super::TransientRequest {
                source: 0,
                output: 1,
                stop: 2. * R * cap,
                intervals: 2,
                zero_storage: true,
                waveform: super::Excitation::Constant { value: VS },
                method: super::Integration::BackwardEuler,
            },
        )?;
        // Each backward Euler step of duration RC halves the remaining error.
        assert!((trace[0][2] - VS / 2.).abs() < 1e-7);
        assert!(VS.mul_add(-0.75, trace[1][2]).abs() < 1e-7);
    }
    let super::Selected::Npn(_, _, p) = super::selected(".model Q1 NPN(CCS=8p MS=0.4 PS=0.9)")?
    else {
        return Err("NPN expected".into());
    };
    assert!(
        (p.cjs - 8e-12).abs() < 1e-22 && (p.vjs - 0.9).abs() < 1e-12 && (p.mjs - 0.4).abs() < 1e-12
    );
    Ok(())
}
