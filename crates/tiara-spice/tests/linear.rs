use tiara_spice::{Circuit, Complex64 as C, Element::*, Error, Sweep};

fn close(value: f64, want: f64) {
    assert!(
        (value - want).abs() <= 1e-11 * want.abs().max(1.0),
        "got {value}, wanted {want}"
    );
}

#[test]
fn transformer_reflects_the_load_with_either_winding_polarity() -> Result<(), Error> {
    for ratio in [2., -2.] {
        // The secondary has its own return. A 400 Ω load reflects as 100 Ω.
        let circuit = Circuit::new([
            ("I", "0", "p", Current(0.01)),
            ("V", "ref", "0", Voltage(5.)),
            ("X", "s", "ref", Transformer("p", "0", ratio)),
            ("R", "s", "ref", Resistor(400.)),
        ])?;
        let op = circuit.op()?;
        close(op.voltage("p")?, 1.);
        close(op.voltage("s")?, 5. + ratio);
        close(op.current("X")?, -ratio / 400.);
        close(op.current("V")?, 0.);
        let ac = circuit.ac(1e6, &[("I", C::new(0., 0.01))])?;
        close(ac.voltage("p")?.im, 1.);
        close(ac.voltage("s")?.im, ratio);
        close(ac.current("X")?.im, -ratio / 400.);
    }
    for invalid in [0., f64::INFINITY, f64::NAN] {
        assert!(matches!(
            Circuit::new([("X", "s", "0", Transformer("p", "0", invalid))]),
            Err(Error::InvalidValue(_))
        ));
    }
    Ok(())
}

#[test]
fn dc_inductor_shorts_and_capacitor_opens() -> Result<(), Error> {
    let circuit = Circuit::new([
        ("V1", "in", "0", Voltage(12.0)),
        ("L1", "in", "a", Inductor(1e-3)),
        ("R1", "a", "b", Resistor(300.0)),
        ("R2", "b", "0", Resistor(900.0)),
        ("C1", "b", "0", Capacitor(1e-6)),
    ])?;
    let op = circuit.op()?;
    close(op.voltage("0")?, 0.0);
    close(op.voltage("a")?, 12.0);
    close(op.voltage("b")?, 9.0);
    close(op.current("C1")?, 0.0);
    close(op.current("L1")?, 12.0 / 1200.0);
    assert!(op.voltage("missing").is_err());
    assert!(op.current("b").is_err());
    assert!(circuit.dc("R1", Sweep::linear(0.0, 1.0, 1.0)?).is_err());
    Ok(())
}

#[test]
fn descending_current_sweep_respects_direction_and_keeps_bias() -> Result<(), Error> {
    let circuit = Circuit::new([
        ("I", "0", "out", Current(0.125)),
        ("R", "out", "0", Resistor(1000.0)),
    ])?;
    let mut count = 0;
    for sample in circuit.dc("I", Sweep::linear(1.0, -1.0, -0.25)?)? {
        let (input, p) = sample?;
        close(p.current("R")?, input);
        close(p.voltage("out")?, input * 1000.0);
        count += 1;
    }
    assert_eq!(count, 9);
    close(circuit.op()?.voltage("out")?, 125.0);
    Ok(())
}

#[test]
fn current_excitation_superimposes_on_voltage_excitation_without_dc_leakage() -> Result<(), Error> {
    let circuit = Circuit::new([
        ("V", "in", "0", Voltage(5.0)),
        ("R", "in", "out", Resistor(50.0)),
        ("I", "0", "out", Current(1.0)),
    ])?;
    let ac = circuit.ac(1e3, &[("V", C::ONE), ("I", C::new(0.0, 0.02))])?;
    close((ac.voltage("out")? - C::new(1.0, 1.0)).norm(), 0.0);
    close(circuit.ac(1e3, &[])?.voltage("out")?.norm(), 0.0);
    assert!(circuit.ac(-1.0, &[]).is_err());
    assert!(circuit.ac(1.0, &[("I", C::ONE), ("I", C::ONE)]).is_err());
    assert!(circuit.ac(1.0, &[("R", C::ONE)]).is_err());
    Ok(())
}

#[test]
fn self_sensed_current_sources_provide_a_return_path() -> Result<(), Error> {
    for law in [Vccs("die", "pin", 0.02), Vccs("pin", "die", -0.02)] {
        let c = Circuit::new([
            ("V", "pin", "0", Voltage(1.)),
            ("G", "die", "pin", law),
            ("I", "0", "die", Current(0.01)),
        ])?;
        close(c.op()?.voltage("die")?, 1. + 0.01 / 0.02);
        let ac = c.ac(1e6, &[("I", C::new(0., 0.01))])?;
        close(ac.voltage("die")?.im, 0.01 / 0.02);
    }
    for law in [Vccs("die", "pin", 0.), Vccs("pin", "0", 0.02)] {
        let c = Circuit::new([("V", "pin", "0", Voltage(1.)), ("G", "die", "pin", law)])?;
        assert_eq!(c.op(), Err(Error::Singular("die".into())));
    }
    Ok(())
}

#[test]
fn invalid_topology_and_parameters_are_diagnosed() -> Result<(), Error> {
    assert!(matches!(
        Circuit::new([("R", "a", "b", Resistor(1.0))]),
        Err(Error::MissingGround)
    ));
    assert!(matches!(
        Circuit::new([
            ("R", "a", "0", Resistor(1.0)),
            ("R", "b", "0", Resistor(1.0))
        ]),
        Err(Error::Duplicate(_))
    ));
    assert!(matches!(
        Circuit::new([("F", "a", "0", Cccs("unknown", 1.0))]),
        Err(Error::InvalidControl(_))
    ));
    assert!(Circuit::new([("I", "a", "0", Current(f64::NAN))]).is_err());
    assert!(Circuit::new([("V", " ", "0", Voltage(1.0))]).is_err());
    assert!(Circuit::new([("R", "a", "0", Resistor(-1.0))]).is_err());
    let conflict = Circuit::new([
        ("V1", "a", "0", Voltage(1.0)),
        ("V2", "a", "0", Voltage(2.0)),
    ])?;
    assert!(matches!(conflict.op(), Err(Error::Singular(_))));
    let floating = Circuit::new([
        ("I", "a", "0", Current(0.1)),
        ("C", "a", "0", Capacitor(1e-6)),
    ])?;
    assert!(matches!(floating.op(), Err(Error::Singular(_))));
    Ok(())
}

#[test]
fn floating_islands_and_voltage_loops_are_rejected_before_factorization() -> Result<(), Error> {
    let island = Circuit::new([
        ("V", "in", "0", Voltage(1.0)),
        ("I", "in", "a", Current(0.01)),
        ("Ra", "a", "b", Resistor(17.0)),
        ("Rb", "b", "c", Resistor(31.0)),
        ("Rc", "c", "a", Resistor(19.0)),
        ("C", "b", "0", Capacitor(1e-6)),
    ])?;
    assert_eq!(island.op(), Err(Error::Singular("a".into())));
    assert!(island.ac(1e3, &[("I", C::ONE)]).is_err());
    let looped = Circuit::new([
        ("V", "in", "0", Voltage(1.0)),
        ("L", "in", "b", Inductor(1e-3)),
        ("V2", "b", "0", Voltage(1.0)),
    ])?;
    assert_eq!(looped.op(), Err(Error::Singular("V2".into())));
    let mut sim = looped.transient_with_ic(tiara_spice::Integration::BackwardEuler, &[])?;
    close(sim.step(1e-6, &[])?.current("L")?, 0.0);
    Ok(())
}

#[test]
fn zero_resistance_uses_the_spicesharp_minimum() -> Result<(), Error> {
    let c = Circuit::new([
        ("I", "0", "a", Current(1.0)),
        ("R", "a", "0", Resistor(0.0)),
    ])?;
    close(c.op()?.voltage("a")? / 1e-12, 1.0);
    Ok(())
}

#[test]
fn sweep_limits_directions_and_partial_intervals() -> Result<(), Error> {
    let linear = Sweep::linear(0.0, 1.0, 0.3)?;
    assert_eq!(linear.len(), 4);
    for (sample, expected) in linear.zip([0.0, 0.3, 0.6, 0.9]) {
        close(sample, expected);
    }
    assert_eq!(Sweep::linear(4.0, 4.0, 1.0)?.len(), 1);
    for sign in [1.0, -1.0] {
        let decades = Sweep::decade(sign * 100.0, sign * 0.1, 1)?;
        assert_eq!(decades.len(), 4);
        for (sample, expected) in decades.zip([100.0, 10.0, 1.0, 0.1]) {
            close(sample, sign * expected);
        }
        let octaves = Sweep::octave(sign * 0.1, sign * 102.4, 1)?;
        assert_eq!(octaves.len(), 11);
        for (k, v) in (0..=10).zip(octaves) {
            close(v, sign * 0.1 * 2_f64.powi(k));
        }
    }
    assert!(Sweep::linear(0.0, 5.0, -0.1).is_err());
    assert!(Sweep::linear(0.0, 5.0, 0.0).is_err());
    assert!(Sweep::decade(-1.0, 1.0, 5).is_err());
    assert!(Sweep::octave(0.0, 1.0, 5).is_err());
    assert!(Sweep::decade(1.0, 10.0, 0).is_err());
    Ok(())
}

#[test]
fn simultaneous_dc_overrides_are_validated_and_do_not_leak() -> Result<(), Error> {
    let circuit = Circuit::new([
        ("Vrail", "in", "0", Voltage(3.)),
        ("R", "in", "out", Resistor(1000.)),
        ("Iload", "out", "0", Current(1e-3)),
    ])?;
    let point = circuit.op_with(&[("Iload", -1e-3), ("Vrail", 5.)])?;
    close(point.voltage("out")?, 6.);
    close(point.current("Vrail")?, 1e-3);
    close(circuit.op_with(&[("Vrail", 0.)])?.voltage("out")?, -1.);
    for invalid in [
        vec![("R", 1.)],
        vec![("absent", 1.)],
        vec![("Iload", f64::NAN)],
        vec![("Vrail", 2.), ("Vrail", 3.)],
    ] {
        assert!(circuit.op_with(&invalid).is_err());
    }
    close(circuit.op()?.voltage("out")?, 2.);
    Ok(())
}
