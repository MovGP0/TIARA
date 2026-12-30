//! Independent checks of nominal and operating Level 3 device data.
use tiara_spice::{Channel, Error, Mos1Flicker, Mos2Process, Mos3Model};

const Q: f64 = 1.602_176_634e-19;
const KQ: f64 = 1.380_649e-23 / Q;
const EPSILON: f64 = 8.854_187_818_8e-12;

fn close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() <= 2e-12 * expected.abs().max(1e-20),
        "{actual:e} expected {expected:e}"
    );
}

const fn gap(t: f64) -> f64 {
    1.16 - 7.02e-4 * t * t / (t + 1108.)
}

#[test]
fn substrate_sets_signed_threshold_but_leaves_bottom_capacitance_explicit() -> Result<(), Error> {
    let doping = 2e16;
    let t = 320.;
    let phi = 2. * KQ * t * (doping / 1.45e10_f64).ln();
    let oxide = 3.9 * EPSILON / 25e-9;
    let gamma = (2. * 11.7 * EPSILON * Q * doping * 1e6).sqrt() / oxide;
    for (channel, sign) in [(Channel::N, 1_f64), (Channel::P, -1.)] {
        for gate in [-1, 0, 1] {
            let model = Mos3Model::from_doping(channel, t, 25e-9, doping, gate, 3e10)?;
            close(model.common.phi, phi);
            close(model.common.gamma, gamma);
            close(model.common.capacitances.cj, 0.);
            let surface = gamma.mul_add(phi.sqrt(), 0.5 * phi);
            let metal = if gate == 0 {
                (-0.5_f64).mul_add(gap(t), -0.05)
            } else {
                -0.5 * f64::from(gate) * sign * gap(t)
            };
            close(
                model.common.vto,
                sign.mul_add(surface, metal) - 3e14 * Q / oxide,
            );
        }

        let model = Mos3Model::from_doping(channel, t, 25e-9, doping, 1, 0.)?;
        let overrides = Mos2Process {
            phi: Some(0.64),
            gamma: Some(0.),
            cj: Some(1e-3),
            ..Default::default()
        };
        let explicit = model.with_process(overrides)?;
        close(explicit.common.gamma, 0.);
        close(explicit.common.vto, sign * (0.64 - gap(t)) / 2.);
        close(explicit.common.capacitances.cj, 1e-3);
        let zero = explicit.with_process(Mos2Process {
            vto: Some(0.),
            ..Default::default()
        })?;
        close(zero.common.vto, 0.);
        close(zero.common.capacitances.cj, 1e-3);
    }
    Ok(())
}

#[test]
fn version_selects_intrinsic_density_at_nominal_temperature() -> Result<(), Error> {
    let mut m = Mos3Model {
        ngspice: true,
        nsub: 1e16,
        ..Default::default()
    };
    let t = 350.;
    m.common.kelvin = t;
    let process = Mos2Process::default();
    let model = m.with_process(process)?;
    // Expand ln(NSUB / ni(T)) so this checks the sign and units of both
    // temperature terms independently of the exponential in the model.
    let base = 2. * KQ * t * (m.nsub / 1.45e10).ln();
    let scaled = (-3. * KQ * t).mul_add((t / 300.).ln(), base);
    let phi = gap(t).mul_add(1. - t / 300., scaled);
    close(model.common.phi, phi);
    m.nsub = 2e10;
    assert!(m.with_process(process).is_err());
    m.ngspice = false;
    close(m.with_process(process)?.common.phi, 0.1);

    // Low doping possible at cold nominal temperature. The nominal
    // density constraint must remain tied to TNOM during a sweep.
    m.ngspice = true;
    m.nsub = 1e10;
    m.common.kelvin = 275.;
    let cold = m.with_process(Mos2Process {
        phi: Some(0.6),
        ..process
    })?;
    assert!(cold.at_temperature(t)?.valid());
    Ok(())
}

#[test]
fn signed_threshold_adjustment_and_temperature_are_independent() -> Result<(), Error> {
    for (channel, sign) in [(Channel::N, 1_f64), (Channel::P, -1.)] {
        let mut m = Mos3Model {
            theta: 0.2,
            vmax: 8e4,
            ..Default::default()
        };
        m.common.channel = channel;
        m.common.kelvin = 310.;
        m.common.vto = sign * 0.7;
        m.common.kp = Some(3e-5);
        m.common.gamma = 0.4;
        m.common.phi = 0.64;
        m.common.flicker_coefficient = 1e-25;
        m.common.js = 1e-9;
        let nominal = m.with_adjustments(0., 0., 0., 0.03)?;
        assert_eq!(nominal.at_temperature(310.)?, nominal);
        for t in [260., 350., 260.] {
            let hot = nominal.at_temperature(t)?;
            let r = t / 310.;
            let adjusted = |u| (-3. * KQ * t).mul_add(r.ln(), r.mul_add(u - gap(310.), gap(t)));
            let phi = adjusted(0.64);
            let shift = 0.4_f64.mul_add(phi.sqrt() - 0.8, 0.5 * (phi - 0.64));
            let threshold = sign.mul_add(0.7 + shift, 0.5_f64.mul_add(gap(310.) - gap(t), 0.03));
            close(hot.common.vto, threshold);
            close(hot.common.phi, phi);
            close(hot.common.capacitances.pb, adjusted(0.8));
            close(hot.common.mobility, 600. / r.powf(1.5));
            close(hot.common.kp.ok_or(Error::NonFinite)?, 3e-5 / r.powf(1.5));
            assert!(hot.common.flicker_law.is_none());
            close(hot.vmax, m.vmax);
        }
    }
    Ok(())
}

#[test]
fn mask_corrections_replace_prior_offsets_and_require_positive_dimensions() -> Result<(), Error> {
    let mut m = Mos3Model::default();
    m.common.geometry.width = 3e-6;
    m.common.geometry.length = 5e-6;
    m.common.ld = 1e-6;
    m.common.vto = -0.8;
    let first = m.with_adjustments(1e-6, 0.5e-6, 1.5e-6, 0.03)?;
    let next = first.with_adjustments(-1e-6, 1e-6, 0.5e-6, -0.05)?;
    close(next.common.geometry.width, 1.5e-6);
    close(next.common.geometry.length, 4e-6);
    close(next.common.ld, 1e-6);
    close(next.common.vto, -0.85);
    assert!(m.with_adjustments(-4e-6, 0., 0., 0.).is_err());
    assert!(m.with_adjustments(0., 2e-6, 0., 0.).is_err());
    assert!(m.with_adjustments(0., 0., f64::NAN, 0.).is_err());

    // XL can rescue a short channel, but native flicker noise still
    // requires positive L - 2 LD before mask correction.
    m.common.ld = 3e-6;
    let mut rescued = m.with_adjustments(2e-6, 0., 0., 0.)?;
    rescued.common.flicker_coefficient = 1e-26;
    assert!(!rescued.valid());
    rescued.common.flicker_law = Some(Mos1Flicker::Area);
    assert!(rescued.valid());
    Ok(())
}

#[test]
fn level_three_defaults_and_range_checks() {
    let m = Mos3Model::default();
    assert!(m.valid());
    close(m.common.tox, 1e-7);
    close(m.kappa, 0.2);
    assert!(!m.ngspice && !m.bad_mos);
    for invalid in [
        Mos3Model { nsub: 1.45e10, ..m },
        Mos3Model {
            nsub: f64::INFINITY,
            ..m
        },
        Mos3Model { kappa: -0.1, ..m },
        Mos3Model { eta: f64::NAN, ..m },
        Mos3Model { theta: -1., ..m },
        Mos3Model { nfs: -1., ..m },
        Mos3Model { vmax: -1., ..m },
        Mos3Model { delta: -1e6, ..m },
        Mos3Model { xj: -1., ..m },
    ] {
        assert!(!invalid.valid());
        assert!(invalid.at_temperature(330.).is_err());
    }
    for (doping, gate, surface) in [(0., 1, 0.), (2e16, 2, 0.), (2e16, 1, -1.)] {
        assert!(Mos3Model::from_doping(Channel::N, 300., 1e-7, doping, gate, surface).is_err());
    }
    let mut invalid = m;
    invalid.common.lambda = 0.02;
    assert!(!invalid.valid());
    invalid = m;
    invalid.common.tox = 0.;
    assert!(!invalid.valid());
    for t in [0., f64::NAN, f64::INFINITY] {
        assert!(m.at_temperature(t).is_err());
    }
}
