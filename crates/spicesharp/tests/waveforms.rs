use spicesharp::{
    Circuit,
    Element::{Resistor, Voltage},
    Error, Integration, Waveform,
};

fn close(value: f64, want: f64) {
    assert!((value - want).abs() < 1e-12, "got {value}, wanted {want}");
}

#[test]
fn pulse_crosses_each_boundary_and_restarts_at_the_next_period() -> Result<(), Error> {
    let wave = Waveform::pulse(1.0, 5.0, 1.0, 2.0, 1.0, 3.0, 8.0)?;
    let mut time = 0.0;
    for (next, level) in [
        (1.0, 1.0),
        (3.0, 5.0),
        (6.0, 5.0),
        (7.0, 1.0),
        (9.0, 1.0),
        (11.0, 5.0),
    ] {
        assert_eq!(wave.next_breakpoint(time), Some(next));
        close(wave.at(next)?, level);
        time = next;
    }
    close(wave.at(2.0)?, 3.0);
    close(wave.at(6.5)?, 3.0);
    let single = Waveform::pulse(0.0, 5.0, 1.0, 0.0, 0.0, 1.0, f64::INFINITY)?;
    close(single.at(1.0)?, 0.0);
    close(single.at(1.5)?, 5.0);
    close(single.at(2.0)?, 0.0);
    assert_eq!(single.next_breakpoint(2.0), None);
    Ok(())
}

#[test]
fn pwl_handles_negative_times_backward_seeks_and_endpoints() -> Result<(), Error> {
    let line = Waveform::pwl([(-1.0, 0.0), (1.0, 2.0), (2.0, -2.0)])?;
    for (time, value) in [(3.0, -2.0), (1.5, 0.0), (0.0, 1.0), (-2.0, 0.0), (1.0, 2.0)] {
        close(line.at(time)?, value);
    }
    assert_eq!(line.next_breakpoint(1.0), Some(2.0));
    assert_eq!(line.next_breakpoint(2.0), None);
    close(Waveform::pwl([(0.0, 7.0)])?.at(1.0)?, 7.0);
    Ok(())
}

#[test]
fn time_drives_reach_the_simulation_with_phase_and_damping() -> Result<(), Error> {
    let circuit = Circuit::new([
        ("V", "in", "0", Voltage(0.0)),
        ("R", "in", "0", Resistor(1000.0)),
    ])?;
    let mut run = circuit.transient(Integration::Trapezoidal)?;
    let sine = Waveform::sine(1.0, 3.0, 1.0, 0.5, 2.0, 90.0)?;
    let start = run.step_waveforms(0.5, &[("V", &sine)])?;
    close(start.voltage("in")?, 1.0);
    let peak = run.step_waveforms(1.5, &[("V", &sine)])?;
    close(
        peak.current("R")?,
        (3.0_f64.mul_add((-2.0_f64).exp(), 1.0)) / 1000.0,
    );
    close(
        Waveform::am(2.0, 0.5, 1.0, 1.0, 0.25, 0.0, 0.0)?.at(0.5)?,
        3.0,
    );
    close(
        Waveform::sffm(2.0, 3.0, 0.0, std::f64::consts::FRAC_PI_2, 1.0, 0.0, 0.0)?.at(0.25)?,
        5.0,
    );
    Ok(())
}

#[test]
fn invalid_waveforms_do_not_silently_change_the_signal() {
    assert!(Waveform::sine(0.0, 1.0, -1.0, 0.0, 0.0, 0.0).is_err());
    assert!(Waveform::am(0.0, 1.0, 1.0, -1.0, 0.0, 0.0, 0.0).is_err());
    assert!(Waveform::sffm(0.0, 1.0, 1.0, 0.0, -1.0, 0.0, 0.0).is_err());
    assert!(Waveform::pulse(0.0, 1.0, 0.0, 1.0, 1.0, 1.0, 2.0).is_err());
    assert!(Waveform::pulse(0.0, 1.0, 0.0, -1.0, 1.0, 1.0, 4.0).is_err());
    assert!(Waveform::pwl([]).is_err());
    assert!(Waveform::pwl([(0.0, 0.0), (0.0, 1.0)]).is_err());
    assert!(Waveform::pwl([(0.0, f64::NAN)]).is_err());
}
