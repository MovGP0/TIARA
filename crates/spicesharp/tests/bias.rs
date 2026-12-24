//! Mixed operating points and switch history (TIARA-klgf.16.5).
use spicesharp::{
    Circuit,
    DcOverride::{Resistance, Source},
    DiodeModel,
    Element::{self, Current, Diode, Resistor, Voltage},
    Error, MIN_RESISTANCE, Switch, SwitchControl, SwitchModel,
};

fn close(value: f64, expected: f64) {
    assert!(
        (value - expected).abs() <= 1e-9_f64.mul_add(expected.abs(), 1e-14),
        "{value:e} != {expected:e}"
    );
}

#[test]
fn mixed_bias_solves_shockley_load_without_changing_the_circuit() -> Result<(), Error> {
    let model = DiodeModel {
        saturation_current: 1e-12,
        emission: 1.3,
        ..Default::default()
    };
    let circuit = Circuit::new([
        ("V", "in", "0", Voltage(0.)),
        ("feed", "in", "out", Resistor(1000.)),
        ("load", "out", "0", Resistor(2000.)),
        ("I", "0", "out", Current(0.)),
        ("D", "out", "0", Diode(model)),
    ])?;
    for (k, series, shunt) in [
        (20_f64, 250_f64, 1500.),
        (1., 400., 800.),
        (0., 500., 250.),
        (20., 250_f64, 1500.),
    ] {
        let v = k * model.emission * (1.380_649e-23 * 300.15 / 1.602_176_634e-19);
        let junction = model.saturation_current.mul_add(k.exp_m1(), v * 1e-12);
        let injection = v / (2. * shunt);
        let feed = junction + injection;
        let p = circuit.op_at(
            [
                Resistance("feed", series),
                Source("I", injection),
                Resistance("load", shunt),
                Source("V", series.mul_add(feed, v)),
            ],
            None,
        )?;
        close(p.voltage("out")?, v);
        close(p.current("V")?, -feed);
        close(p.current("feed")?, feed);
        close(p.current("D")?, junction);
        close(p.current("load")?, v / shunt);
        close(p.current("I")?, injection);
    }
    close(circuit.op()?.voltage("out")?, 0.);
    let restored = circuit.op_with(&[("V", -0.3)])?;
    close(restored.current("load")?, restored.voltage("out")? / 2000.);
    Ok(())
}

#[test]
fn resistor_changes_survive_switch_retries_and_only_accepted_history_carries() -> Result<(), Error>
{
    let switch = Element::Switch(Switch {
        control: SwitchControl::Voltage("tap", "0"),
        initially_on: false,
        model: SwitchModel {
            threshold: 2.,
            hysteresis: 1.,
            on_resistance: 1.,
            off_resistance: 1e6,
        },
    });
    let c = Circuit::new([
        ("V", "in", "0", Voltage(4.)),
        ("top", "in", "tap", Resistor(8.)),
        ("base", "tap", "0", Resistor(8.)),
        ("load", "in", "out", Resistor(500.)),
        ("S", "out", "0", switch),
    ])?;
    let mut previous = None;
    for (top, on) in [
        (8., false),
        (2., true),
        (8., true),
        (24., true),
        (32., false),
        (8., false),
    ] {
        let point = c.op_at(
            [Resistance("top", top), Resistance("load", 999.)],
            previous.as_ref(),
        )?;
        close(point.voltage("tap")?, 32. / (top + 8.));
        assert_eq!(point.switches().is_on("S")?, on);
        let current = 4. / (999. + if on { 1. } else { 1e6 });
        close(point.current("load")?, current);
        close(point.current("S")?, current);
        close(point.current("V")?, -current - 4. / (top + 8.));
        previous = Some(point.switches().clone());
        assert!(!c.op()?.switches().is_on("S")?);
    }
    Ok(())
}

#[test]
fn validate_each_target_and_keep_source_only_calls_strict() -> Result<(), Error> {
    let c = Circuit::new([("a", "x", "0", Voltage(1.)), ("b", "x", "0", Resistor(5.))])?;
    for r in [f64::NAN, f64::INFINITY, 0., -1., MIN_RESISTANCE / 2.] {
        assert!(matches!(c.op_at([Resistance("b",r)],None), Err(Error::InvalidValue(n)) if n=="b"));
    }
    close(
        c.op_at([Resistance("b", MIN_RESISTANCE)], None)?
            .current("b")?,
        MIN_RESISTANCE.recip(),
    );
    assert!(
        matches!(c.op_at([Resistance("b",1.),Resistance("b",2.)],None),Err(Error::Duplicate(n)) if n=="b")
    );
    assert!(matches!(c.op_at([Resistance("z",1.)],None),Err(Error::Unknown(n)) if n=="z"));
    assert!(matches!(c.op_at([Resistance("a",1.)],None),Err(Error::NotResistor(n)) if n=="a"));
    assert!(matches!(c.op_at([Source("b",1.)],None),Err(Error::InvalidExcitation(n)) if n=="b"));
    assert!(matches!(c.op_with(&[("b",1.)]),Err(Error::InvalidExcitation(n)) if n=="b"));
    assert!(
        matches!(c.op_with_switches(&[("b",1.)],c.op()?.switches()),Err(Error::InvalidExcitation(n)) if n=="b")
    );
    close(c.op()?.current("b")?, 0.2);
    Ok(())
}
