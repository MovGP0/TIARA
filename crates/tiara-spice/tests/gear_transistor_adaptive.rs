//! Adaptive rejection and charge recovery (TIARA-klgf.18.7.5).
use tiara_spice::{
    BipolarDynamics, BipolarModel, Channel, Circuit,
    Element::{Bipolar, Jfet, Mos1, Resistor},
    Error,
    Integration::Gear,
    JfetModel, Mos1Capacitances, Mos1Model, Polarity, TransientAccuracy,
};

// Three independent discharges through 1 kΩ. Each node has a total
// zero-bias capacitance of 2 pF. Reverse leakage is below 1e-20 A.
fn fixture(channel: Channel, polarity: Polarity, sign: f64) -> Result<Circuit<'static>, Error> {
    let bipolar = BipolarModel {
        polarity,
        junction_shunt: 0.,
        saturation_current: 1e-30,
        ..BipolarModel::default()
    };
    let mos = Mos1Model {
        channel,
        vto: sign,
        junction_shunt: 0.,
        saturation_current: 1e-24,
        capacitances: Mos1Capacitances {
            cgso: 1e-8,
            cgdo: 1e-8,
            ..Mos1Capacitances::default()
        },
        ..Mos1Model::default()
    };
    let jfet = JfetModel {
        channel,
        cgs: 1e-12,
        cgd: 1e-12,
        pb: 1.,
        junction_shunt: 0.,
        saturation_current: 1e-24,
        ..JfetModel::default()
    };
    Circuit::new([
        ("RQ", "base", "0", Resistor(1e3)),
        ("RM", "mos", "0", Resistor(1e3)),
        ("RJ", "gate", "0", Resistor(1e3)),
        ("Q", "0", "0", Bipolar("base", bipolar)),
        ("M", "0", "0", Mos1("mos", "0", mos)),
        ("J", "0", "0", Jfet("gate", jfet)),
    ])?
    .with_bipolar_dynamics(
        "Q",
        BipolarDynamics {
            cje: 1e-12,
            cjc: 1e-12,
            mje: 0.,
            mjc: 0.,
            xcjc: 0.6,
            ..BipolarDynamics::default()
        },
    )
}

#[test]
fn rejected_trials_preserve_linear_and_nonlinear_discharge() -> Result<(), Error> {
    for (channel, polarity, sign) in [
        (Channel::N, Polarity::Npn, 1.),
        (Channel::P, Polarity::Pnp, -1.),
    ] {
        let circuit = fixture(channel, polarity, sign)?;
        for order in 2..=6 {
            let mut run = circuit.transient_with_ic(Gear(order), &[])?;
            run.set_bipolar_ic("Q", -sign, 0.)?;
            run.set_mos1_ic("M", -sign, 0., 0.)?;
            run.set_jfet_ic("J", -3. * sign, 0.)?;
            let accuracy = TransientAccuracy {
                relative: 1e-6,
                ..TransientAccuracy::default()
            };
            let stop = 4e-9;
            let out = run.advance_adaptive(stop, stop, &[], accuracy)?;
            assert!(out.rejected_trials > 0);
            let point = out.point;
            let decay = (-stop / 2e-9).exp();
            // The JFET obeys C(v) = C0 / sqrt(1-v). Substitution
            // u = sqrt(1-v) gives 2 R C0 du/dt = 1-u² with u(0)=2.
            let ratio = decay / 3.;
            let root = (1. + ratio) / (1. - ratio);
            for (node, current, expected) in [
                ("base", point.bipolar_currents("Q")?[1], -decay),
                ("mos", point.mos1_currents("M")?[1], -decay),
                (
                    "gate",
                    point.jfet_currents("J")?[1],
                    root.mul_add(-root, 1.),
                ),
            ] {
                let voltage = point.voltage(node)?;
                let error = sign.mul_add(-expected, voltage);
                assert!(error.abs() < 1e-5, "Gear {order} {node}: error {error:e}");
                assert!(1e3_f64.mul_add(current, voltage).abs() < 1e-9);
            }
        }
    }
    Ok(())
}
