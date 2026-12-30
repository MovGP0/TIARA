//! Differentiated voltage loops at capacitive JFET gates.
use tiara_spice::{
    Channel, Circuit,
    Element::{Capacitor, DistributedLine, Jfet, Resistor, Voltage},
    Error, Integration, JfetModel, Rlgc, Waveform,
};

const T: f64 = 5e-9;
const Z: f64 = 50.;
const CABLE: Rlgc = Rlgc {
    length: 1.,
    inductance: Z * T,
    capacitance: T / Z,
    resistance: Z,
    conductance: 0.,
};
const KINDS: [(Channel, f64); 2] = [(Channel::N, 1.), (Channel::P, -1.)];

fn model(channel: Channel) -> JfetModel {
    JfetModel {
        channel,
        cgs: 1e-10,
        cgd: 5e-11,
        ..JfetModel::default()
    }
}

fn railed(ch: Channel) -> Result<Circuit<'static>, Error> {
    let s = if matches!(ch, Channel::N) { 1. } else { -1. };
    let m = model(ch);
    Circuit::new([
        ("V", "in", "0", Voltage(-s)),
        ("Rg", "in", "a", Resistor(Z)),
        ("line", "a", "0", DistributedLine(["g", "0"], CABLE)),
        ("Vdd", "d", "0", Voltage(3. * s)),
        ("J", "d", "0", Jfet("g", m)),
    ])
}

/// C = dQ/dV by central difference of Q = -2 C0 sqrt(1 - V).
fn cap(c0: f64, v: f64) -> f64 {
    let (q, h) = (|v: f64| -2. * c0 * (1. - v).sqrt(), 1e-6);
    (q(v + h) - q(v - h)) / (2. * h)
}

#[test]
fn railed_drain_splits_front_current_by_biased_capacitance() -> Result<(), Error> {
    let attenuation = (-0.5_f64).exp();
    for (ch, s) in KINDS {
        let c = railed(ch)?;
        let mut launch = c.transient(Integration::Trapezoidal)?;
        let r0 = launch.settle_lines(&[("V", -0.5 * s)])?; // was Singular(J)
        let dc = c.op()?;
        assert!((r0.jfet_currents("J")?[1] - dc.jfet_currents("J")?[1]).abs() < 1e-14);
        let wave = Waveform::pulse(-s, -0.5 * s, 0., 0., 0., 4. * T, 8. * T)?;
        let mut run = c.transient(Integration::Trapezoidal)?;
        let left = run.advance_waveforms(T, T / 8., &[("V", &wave)])?;
        assert!(run.line_jump());
        let right = run.settle_lines(&[("V", -0.5 * s)])?;
        assert!((right.voltage("g")? - left.voltage("g")?).abs() < 1e-12);
        let (before, after) = (left.jfet_currents("J")?, right.jfet_currents("J")?);
        let [dd, dg, ds] = std::array::from_fn(|k| after[k] - before[k]);
        assert!((dg - 0.5 * s * attenuation / Z).abs() < 1e-11); // held gate shorts the incident wave
        let vg = s * left.voltage("g")?;
        let (cgs, cgd) = (cap(1e-10, vg), cap(5e-11, vg - 3.));
        let w = cgd / (cgs + cgd);
        assert!(w.mul_add(dg, dd).abs() < 1e-12 && (1. - w).mul_add(dg, ds).abs() < 1e-12);
        assert!(
            (cgs / cgd - 2.).abs() > 0.5,
            "biased ratio must differ from C0 ratio"
        );
        let dvdd = right.current("Vdd")? - left.current("Vdd")?;
        assert!((dvdd + dd).abs() < 1e-12); // KCL at d: supply carries the GD charge current
        assert!((dd + dg + ds).abs() < 1e-15);
    }
    Ok(())
}

#[test]
fn rail_changed_at_the_front_is_refused_and_rolled_back() -> Result<(), Error> {
    for (ch, s) in KINDS {
        let wave = Waveform::pulse(-s, -0.5 * s, 0., 0., 0., 4. * T, 8. * T)?;
        let c = railed(ch)?;
        let mut run = c.transient(Integration::Trapezoidal)?;
        run.advance_waveforms(T, T / 8., &[("V", &wave)])?;
        let mut clean = run.clone();
        assert!(
            matches!(run.settle_lines(&[("V", -0.5 * s), ("Vdd", 2. * s)]),
            Err(Error::InvalidValue(n)) if n.contains('J'))
        );
        let (x, y) = (
            run.settle_lines(&[("V", -0.5 * s)])?,
            clean.settle_lines(&[("V", -0.5 * s)])?,
        );
        assert_eq!(
            x.jfet_currents("J")?.map(f64::to_bits),
            y.jfet_currents("J")?.map(f64::to_bits)
        );
    }
    Ok(())
}

#[test]
fn ramp_start_at_arrival_adds_opposite_gate_currents() -> Result<(), Error> {
    for (channel, sign) in KINDS {
        let c = railed(channel)?;
        let wave = Waveform::pulse(-sign, -0.5 * sign, 0., 0., 0., 4. * T, 8. * T)?;
        let supply = Waveform::pwl([(0., 3. * sign), (T, 3. * sign), (2. * T, 3.5 * sign)])?;
        let sources = [("V", &wave), ("Vdd", &supply)];
        let mut run = c.transient(Integration::Gear(2))?;
        let left = run.advance_waveforms(T, T / 8., &sources)?;
        let flat = run.clone().settle_lines(&[("V", -0.5 * sign)])?;
        let ramp = run.settle_waveforms(&sources)?;
        let vg = sign * left.voltage("g")?;
        let gs = cap(1e-10, vg);
        let gd = cap(5e-11, vg - 3.);
        // At fixed total gate current the series equivalent sees dVds/dt.
        let transfer = (0.5 * sign / T) / (gs.recip() + gd.recip());
        let delta = ramp
            .jfet_currents("J")?
            .into_iter()
            .zip(flat.jfet_currents("J")?);
        for ((new, old), expected) in delta.zip([transfer, 0., -transfer]) {
            assert!((new - old - expected).abs() < 2e-11);
        }
        assert!((ramp.current("Vdd")? + ramp.current("J")?).abs() < 1e-14);
    }
    Ok(())
}

#[test]
fn floating_rail_chain_counts_source_orientation_and_gate_slew() -> Result<(), Error> {
    for (channel, sign) in KINDS {
        let c = Circuit::new([
            ("Vs", "s", "0", Voltage(2. * sign)),
            ("Vr", "s", "mid", Voltage(-sign)),
            ("Vd", "d", "mid", Voltage(2. * sign)),
            ("Vg", "g", "0", Voltage(sign)),
            ("J", "d", "s", Jfet("g", model(channel))),
        ])?;
        let dc = c.op()?;
        let mut run = c.transient(Integration::BackwardEuler)?;
        let g = Waveform::pwl([(0., sign), (T, 1.3 * sign)])?;
        let r = Waveform::pwl([(0., -sign), (T, -0.5 * sign)])?;
        let p = run.settle_waveforms(&[("Vg", &g), ("Vr", &r)])?;
        let gs = cap(1e-10, -1.) * 0.3 * sign / T;
        let gd = cap(5e-11, -4.) * 0.8 * sign / T;
        for (name, change) in [("Vd", gd), ("Vr", -gd), ("Vg", -gs - gd), ("Vs", gs + gd)] {
            let actual = p.current(name)? - dc.current(name)?;
            assert!(
                (actual - change).abs() < 2e-11,
                "{name} {actual} vs {change}"
            );
        }
    }
    Ok(())
}

#[test]
fn external_capacitor_and_two_parallel_gates_share_the_incident_current() -> Result<(), Error> {
    for (channel, sign) in KINDS {
        let mut devices = [
            ("V", "in", "0", Voltage(-sign)),
            ("Rg", "in", "a", Resistor(Z)),
            ("line", "a", "0", DistributedLine(["g", "0"], CABLE)),
            ("Vdd", "d", "0", Voltage(3. * sign)),
            ("J", "d", "0", Jfet("g", model(channel))),
            (
                "J2",
                "d",
                "0",
                Jfet(
                    "g",
                    JfetModel {
                        cgs: 3e-11,
                        cgd: 2e-10,
                        ..model(channel)
                    },
                ),
            ),
            ("C", "0", "g", Capacitor(3e-10)),
        ];
        for _ in 0..2 {
            devices.reverse();
            let c = Circuit::new(devices)?;
            let wave = Waveform::pulse(-sign, -0.5 * sign, 0., 0., 0., 4. * T, 8. * T)?;
            let mut run = c.transient(Integration::BackwardEuler)?;
            let left = run.advance_waveforms(T, T / 8., &[("V", &wave)])?;
            let right = run.settle_waveforms(&[("V", &wave)])?;
            let vg = sign * left.voltage("g")?;
            let gs = 1.3e-10 / (1. - vg).sqrt();
            let gd = 2.5e-10 / (4. - vg).sqrt();
            let slew = 0.5 * sign * (-0.5_f64).exp() / Z / (gs + gd + 3e-10);
            for (name, current) in [
                ("Vdd", gd * slew),
                ("C", -3e-10 * slew),
                ("J", -0.2 * gd * slew),
                ("J2", -0.8 * gd * slew),
            ] {
                let actual = right.current(name)? - left.current(name)?;
                assert!(
                    (actual - current).abs() < 1e-12,
                    "{name} {actual} vs {current}"
                );
            }
        }
    }
    Ok(())
}
