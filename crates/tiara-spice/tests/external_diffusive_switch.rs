//! Caller-managed localization integrates the original topology all
//! the way to the crossing. Only accepted trials change the convolution.
use tiara_spice::{
    Circuit,
    Element::{DistributedLine, Resistor, Voltage},
    Error, Rlgc, Switch, SwitchControl, SwitchModel,
};

fn section(level: f64) -> Result<Circuit<'static>, Error> {
    Circuit::new([
        ("V", "in", "0", Voltage(1.)),
        ("Rs", "in", "a", Resistor(1.)),
        ("gate", "g", "0", Voltage(level)),
        (
            "rc",
            "a",
            "0",
            DistributedLine(
                ["b", "0"],
                Rlgc {
                    resistance: 1.,
                    capacitance: 1.,
                    length: 1.,
                    ..Default::default()
                },
            ),
        ),
        (
            "load",
            "b",
            "0",
            tiara_spice::Element::Switch(Switch {
                control: SwitchControl::Voltage("g", "0"),
                model: SwitchModel {
                    threshold: 0.5,
                    hysteresis: 0.1,
                    on_resistance: 1.,
                    off_resistance: 3.,
                },
                initially_on: false,
            }),
        ),
    ])
}

#[test]
fn competing_switch_trials_keep_the_old_load_until_acceptance() -> Result<(), Error> {
    let c = section(0.)?;
    let mut history = c
        .dispersive_history(Some(&c.op()?))?
        .ok_or(Error::NonFinite)?;
    let probe = |t: f64| {
        section(t)?
            .with_dispersive_inputs(&history, t)?
            .transient_left_limit(t, t.recip(), &[], &[], &[])
    };
    let (early, crossed) = probe(0.59)?;
    assert!(!crossed);
    let (event, crossed) = probe(0.6_f64.next_up())?;
    assert!(crossed);
    assert!(!event.point.switches().is_on("load")?);
    assert!((event.point.voltage("b")? - 0.6).abs() < 1e-12);
    assert!((event.point.current("load")? - 0.2).abs() < 1e-12);
    history.accept(&event.point, true)?;
    assert!(history.accept(&early.point, false).is_err());
    let time = history.time();
    assert_eq!(time.to_bits(), 0.6_f64.next_up().to_bits());
    let edge = history.launch_with_sample(section(time)?, &[])?;
    let after = edge.point.ok_or(Error::NonFinite)?;
    assert!(edge.switches.is_on("load")?);
    assert!((after.voltage("b")? - 0.6).abs() < 1e-12);
    assert!((after.current("load")? - 0.6).abs() < 1e-12);
    let mut next = section(0.5)?;
    next.restore_switches(&edge.switches)?;
    let point = next
        .with_dispersive_inputs(&history, time + 0.125)?
        .transient_point(8., &[])?;
    assert!(point.switches().is_on("load")?);
    assert!(point.voltage("b")? < 0.6);
    Ok(())
}
