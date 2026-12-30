//! Process defaults and local temperature in edited Level 2 model cards.
use tiara_simulation::editable_netlist::{DcTransfer, Diagnostic, compile};

const Q: f64 = 1.602_176_634e-19;
const KQ: f64 = 1.380_649e-23 / Q;
const EPSILON: f64 = 8.854_187_818_8e-12;
const NOMINAL: f64 = 310.15;
const DRAIN: f64 = 0.25;
const GATE: f64 = 4.;

const fn gap(t: f64) -> f64 {
    1.16 - 7.02e-4 * t * t / (t + 1108.)
}

// With VBS=0 the current through VS excludes both junction leakages.
// Integrate the inversion charge over the small, pre-pinch-off drain drop.
fn channel(kp: f64, threshold: f64, phi: f64, gamma: f64) -> f64 {
    let body = ((phi + DRAIN).powf(1.5) - phi.powf(1.5)) * (2. / 3.);
    let drive = gamma.mul_add(phi.sqrt(), GATE - threshold - DRAIN / 2.);
    let integral = drive.mul_add(DRAIN, -gamma * body);
    // Two 16 µm fingers with a 5 µm drawn length and 0.5 µm diffusion per end.
    let aspect = 2. * 16. / (5. - 1.);
    kp * aspect * integral / (-0.02_f64).mul_add(DRAIN, 1.)
}

fn check(
    sign: f64,
    model: &str,
    instance: &str,
    expected: impl Fn(f64) -> f64,
) -> Result<(), Diagnostic> {
    let family = if sign > 0. { "NMOS" } else { "PMOS" };
    let deck = format!(
        "Level 2 process
VD d 0 {}
VG g 0 {}
VS s 0 0
M1 d g s 0 chip W=16u L=5u M=2 {instance}
.model chip {family}(LEVEL=2 LD=.5u TNOM=37 LAMBDA=.02
+ {model})
.dc TEMP -3 77 40
.end",
        sign * DRAIN,
        sign * GATE,
    );
    let DcTransfer::Results(data) = compile(&deck)?.dc_transfer(None)? else {
        panic!("missing temperature sweep");
    };
    let Some(source) = data.columns.iter().position(|name| name == "I(VS)") else {
        panic!("missing source current");
    };
    assert_eq!(data.rows.len(), 3);
    for (row, t) in data.rows.iter().zip([270.15, NOMINAL, 350.15]) {
        let want = sign * expected(t);
        let got = row[source];
        assert!(
            (got - want).abs() <= 2e-8 * want.abs(),
            "{deck}\n{t} K: measured {got:e}, expected {want:e}"
        );
    }
    Ok(())
}

#[test]
fn doping_and_gate_material_set_signed_threshold_unless_overridden() -> Result<(), Diagnostic> {
    let oxide = 3.9 * EPSILON / 30e-9;
    let kp = 450e-4 * oxide;
    let surface = 2. * KQ * NOMINAL * (2e16_f64 / 1.45e10).ln();
    let body = (2. * 11.7 * EPSILON * Q * 2e22).sqrt() / oxide;
    let half_gap = gap(NOMINAL) / 2.;
    for sign in [1_f64, -1.] {
        // Signed gate work function relative to intrinsic silicon. TPG
        // defaults to opposite-type polysilicon, and NSS defaults to zero.
        for (fields, gate, density, phi, gamma) in [
            ("", -half_gap, 0., surface, body),
            ("TPG=1 NSS=4e10", -half_gap, 4e14, surface, body),
            ("TPG=0", -sign * (0.05 + half_gap), 0., surface, body),
            ("TPG=-1", half_gap, 0., surface, body),
            ("PHI=.64", -half_gap, 0., 0.64, body),
            ("GAMMA=0", -half_gap, 0., surface, 0.),
            ("PHI=.49 GAMMA=.35", -half_gap, 0., 0.49, 0.35),
        ] {
            let model = format!("TOX=30n UO=450 NSUB=2e16 {fields}");
            let threshold = gamma.mul_add(phi.sqrt(), gate + phi / 2.) - sign * Q * density / oxide;
            check(sign, &model, "TEMP=37", |_| {
                channel(kp, threshold, phi, gamma)
            })?;
        }
        check(sign, "VTO=0 TOX=30n UO=450 NSUB=2e16", "TEMP=37", |_| {
            channel(kp, 0., surface, body)
        })?;
    }
    Ok(())
}

#[test]
fn narrow_channel_uses_one_finger_width_and_default_oxide_without_doping() -> Result<(), Diagnostic>
{
    let kp = 600e-4 * 3.9 * EPSILON / 100e-9;
    // The silicon/oxide permittivity ratio is three. DELTA multiplies
    // the average surface potential along the linear channel.
    let narrow = std::f64::consts::FRAC_PI_4 * 3. * 2. * 100e-9 / 16e-6;
    for sign in [1_f64, -1.] {
        check(sign, "DELTA=2", "TEMP=37", |_| {
            channel(kp, narrow * (0.6 + DRAIN / 2.), 0.6, 0.)
        })?;
    }
    Ok(())
}

#[test]
fn explicit_kp_and_threshold_follow_local_temperature_from_nominal() -> Result<(), Diagnostic> {
    for sign in [1_f64, -1.] {
        let model = format!("NSUB=2e16 PHI=.64 GAMMA=.5 KP=50u VTO={}", sign * 0.8);
        let current = |t: f64| {
            let ratio = t / NOMINAL;
            let phi =
                (-3. * KQ * t).mul_add(ratio.ln(), ratio.mul_add(0.64 - gap(NOMINAL), gap(t)));
            let shift = (sign / 2.).mul_add(gap(NOMINAL) - gap(t), 0.8);
            let threshold = 0.5_f64.mul_add(phi - 0.64 + phi.sqrt() - 0.8, shift);
            channel(50e-6 / ratio.powf(1.5), threshold, phi, 0.5)
        };
        check(sign, &model, "DTEMP=10", |t| current(t + 10.))?;
        check(sign, &model, "TEMP=17 DTEMP=100", |_| current(290.15))?;
    }
    Ok(())
}
