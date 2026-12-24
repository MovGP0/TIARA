//! TIARA-8a4.2.95.9.8.2: pick the 1N4001 card out of a mixed library and solve
//! .OP with the diode forward and reversed. The expected values are worked out
//! by scalar bisection, not copied from an earlier run.
use super::{Kind, Network, operating_point};
use tiara_circuit::proteus::operating_point::Branch;
use tiara_format_spice_library::selection::select;

const LIBRARY: &str = "* original synthetic diode library\n\
.model DZX D(IS=1p N=1 VENDOR_UNKNOWN=1)\n\
.model 1N4001 D(IS=10n N=1.5 RS=3)\n";
const K: f64 = 1.380_622_6e-23;
const Q: f64 = 1.602_191_8e-19;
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
    let super::Selected::Npn(model, _) = super::selected(card)? else {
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
        "IS=1p CJS=1p",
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
    let super::Selected::Npn(_, p) = super::selected(card)? else {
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
