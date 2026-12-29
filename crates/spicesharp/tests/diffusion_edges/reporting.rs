//! Check the public, caller-managed companion against the independent
//! eigenfunction expansion, with report times unrelated to integration steps.
use super::{Capacitor, Circuit, DistributedLine, Error, Voltage, rc, sharing_modes};

fn current_error(rate: u32, shift: Option<f64>) -> Result<f64, Error> {
    const C: f64 = 0.5;
    let build = |storage| {
        Circuit::new([
            ("U", "in", "0", Voltage(1.)),
            ("C", "in", "a", storage),
            ("cab", "a", "0", DistributedLine(["b", "0"], rc(1., 1., 1.))),
        ])
    };
    let mut history = build(Capacitor(C))?
        .dispersive_history(None)?
        .ok_or(Error::NonFinite)?;
    history.launch(build(Voltage(0.))?, &[])?;
    let modes = sharing_modes(C);
    let ceiling = f64::from(rate).recip();
    let mut charge = 0.;
    let mut previous = 0.;
    let mut peak = 0_f64;
    let mut steps = 0;
    for j in 1..=2048 {
        let index = f64::from(j);
        let report = if j == 2048 {
            4.
        } else {
            shift.map_or(index, |phase| {
                0.25_f64.mul_add((index + phase).sin(), index)
            }) / 512.
        };
        let current = loop {
            let (time, corner, jump) = history.startup_boundary(report, ceiling)?;
            assert!(!corner && !jump);
            assert!(time > history.time() && time <= report && steps < 20_000);
            let slope = if steps == 0 { 1. } else { 2. } / (time - history.time());
            let offset = (-slope).mul_add(charge, -previous);
            let point = build(Capacitor(C))?
                .with_dispersive_inputs(&history, time)?
                .transient_point(slope, &[("C", offset)])?;
            previous = point.current("C")?;
            charge = C * (1. - point.voltage("a")?);
            history.accept(&point, false)?;
            steps += 1;
            if history.time() >= report {
                break point.line_currents("cab")?[0];
            }
        };
        assert_eq!(history.time().to_bits(), report.to_bits());
        // I = d[C(1 - V_near)]/dt. Differentiate each decaying mode.
        let expected = modes
            .iter()
            .map(|&(pole, near, _)| C * pole * near * (-pole * report).exp())
            .sum::<f64>();
        peak = peak.max((current - expected).abs());
    }
    Ok(peak)
}

#[test]
fn caller_reports_refine_instantaneous_line_current() -> Result<(), Error> {
    for shift in [None, Some(0.), Some(1.), Some(2.), Some(3.)] {
        let coarse = current_error(512, shift)?;
        let fine = current_error(1024, shift)?;
        assert!(
            coarse < 8e-5 && fine < 6e-5 && fine < coarse,
            "shift={shift:?}, coarse={coarse:e} fine={fine:e}"
        );
    }
    Ok(())
}
