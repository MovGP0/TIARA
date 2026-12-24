//! TIARA-klgf.25.2. Terminal current signs, DC transfer and series drops.
use spicesharp::{
    Channel, Circuit,
    Element::{Jfet, Resistor, Voltage},
    Error, JfetModel, Sweep,
};

const BOTH: [(Channel, f64); 2] = [(Channel::N, 1.), (Channel::P, -1.)];

fn fixture(model: JfetModel, d: f64, g: f64, s: f64) -> Result<Circuit<'static>, Error> {
    Circuit::new([
        ("D", "d", "0", Voltage(d)),
        ("G", "g", "0", Voltage(g)),
        ("S", "s", "0", Voltage(s)),
        ("J", "d", "s", Jfet("g", model)),
    ])
}

fn close(got: f64, want: f64) {
    assert!(
        (got - want).abs() < 1e-9_f64.mul_add(want.abs(), 1e-14),
        "{got:e} expected {want:e}"
    );
}

fn gate(v: f64) -> f64 {
    if v < -0.5 {
        1e-12_f64.mul_add(v, -1e-14)
    } else {
        let vt = 1.380_622_6e-23 * 300.15 / 1.602_191_8e-19;
        1e-14_f64.mul_add((v / vt).exp_m1(), 1e-12 * v)
    }
}

#[test]
fn transfer_sweep_covers_both_directions_and_polarities() -> Result<(), Error> {
    for (channel, sign) in BOTH {
        let model = JfetModel {
            channel,
            lambda: 0.02,
            ..JfetModel::default()
        };
        for (d, s) in [(5., 0.), (0.5, 0.), (0., 0.5), (0., 5.), (0., 0.)] {
            let net = fixture(model, d * sign, 0., s * sign)?;
            for row in net.dc("G", Sweep::linear(-3. * sign, 0., 0.5 * sign)?)? {
                let (voltage, p) = row?;
                let [id, ig, is] = p.jfet_currents("J")?;
                let g = voltage * sign;
                let over = (g + 2.).max(0.);
                let drop = (d - s).abs();
                // Square-law channel = integral of twice the local overdrive.
                let end = (over - drop).max(0.);
                let mag =
                    model.beta * over.mul_add(over, -end * end) * model.lambda.mul_add(drop, 1.);
                let current = mag.copysign(d - s);
                close(id, sign * (current - gate(g - d)));
                close(ig, sign * (gate(g - d) + gate(g - s)));
                close(is, sign * (-current - gate(g - s)));
                close(id + ig + is, 0.);
                close(p.current("J")?, id);
                for (src, i) in [("D", id), ("G", ig), ("S", is)] {
                    close(p.current(src)?, -i);
                }
            }
        }
    }
    Ok(())
}

#[test]
fn drain_and_source_series_drops_match_explicit_resistors() -> Result<(), Error> {
    for (channel, sign) in BOTH {
        let model = JfetModel {
            channel,
            b: 0.65,
            lambda: 0.05,
            ..JfetModel::default()
        };
        for (d, s) in [(3., 0.), (0., 3.), (0.3, 0.), (0., 0.3)] {
            let (d, s, g) = (sign * d, sign * s, -sign * 0.4);
            let explicit = Circuit::new([
                ("D", "d", "0", Voltage(d)),
                ("G", "g", "0", Voltage(g)),
                ("S", "s", "0", Voltage(s)),
                ("RD", "d", "x", Resistor(210.)),
                ("RS", "s", "y", Resistor(380.)),
                ("J", "x", "y", Jfet("g", model)),
            ])?
            .op()?;
            let actual = fixture(
                JfetModel {
                    rd: 210.,
                    rs: 380.,
                    ..model
                },
                d,
                g,
                s,
            )?
            .op()?;
            for (i, want) in actual
                .jfet_currents("J")?
                .into_iter()
                .zip(explicit.jfet_currents("J")?)
            {
                close(i, want);
            }
            close(actual.current("J")?, explicit.current("RD")?);
            close(actual.current("S")?, -explicit.current("RS")?);
        }
    }
    Ok(())
}

#[test]
fn gate_forward_current_and_off_state_have_independent_paths() -> Result<(), Error> {
    for (channel, sign) in BOTH {
        let model = JfetModel {
            channel,
            beta: 0.,
            ..JfetModel::default()
        };
        let [id, ig, is] = fixture(model, sign * 2., sign * 0.65, 0.)?
            .op()?
            .jfet_currents("J")?;
        close(id, -sign * gate(-1.35));
        close(is, -sign * gate(0.65));
        close(ig, sign * (gate(-1.35) + gate(0.65)));
    }
    Ok(())
}

#[test]
fn invalid_models_and_floating_gate_networks_are_rejected() -> Result<(), Error> {
    let base = JfetModel::default();
    for model in [
        JfetModel {
            vto: f64::NAN,
            ..base
        },
        JfetModel { rd: -1., ..base },
        JfetModel { pb: 0., ..base },
        JfetModel {
            lambda: -0.01,
            ..base
        },
        JfetModel {
            b: 0.9,
            vto: base.pb,
            ..base
        },
        JfetModel {
            saturation_current: 0.,
            ..base
        },
        JfetModel { beta: -1., ..base },
    ] {
        assert!(fixture(model, 0., 0., 0.).is_err());
    }
    let net = Circuit::new([
        ("ref", "r", "0", Voltage(0.)),
        ("J", "d", "s", Jfet("g", base)),
    ])?;
    assert!(matches!(net.op(), Err(Error::Singular(_))));
    assert!(fixture(base, 0., 0., 0.)?.op()?.jfet_currents("D").is_err());
    Ok(())
}
