//! Analytic tests for finite-resistance switches (TIARA-klgf.29).
use tiara_spice::{
    Circuit,
    Element::{self, Current, Resistor, Voltage},
    Error, Switch,
    SwitchControl::{self, Current as Sense, Voltage as Across},
    SwitchModel,
};

const fn part(
    control: SwitchControl<'static>,
    threshold: f64,
    hysteresis: f64,
    initially_on: bool,
) -> Element<'static> {
    Element::Switch(Switch {
        control,
        model: SwitchModel {
            on_resistance: 1.,
            off_resistance: 1e6,
            threshold,
            hysteresis,
        },
        initially_on,
    })
}

fn load(switch: &Element<'static>) -> Result<Circuit<'static>, Error> {
    Circuit::new([
        ("V", "in", "0", Voltage(10.)),
        ("R", "in", "out", Resistor(999.)),
        ("S", "out", "0", *switch),
        ("VC", "c", "0", Voltage(2.5)),
        ("Vref", "ref", "0", Voltage(0.5)),
        ("I", "0", "sense", Current(0.)),
        ("VS", "sense", "0", Voltage(0.)),
    ])
}

fn check(point: &tiara_spice::Point<'_, f64>, on: bool) -> Result<(), Error> {
    let ohms = if on { 1. } else { 1e6 };
    let current = 10. / (999. + ohms);
    assert_eq!(point.switches().is_on("S")?, on);
    for value in [
        point.current("R")?,
        point.current("S")?,
        -point.current("V")?,
    ] {
        assert!((value - current).abs() < 1e-14);
    }
    assert!((ohms.mul_add(-current, point.voltage("out")?)).abs() < 1e-10);
    Ok(())
}

#[test]
fn signed_controls_forward_references_and_band_memory() -> Result<(), Error> {
    for seed in [false, true] {
        let voltage = load(&part(Across("c", "ref"), 2., 0.5, seed))?;
        check(&voltage.op()?, seed)?;
        for (v, on) in [(0., false), (2., seed), (3., seed), (3.1, true)] {
            check(&voltage.op_with(&[("VC", v)])?, on)?;
        }
        let current = load(&part(Sense("VS"), 0.001, 0.0002, seed))?;
        for (i, on) in [(-0.002, false), (0.001, seed), (0.002, true)] {
            check(&current.op_with(&[("I", i)])?, on)?;
        }
    }
    Ok(())
}

#[test]
fn invalid_control_model_and_floating_inputs_are_named() {
    assert!(matches!(load(&part(Sense("R"),0.,0.,false)),Err(Error::InvalidControl(n)) if n=="R"));
    assert!(matches!(load(&part(Sense("X"),0.,0.,false)),Err(Error::InvalidControl(n)) if n=="X"));
    assert!(
        matches!(load(&part(Across("c","0"),0.,-1.,false)),Err(Error::InvalidValue(n)) if n=="S")
    );
    assert!(
        matches!(load(&part(Across("missing","0"),0.,0.,false)).and_then(|c|c.op()),Err(Error::Singular(n)) if n=="missing")
    );
    for r in [0., 1e-13, -1., f64::INFINITY, f64::NAN] {
        assert!(
            !SwitchModel {
                on_resistance: r,
                ..Default::default()
            }
            .valid()
        );
        assert!(
            !SwitchModel {
                off_resistance: r,
                ..Default::default()
            }
            .valid()
        );
    }
    assert!(
        !SwitchModel {
            threshold: f64::MAX,
            hysteresis: f64::MAX,
            ..Default::default()
        }
        .valid()
    );
}

#[test]
fn feedback_chatter_is_refused_and_a_cross_coupled_latch_settles() -> Result<(), Error> {
    let pull = |node| part(Across(node, "0"), 0.5, 0., false);
    let chatter = Circuit::new([
        ("V", "in", "0", Voltage(1.)),
        ("R", "in", "x", Resistor(1000.)),
        ("S", "x", "0", pull("x")),
    ])?;
    assert_eq!(chatter.op(), Err(Error::NoConvergence("S".into())));
    let mut devices = [
        ("V", "in", "0", Voltage(1.)),
        ("Ra", "in", "a", Resistor(1000.)),
        ("Rb", "in", "b", Resistor(1000.)),
        ("Sa", "a", "0", pull("b")),
        ("Sb", "b", "0", pull("a")),
    ];
    for _ in 0..2 {
        let point = Circuit::new(devices)?.op()?;
        assert!(point.switches().is_on("Sa")?);
        assert!(!point.switches().is_on("Sb")?);
        assert!((point.voltage("a")? - 1. / 1001.).abs() < 1e-12);
        assert!((point.voltage("b")? - 1000. / 1001.).abs() < 1e-12);
        devices.reverse();
    }
    Ok(())
}

#[test]
fn independent_sweeps_hold_their_own_memory_at_both_thresholds() -> Result<(), Error> {
    use tiara_spice::Sweep;
    for (control, source) in [(Across("c", "0"), "VC"), (Sense("VS"), "I")] {
        let circuit = load(&part(control, 2.5, 0.5, false))?;
        let mut rising = circuit.dc(source, Sweep::linear(1., 4., 0.5)?)?;
        let mut falling = circuit.dc(source, Sweep::linear(4., 1., -0.5)?)?;
        for _ in 0..7 {
            let (up, p) = rising.next().unwrap()?;
            check(&p, up > 3.)?;
            let (down, p) = falling.next().unwrap()?;
            check(&p, down >= 2.)?;
        }
        check(&circuit.op()?, false)?;
    }
    Ok(())
}

#[test]
fn ac_uses_the_settled_bias_even_with_a_large_control_phasor() -> Result<(), Error> {
    use tiara_spice::Complex64 as C;
    for (control, source, threshold, on) in [
        (Across("c", "ref"), "VC", 1., true),
        (Sense("VS"), "I", 1., false),
    ] {
        let circuit = load(&part(control, threshold, 0., !on))?;
        let drive = C::new(-2., 3.);
        let p = circuit.ac(1e6, &[(source, C::from(1e6)), ("V", drive)])?;
        assert_eq!(p.switches().is_on("S")?, on);
        let resistance = if on { 1. } else { 1e6 };
        assert!((p.current("S")? - drive / (999. + resistance)).norm() < 1e-14);
        assert!(circuit.ac(1., &[(source, C::I)])?.current("S")?.norm() < 1e-14);
    }
    Ok(())
}

#[test]
fn failed_trial_never_commits_a_crossing_or_changes_reactive_history() -> Result<(), Error> {
    use tiara_spice::Integration;
    let circuit = Circuit::new([
        ("V", "in", "0", Voltage(1.)),
        ("R", "in", "x", Resistor(1000.)),
        ("S", "x", "0", part(Across("x", "ref"), 0.5, 0., false)),
        ("ref", "ref", "0", Voltage(2.)),
        ("VC", "c", "0", Voltage(0.)),
        ("T", "in", "out", part(Across("c", "0"), 2.5, 0.5, false)),
        ("C", "out", "0", Element::Capacitor(1e-6)),
        ("RL", "out", "0", Resistor(999.)),
    ])?;
    for method in [
        Integration::BackwardEuler,
        Integration::Trapezoidal,
        Integration::Gear(3),
    ] {
        let mut run = circuit.transient(method)?;
        run.step(1e-6, &[])?;
        let mut untouched = run.clone();
        assert!(matches!(
            run.step(3e-6, &[("VC", 4.), ("ref", 0.)]),
            Err(Error::NoConvergence(_))
        ));
        let retry = run.step(2e-6, &[("VC", 2.5)])?;
        assert_eq!(retry, untouched.step(2e-6, &[("VC", 2.5)])?);
        assert!(!retry.switches().is_on("T")?);
        let on = run.step(3e-6, &[("VC", 4.)])?;
        let before = retry.voltage("out")?;
        // RON = 1 ohm, C/dt = 1 siemens and the load draws Vout/999.
        assert!((on.voltage("out")? - (1. + before) / (2. + 1. / 999.)).abs() < 1e-12);
        run.restart();
        let held = run.step(4e-6, &[("VC", 2.5)])?;
        assert!(held.switches().is_on("T")?);
        let off = run.step(5e-6, &[("VC", 0.)])?;
        assert!(!off.switches().is_on("T")?);
        assert!(!circuit.op()?.switches().is_on("T")?);
    }
    Ok(())
}

#[test]
fn restored_history_uses_names_and_dc_isolation() -> Result<(), Error> {
    let switch = part(Across("c", "0"), 2.5, 0.5, false);
    let original = load(&switch)?;
    let on = original.op_with(&[("VC", 4.)])?;
    check(&original.op_with_switches(&[], on.switches())?, true)?;
    check(&original.op()?, false)?;
    let mut rebuilt = load(&switch)?;
    rebuilt.restore_switches(on.switches())?;
    check(&rebuilt.op()?, true)?;
    let other = Circuit::new([("V", "in", "0", Voltage(2.))])?;
    assert!(rebuilt.restore_switches(other.op()?.switches()).is_err());
    check(&rebuilt.op()?, true)?;
    Ok(())
}
