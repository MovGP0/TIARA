//! Level 2 comparisons against the pinned upstream runner. Keep the
//! terminal, derivative and charge checks available without .NET too.
use super::close;
use tiara_spice::{
    Channel, Circuit, Complex64 as C, Element::*, Error, Integration, Mos1Capacitances,
    Mos1Geometry, Mos1Model, Mos2Model, Tolerances,
};

const WIDTH: f64 = 20e-6;
const LENGTH: f64 = 5e-6; // 7 µm drawn minus two 1 µm diffusions.
const OVERLAP: f64 = WIDTH * 1e-8;

fn model(channel: Channel, sign: f64) -> Mos2Model {
    Mos2Model {
        common: Mos1Model {
            channel,
            vto: sign * 0.8,
            kp: Some(5e-5),
            lambda: 0.02,
            gamma: 0.4,
            phi: 0.72,
            ld: 1e-6,
            tox: 1e-7,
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
        ucrit: 5000.,
        uexp: 0.2,
        ..Default::default()
    }
}

fn probes(m: &Mos2Model, sign: f64, dc: [f64; 4]) -> Result<Circuit<'static>, Error> {
    let [drain, gate, source, body] = dc.map(|v| sign * v);
    Circuit::new([
        ("VD", "d", "0", Voltage(drain)),
        ("VG", "g", "0", Voltage(gate)),
        ("VS", "s", "0", Voltage(source)),
        ("VB", "b", "0", Voltage(body)),
        ("M", "d", "s", Mos2("g", "b", *m)),
    ])
}

fn noise(m: &Mos2Model, sign: f64, rows: &mut Vec<[f64; 5]>) -> Result<(), Error> {
    let mut device = *m;
    device.common.saturation_current = 1e-24;
    let c = Circuit::new([
        ("VG", "g", "0", Voltage(sign * 2.5)),
        ("VDD", "supply", "0", Voltage(sign * 4.)),
        ("R", "supply", "d", Resistor(2000.)),
        ("M", "d", "0", Mos2("g", "0", device)),
    ])?
    .with_tolerances(Tolerances {
        relative: Some(1e-11),
        voltage: Some(1e-13),
        current: Some(1e-16),
    })?;
    let analysis = c.noise("VG", "d", "0")?;
    for hz in [1e3, 1e6, 1e9] {
        let p = analysis.at(hz)?;
        let input = p.input_density.ok_or(Error::NonFinite)?;
        close(input * p.gain.norm() * 1e9, p.output_density * 1e9);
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

fn transient(m: &Mos2Model, sign: f64, rows: &mut Vec<[f64; 5]>) -> Result<(), Error> {
    const DT: f64 = 1. / 1_073_741_824.;
    // Solve the pinch-off condition independently at fixed VGS and VBS.
    // The overlap is always present, with mobile charge below pinch-off.
    let phi: f64 = 0.72;
    let delta = 0.6 * std::f64::consts::FRAC_PI_4 * 3. * 1e-7 / WIDTH;
    let surface = phi + 0.5;
    let drive = delta.mul_add(-surface, 0.4_f64.mul_add(phi.sqrt(), 2.5 - 0.8));
    let mut lower = 0_f64;
    let mut upper = drive;
    for _ in 0..55 {
        let v = lower.midpoint(upper);
        if (1. + delta).mul_add(v, 0.4 * (surface + v).sqrt()) < drive {
            lower = v;
        } else {
            upper = v;
        }
    }
    let oxide = 3.9 * 8.854_187_818_8e-12 / 1e-7 * WIDTH * LENGTH;
    let cgd = |d: f64| {
        let fraction = lower / 2_f64.mul_add(lower, -d.min(lower));
        ((2. / 3.) * oxide).mul_add(fraction.mul_add(-fraction, 1.), OVERLAP)
    };
    let c = probes(m, sign, [3., 2.5, 0., -0.5])?;
    let mut run = c.transient(Integration::BackwardEuler)?;
    let mut previous = 3.;
    for i in 1..=16 {
        let t = f64::from(i) * DT;
        let drain = 2.75_f64.mul_add(-(std::f64::consts::TAU * 33_554_432. * t).sin(), 3.);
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

pub fn samples() -> Result<Vec<[f64; 5]>, Error> {
    const HZ: f64 = 1e7;
    const H: f64 = 3e-6;
    let mut rows = vec![];
    for (channel, sign) in [(Channel::N, 1.), (Channel::P, -1.)] {
        let base = model(channel, sign);
        for bias in [
            [2., -0.5, 0., -0.25],
            [0.25, 2., 0., -0.25],
            [3., 2.5, 0., -0.5],
            [0., 2., 0.25, -0.25],
            [0., 2.5, 3., -0.5],
            [1., 1.1, 0., -0.75],
        ] {
            let c = probes(&base, sign, bias)?;
            let [id, ig, is, ib] = c.op()?.mos_currents("M")?;
            rows.push([sign * bias[1], id, ig, is, ib]);
            for (drive, index) in [("VG", 1), ("VD", 0), ("VB", 3)] {
                let [drain, gate, source, bulk] =
                    c.ac(HZ, &[(drive, C::ONE)])?.mos_currents("M")?;
                let v = sign * bias[index];
                let plus = c.op_with(&[(drive, v + H)])?.current("M")?;
                let minus = c.op_with(&[(drive, v - H)])?.current("M")?;
                close(drain.re, (plus - minus) / (2. * H));
                close((drain + gate + source + bulk).norm(), 0.);
                rows.push([HZ, drain.re, gate.re, source.re, bulk.re]);
                rows.push([HZ, drain.im, gate.im, source.im, bulk.im]);
            }
        }
        let mut short = Mos2Model {
            nsub: 1e16,
            xj: 2.5e-7,
            nfs: 5e10,
            ..base
        };
        for (vmax, drain, gates) in [
            (0., 1.5, &[0.3, 0.65, 0.75, 0.9, 1.15, 2.4][..]),
            (1e5, 3., &[1.25, 2., 3.][..]),
        ] {
            short.vmax = vmax;
            let mut last = 0.;
            for &gate in gates {
                let c = probes(&short, sign, [drain, gate, 0., -0.25])?;
                let [id, ig, is, ib] = c.op()?.mos_currents("M")?;
                close(id + ig + is + ib, 0.);
                assert!(sign * id > last);
                last = sign * id;
                rows.push([sign * gate, id, ig, is, ib]);
            }
        }
        transient(&base, sign, &mut rows)?;
        noise(&base, sign, &mut rows)?;
    }
    Ok(rows)
}

#[test]
fn active_and_reverse_terminals_follow_local_derivatives_and_meyer_charge() -> Result<(), Error> {
    assert_eq!(samples()?.len(), 140);
    Ok(())
}
