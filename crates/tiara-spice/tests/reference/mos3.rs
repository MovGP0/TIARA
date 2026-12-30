//! MOS3 live reference cases. Check KCL, small-signal derivatives, drain
//! charge and amplifier noise analytically even without the .NET runner.
use super::close;
use std::f64::consts::{FRAC_PI_2, TAU};
use tiara_spice::{
    Channel, Circuit, Complex64 as C, Element::*, Error, Integration, Mos1Capacitances,
    Mos1Geometry, Mos1Model, Mos3Model, Tolerances,
};

const WIDTH: f64 = 20e-6;
const LENGTH: f64 = 5e-6;
const COX: f64 = 3.9 * 8.854_187_818_8e-12 / 1e-7;
const OVERLAP: f64 = WIDTH * 1e-8;

fn model(channel: Channel, sign: f64) -> Mos3Model {
    Mos3Model {
        common: Mos1Model {
            channel,
            vto: sign * 0.8,
            kp: Some(5e-5),
            gamma: 0.4,
            phi: 0.72,
            ld: 1e-6,
            tox: 1e-7,
            saturation_current: 1e-24,
            geometry: Mos1Geometry {
                width: WIDTH,
                length: 7e-6,
                ..Default::default()
            },
            capacitances: Mos1Capacitances {
                cgdo: 1e-8,
                ..Default::default()
            },
            ..Default::default()
        },
        delta: 0.6,
        ..Default::default()
    }
}

fn probes(m: &Mos3Model, sign: f64, dc: [f64; 4]) -> Result<Circuit<'static>, Error> {
    let [drain, gate, source, body] = dc.map(|v| sign * v);
    Circuit::new([
        ("VD", "d", "0", Voltage(drain)),
        ("VG", "g", "0", Voltage(gate)),
        ("VS", "s", "0", Voltage(source)),
        ("VB", "b", "0", Voltage(body)),
        ("M", "d", "s", Mos3("g", "b", *m)),
    ])
}

fn terminals(base: &Mos3Model, sign: f64, rows: &mut Vec<[f64; 5]>) -> Result<(), Error> {
    const HZ: f64 = 1e7;
    const H: f64 = 3e-6;
    for bias in [
        [2., -0.5, 0., -0.25],
        [0.25, 2., 0., -0.25],
        [3., 2.5, 0., -0.5],
        [0., 2., 0.25, -0.25],
        [0., 2.5, 3., -0.5],
        [1., 1.1, 0., -0.75],
    ] {
        let c = probes(base, sign, bias)?;
        let [id, ig, is, ib] = c.op()?.mos_currents("M")?;
        close(id + ig + is + ib, 0.);
        rows.push([sign * bias[1], id, ig, is, ib]);
        for (drive, index) in [("VG", 1), ("VD", 0), ("VB", 3)] {
            let [drain, gate, source, bulk] = c.ac(HZ, &[(drive, C::ONE)])?.mos_currents("M")?;
            let v = sign * bias[index];
            let plus = c.op_with(&[(drive, v + H)])?.current("M")?;
            let minus = c.op_with(&[(drive, v - H)])?.current("M")?;
            close(drain.re, (plus - minus) / (2. * H));
            close((drain + gate + source + bulk).norm(), 0.);
            rows.push([HZ, drain.re, gate.re, source.re, bulk.re]);
            rows.push([HZ, drain.im, gate.im, source.im, bulk.im]);
        }
    }
    Ok(())
}

fn short_channel(base: &Mos3Model, sign: f64, rows: &mut Vec<[f64; 5]>) -> Result<(), Error> {
    let short = Mos3Model {
        eta: 0.08,
        theta: 0.12,
        kappa: 0.35,
        nsub: 1e16,
        xj: 2.5e-7,
        nfs: 5e10,
        ..*base
    };
    let mut sample = |m: &Mos3Model, drain, gate| -> Result<f64, Error> {
        let c = probes(m, sign, [drain, gate, 0., -0.25])?;
        let [id, ig, is, ib] = c.op()?.mos_currents("M")?;
        close(id + ig + is + ib, 0.);
        rows.push([sign * gate, id, ig, is, ib]);
        Ok(sign * id)
    };
    for (vmax, drain, gates) in [
        (0., 1.5, &[0.3, 0.65, 0.75, 0.9, 1.15, 2.4][..]),
        (1e5, 3., &[1.25, 2., 3.][..]),
    ] {
        let mut last = 0.;
        let m = Mos3Model { vmax, ..short };
        for &gate in gates {
            let current = sample(&m, drain, gate)?;
            assert!(current > last);
            last = current;
        }
    }
    // NgSpice smooths the onset of channel shortening, even below
    // pinch-off. BADMOS retains the original abrupt transition.
    let mut smoothed = [0.; 3];
    for bad_mos in [false, true] {
        let m = Mos3Model {
            ngspice: true,
            bad_mos,
            ..short
        };
        for (i, drain) in [0.15, 1., 3.].into_iter().enumerate() {
            let current = sample(&m, drain, 2.2)?;
            if bad_mos {
                assert!(current < smoothed[i]);
            } else {
                smoothed[i] = current;
            }
        }
    }
    Ok(())
}

// Gate fixed at 2.5 V relative to the source. Integrating a linearly
// decreasing channel charge gives the maximum of the quadratic at pinch.
fn saturation(reverse_body: f64) -> (f64, f64) {
    let narrow = 0.6 * FRAC_PI_2 * 3. * 1e-7 / WIDTH;
    let surface = 0.72 + reverse_body;
    let vth = narrow.mul_add(
        surface,
        0.4_f64.mul_add(surface.sqrt() - 0.72_f64.sqrt(), 0.8),
    );
    let slope = 1. + narrow + 0.1 / surface.sqrt();
    (2.5 - vth, (2.5 - vth) / slope)
}

fn transient(base: &Mos3Model, sign: f64, rows: &mut Vec<[f64; 5]>) -> Result<(), Error> {
    const DT: f64 = 1. / 1_073_741_824.;
    let (_, pinch) = saturation(0.5);
    let cgd = |drain: f64| {
        let fraction = pinch / 2_f64.mul_add(pinch, -drain.min(pinch));
        (2. / 3. * COX * WIDTH * LENGTH).mul_add(fraction.mul_add(-fraction, 1.), OVERLAP)
    };
    let c = probes(base, sign, [3., 2.5, 0., -0.5])?;
    let mut run = c.transient(Integration::BackwardEuler)?;
    let mut previous = 3.;
    for i in 1..=16 {
        let t = f64::from(i) * DT;
        let drain = 2.75_f64.mul_add(-(TAU * 33_554_432. * t).sin(), 3.);
        let [id, ig, is, ib] = run.step(t, &[("VD", sign * drain)])?.mos_currents("M")?;
        close(
            ig,
            sign * (previous - drain) * cgd(previous).midpoint(cgd(drain)) / DT,
        );
        close(id + ig + is + ib, 0.);
        rows.push([t, id, ig, is, ib]);
        previous = drain;
    }
    Ok(())
}

fn noise(base: &Mos3Model, sign: f64, rows: &mut Vec<[f64; 5]>) -> Result<(), Error> {
    let mut device = *base;
    device.common.flicker_coefficient = 1e-28;
    device.common.flicker_exponent = 1.5;
    let c = Circuit::new([
        ("VG", "g", "0", Voltage(sign * 2.5)),
        ("VDD", "supply", "0", Voltage(sign * 4.)),
        ("R", "supply", "d", Resistor(2000.)),
        ("M", "d", "0", Mos3("g", "0", device)),
    ])?
    .with_tolerances(Tolerances {
        relative: Some(1e-11),
        voltage: Some(1e-13),
        current: Some(1e-16),
    })?;
    let analysis = c.noise("VG", "d", "0")?;
    let (drive, pinch) = saturation(0.);
    let gm = 5e-5 * WIDTH / LENGTH * pinch;
    let id = 0.5 * gm * drive;
    let white = 4. * 1.380_649e-23 * 300.15 * (2_f64.mul_add(gm / 3., 1. / 2000.));
    let flicker = 1e-28 * id.powf(1.5) / (WIDTH * LENGTH * COX.powi(2));
    for hz in [1e3, 1e6, 1e9] {
        let p = analysis.at(hz)?;
        let input = p.input_density.ok_or(Error::NonFinite)?;
        let susceptance = TAU * hz * OVERLAP;
        let impedance = C::ONE / C::new(1. / 2000. + 1e-12, susceptance);
        let gain = C::new(-gm, susceptance) * impedance;
        close((p.gain - gain).norm(), 0.);
        close(
            p.output_density * 1e9,
            impedance.norm() * (white + flicker / hz).sqrt() * 1e9,
        );
        close(input * gain.norm() * 1e9, p.output_density * 1e9);
        rows.push([
            hz,
            p.gain.re,
            p.gain.im,
            input * 1e9,
            p.output_density * 1e9,
        ]);
    }
    Ok(())
}

pub fn samples() -> Result<Vec<[f64; 5]>, Error> {
    let mut rows = vec![];
    for (channel, sign) in [(Channel::N, 1.), (Channel::P, -1.)] {
        let base = model(channel, sign);
        terminals(&base, sign, &mut rows)?;
        short_channel(&base, sign, &mut rows)?;
        transient(&base, sign, &mut rows)?;
        noise(&base, sign, &mut rows)?;
    }
    Ok(rows)
}

#[test]
fn level_three_terminal_slopes_charge_and_noise_match_analytical_limits() -> Result<(), Error> {
    assert_eq!(samples()?.len(), 152);
    Ok(())
}
