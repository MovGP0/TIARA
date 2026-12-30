//! TIARA-klgf.66. Level 3 process and temperature data in edited SPICE decks.
use tiara_simulation::editable_netlist::{DcTransfer, Diagnostic, compile};

const BOTH: [(&str, f64); 2] = [("NMOS", 1.), ("PMOS", -1.)];
const Q: f64 = 1.602_176_634e-19;
const KQ: f64 = 1.380_649e-23 / Q;
const EPSILON: f64 = 8.854_187_818_8e-12;
const NOMINAL: f64 = 310.15;

const fn gap(t: f64) -> f64 {
    1.16 - 7.02e-4 * t * t / (t + 1108.)
}

fn sweep(deck: &str, branch: &str, expected: impl Fn(f64) -> f64) -> Result<(), Diagnostic> {
    let DcTransfer::Results(data) = compile(deck)?.dc_transfer(None)? else {
        panic!("missing DC results for {deck}");
    };
    let Some(index) = data.columns.iter().position(|name| name == branch) else {
        panic!("missing {branch} in {:?}", data.columns);
    };
    assert_eq!(data.rows.len(), 3);
    for row in data.rows {
        let got = row[index];
        let want = expected(row[0]);
        assert!(
            (got - want).abs() <= 2e-8 * want.abs(),
            "{deck}\n{branch} at {} measured {got:e}, expected {want:e}",
            row[0]
        );
    }
    Ok(())
}

#[test]
fn gate_material_and_surface_charge_respect_explicit_zeroes() -> Result<(), Diagnostic> {
    let oxide = 3.9 * EPSILON / 30e-9;
    let kp = 450e-4 * oxide;
    let surface = 2. * KQ * NOMINAL * (2e16_f64 / 1.45e10).ln();
    let body = (2. * 11.7 * EPSILON * Q * 2e22).sqrt() / oxide;
    let half_gap = gap(NOMINAL) / 2.;
    for (family, sign) in BOTH {
        // Express the gate work function relative to intrinsic silicon
        // in the conducting polarity. NSS in cm⁻² becomes m⁻² here.
        for (fields, gate, density, phi, gamma, vto) in [
            ("", -half_gap, 0., surface, body, None),
            ("TPG=1 NSS=4e10", -half_gap, 4e14, surface, body, None),
            ("TPG=0", -sign * (0.05 + half_gap), 0., surface, body, None),
            ("TPG=-1", half_gap, 0., surface, body, None),
            ("PHI=.64", -half_gap, 0., 0.64, body, None),
            ("GAMMA=0", -half_gap, 0., surface, 0., None),
            ("VTO=0", -half_gap, 0., surface, body, Some(0.)),
            ("VTO=0 GAMMA=0", -half_gap, 0., surface, 0., Some(0.)),
        ] {
            let deck = format!(
                "Bulk process
VD d 0 {}
VG g 0 {}
VS s 0 0
M1 d g s 0 chip W=8u L=2u TEMP=37
.model chip {family}(DELVT0=.04 {fields} TOX=30n UO=450
+ LEVEL=3 TNOM=37 NSUB=2e16)
.dc VG {} {} {}
.end",
                sign * 0.25,
                sign * 3.,
                sign * 3.,
                sign * 4.,
                sign * 0.5
            );
            let derived = gamma.mul_add(phi.sqrt(), gate + phi / 2.) - sign * Q * density / oxide;
            let threshold = sign.mul_add(0.04, vto.unwrap_or(derived));
            // At 250 mV drain bias the channel is linear. VS measures
            // just its current because the source and bulk are equipotential.
            let body_factor = 1. + gamma / (4. * phi.sqrt());
            sweep(&deck, "I(VS)", |vg| {
                let drive = sign.mul_add(vg, -threshold);
                let mean = (-0.125_f64).mul_add(body_factor, drive);
                sign * kp * (8. / 2.) * 0.25 * mean
            })?;
        }
    }
    Ok(())
}

#[test]
fn local_temperature_and_delta_start_from_the_nominal_model() -> Result<(), Diagnostic> {
    for (family, sign) in BOTH {
        for (instance, fixed) in [("DTEMP=10", false), ("TEMP=17 DTEMP=100", true)] {
            let deck = format!(
                "Thermal shift
VD d 0 {}
VG g 0 {}
VS s 0 0
M1 d g s 0 chip W=8u L=2u {instance}
.model chip {family}(LEVEL=3 KP=50u GAMMA=.5 PHI=.64 VTO={}
+ DELVT0=.04 THETA=.1 NSUB=2e16 KAPPA=0 TNOM=37)
.dc TEMP -13 67 40
.end",
                sign * 3.,
                sign * 2.3,
                sign * 0.8
            );
            sweep(&deck, "I(VS)", |ambient| {
                let t = if fixed { 290.15 } else { ambient + 283.15 };
                let ratio = t / NOMINAL;
                let phi =
                    (-3. * KQ * t).mul_add(ratio.ln(), ratio.mul_add(0.64 - gap(NOMINAL), gap(t)));
                let shift = 0.5_f64.mul_add(gap(NOMINAL) - gap(t), 0.04);
                let threshold =
                    0.5_f64.mul_add(phi - 0.64 + phi.sqrt() - 0.8, sign.mul_add(shift, 0.8));
                // In saturation the mean inversion charge is half the
                // overdrive. KAPPA=0 suppresses substrate shortening.
                let overdrive = 2.3 - threshold;
                let pinch = overdrive / (1. + 0.125 / phi.sqrt());
                let kp = 50e-6 / (ratio.powf(1.5) * 0.1_f64.mul_add(overdrive, 1.));
                sign * kp * (8. / 2.) * 0.5 * pinch * overdrive
            })?;
        }
    }
    Ok(())
}

#[test]
fn spice3f5_reverse_junction_uses_density_only_with_both_areas() -> Result<(), Diagnostic> {
    for (family, sign) in BOTH {
        for (geometry, saturation) in [("AD=2p", 8e-9), ("AD=2p AS=1p", 2e-9)] {
            let deck = format!(
                "Reverse junction
VD d 0 {}
M1 d 0 0 0 chip M=2 {geometry}
.model chip {family}(LEVEL=3 VTO={sign} JS=500 IS=4n)
.dc VD {} {} {}
.end",
                sign * 0.25,
                sign * 0.25,
                sign * 0.75,
                sign * 0.25
            );
            // In cutoff the reverse junction follows the zero-bias
            // tangent in Spice3f5. The numerical shunt is per device.
            let conductance = saturation / (KQ * 300.15) + 1e-12;
            sweep(&deck, "I(VD)", |vd| -vd * conductance)?;
        }
    }
    Ok(())
}

#[test]
fn substrate_doping_leaves_bottom_capacitance_explicit() -> Result<(), Diagnostic> {
    for (family, sign) in BOTH {
        for (fields, bottom) in [
            ("", 0.),
            ("CJ=1m", 100e-15),
            ("CJ=1m CBD=0", 0.),
            ("CBD=1p", 1e-12),
        ] {
            let deck = format!(
                "Junction storage
V1 in 0 DC 0 AC 1
R1 in d 1k
M1 d 0 0 0 chip AD=100p PD=40u M=2
.model chip {family}(LEVEL=3 NSUB=2e16 VTO={} CJSW=1n {fields})
.end",
                2. * sign
            );
            let nodes = compile(&deck)?.ac_nodal_voltages(1e9)?;
            let drain = nodes.iter().find(|r| r.node == "d").unwrap();
            let cap = 2. * 40e-6_f64.mul_add(1e-9, bottom);
            let expected = 1. / 1_f64.hypot(std::f64::consts::TAU * 1e9 * 1000. * cap);
            assert!((drain.magnitude / expected - 1.).abs() < 1e-8, "{deck}");
        }
    }
    Ok(())
}
