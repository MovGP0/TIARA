//! Independent checks of Level 2 process defaults and temperature scaling.
use tiara_spice::{Channel, Error, Mos1Flicker, Mos2Model};

const K: f64 = 1.380_649e-23;
const Q: f64 = 1.602_176_634e-19;
const EPSILON: f64 = 8.854_187_818_8e-12;

fn close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() <= 2e-12 * expected.abs().max(1e-20),
        "{actual:e} expected {expected:e}"
    );
}

fn gap(kelvin: f64) -> f64 {
    1.16 - 7.02e-4 * kelvin * kelvin / (kelvin + 1108.)
}

#[test]
fn process_parameters_use_gate_work_function_and_substrate_units() -> Result<(), Error> {
    let doping = 4e15;
    let kelvin = 320.;
    let density = doping * 1e6;
    let cox = 3.9 * EPSILON / 25e-9;
    let phi = 2. * K * kelvin / Q * (density / 1.45e16_f64).ln();
    let gamma = (2. * 11.7 * EPSILON * Q * density).sqrt() / cox;
    for (channel, sign) in [(Channel::N, 1_f64), (Channel::P, -1.)] {
        for gate in [-1, 0, 1] {
            let model = Mos2Model::from_doping(channel, kelvin, 25e-9, doping, gate, 3e10)?;
            let m = model.common;
            close(m.phi, phi);
            close(m.gamma, gamma);
            close(
                m.capacitances.cj,
                (11.7 * EPSILON * Q * density / 1.6).sqrt(),
            );
            // Combine the substrate work function and the strong inversion
            // shift before applying the fixed interface charge.
            let surface = gamma.mul_add(phi.sqrt(), 0.5 * phi);
            let threshold = if gate == 0 {
                sign.mul_add(surface, (-0.5_f64).mul_add(gap(kelvin), -0.05))
            } else {
                sign * (-0.5 * f64::from(gate)).mul_add(gap(kelvin), surface)
            };
            close(m.vto, threshold - 3e14 * Q / cox);
        }
    }
    let low = Mos2Model::from_doping(Channel::N, 300.15, 1e-7, 1.46e10, 1, 0.)?;
    close(low.common.phi, 0.1);
    Ok(())
}

#[test]
fn temperature_tracks_both_potentials_without_body_storage() -> Result<(), Error> {
    let mut nominal = Mos2Model {
        nsub: 1e16,
        vmax: 8e4,
        ..Mos2Model::default()
    };
    nominal.common.kelvin = 310.;
    nominal.common.kp = Some(3e-5);
    nominal.common.flicker_coefficient = 1e-25;
    assert!(nominal.valid());
    // Direct NSUB assignment leaves explicit parameters alone, including
    // zero GAMMA, VTO and CJ. A missing flicker law uses the native law.
    assert_eq!(nominal.at_temperature(310.)?, nominal);
    for t in [260., 350., 260.] {
        let m = nominal.at_temperature(t)?;
        let r = t / 310.;
        let adjusted = |u| (3. * K / Q * t).mul_add(-r.ln(), r.mul_add(u - gap(310.), gap(t)));
        close(m.common.phi, adjusted(0.6));
        close(m.common.capacitances.pb, adjusted(0.8));
        close(
            m.common.vto,
            0.5 * (gap(310.) - gap(t) + adjusted(0.6) - 0.6),
        );
        close(m.common.mobility, 600. / r.powf(1.5));
        close(m.common.kp.ok_or(Error::NonFinite)?, 3e-5 / r.powf(1.5));
        close(m.common.capacitances.cj, 0.);
        close(m.common.gamma, 0.);
        close(m.nsub, nominal.nsub);
        close(m.vmax, nominal.vmax);
    }
    nominal.common.flicker_law = Some(Mos1Flicker::Area);
    assert_eq!(
        nominal.at_temperature(350.)?.common.flicker_law,
        Some(Mos1Flicker::Area)
    );
    Ok(())
}

#[test]
fn invalid_level_two_inputs_are_refused() {
    let m = Mos2Model::default();
    assert!(m.valid());
    close(m.common.tox, 1e-7);
    close(m.ucrit, 1e4);
    close(m.neff, 1.);
    for invalid in [
        Mos2Model { nsub: 1.45e10, ..m },
        Mos2Model {
            nsub: f64::INFINITY,
            ..m
        },
        Mos2Model { ucrit: 0., ..m },
        Mos2Model { uexp: -1., ..m },
        Mos2Model { neff: 0., ..m },
        Mos2Model { nfs: -1., ..m },
        Mos2Model { xj: -1., ..m },
        Mos2Model { delta: -1e6, ..m },
        Mos2Model { vmax: -1., ..m },
        Mos2Model {
            vmax: f64::NAN,
            ..m
        },
    ] {
        assert!(!invalid.valid());
        assert!(invalid.at_temperature(300.).is_err());
    }
    for (doping, gate, surface) in [(0., 1, 0.), (2e16, 2, 0.), (2e16, 1, -1.)] {
        assert!(Mos2Model::from_doping(Channel::N, 300., 1e-7, doping, gate, surface).is_err());
    }
    for kelvin in [0., f64::INFINITY, f64::NAN] {
        assert!(m.at_temperature(kelvin).is_err());
    }
    let mut thin = m;
    thin.common.tox = 0.;
    assert!(!thin.valid());
    let mut immobile = m;
    immobile.vmax = 1e5;
    immobile.common.mobility = 0.;
    assert!(!immobile.valid());
}
