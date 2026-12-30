use tiara_spice::{
    Action, Analysis, Circuit, Complex64, Control, DcOverride, Element::*, Error, EventKind,
    Integration, Sampler, Simulation, SimulationStatus, Sweep, TimeSweep, TransientAccuracy,
    Waveform, mask,
};

fn divider() -> Result<Circuit<'static>, Error> {
    Circuit::new([
        ("V", "in", "0", Voltage(4.)),
        ("R", "in", "out", Resistor(1e3)),
        ("L", "out", "0", Resistor(1e3)),
    ])
}

#[test]
fn repeat_varies_one_bias_and_rerun_skips_only_setup_and_validation() -> Result<(), Error> {
    let c = divider()?;
    let mut op = Simulation::new(&c, Analysis::OperatingPoint);
    assert!(op.rerun(0, |_| Ok(Control::Continue)).is_err());
    let mut flags = vec![];
    let mut phases = vec![];
    op.run(u32::MAX, |event| {
        assert_eq!(event.run, 0);
        phases.push(event.status());
        flags.push(event.kind.flag());
        match event.kind {
            EventKind::Action(Action::BeforeExecute) if event.pass == 0 => {
                return Ok(Control::Bias(vec![DcOverride::Resistance("R", 3e3)]));
            }
            EventKind::OperatingPoint(p) => {
                let r = if event.pass == 0 { 3e3 } else { 1e3 };
                assert!((p.voltage("out")? - 4. * 1e3 / (r + 1e3)).abs() < 1e-12);
            }
            EventKind::Action(Action::AfterExecute) if event.pass == 0 => {
                return Ok(Control::Repeat);
            }
            _ => {}
        }
        Ok(Control::Continue)
    })?;
    let setup = [0x10000, 0x20000, 0x40000, 0x80000];
    let execute = [0x0010_0000, 0x0100_0000, 0x0200_0000, 1, 0x0020_0000];
    let teardown = [0x0040_0000, 0x0080_0000];
    phases.dedup();
    assert_eq!(
        phases,
        [
            SimulationStatus::Idle,
            SimulationStatus::Setup,
            SimulationStatus::Validation,
            SimulationStatus::Running,
            SimulationStatus::Idle,
        ]
    );
    assert!(
        flags.into_iter().eq(setup
            .into_iter()
            .chain(execute)
            .chain(execute)
            .chain(teardown)
            .map(Some))
    );
    let mut actions = vec![];
    op.rerun(mask::ACTIONS, |event| {
        assert_eq!((event.run, event.pass), (1, 0));
        actions.push(event.kind.flag());
        Ok(Control::Continue)
    })?;
    assert!(
        actions.into_iter().eq(execute
            .into_iter()
            .filter(|&bit| bit != 1)
            .chain(teardown)
            .map(Some))
    );
    Ok(())
}

#[test]
fn dc_ac_noise_masks_and_frequency_order_preserve_numeric_exports() -> Result<(), Error> {
    let c = divider()?;
    let sweep = Sweep::linear(1., 3., 1.)?;
    let mut dc = Simulation::new(
        &c,
        Analysis::Dc {
            source: "V",
            sweep: sweep.clone(),
        },
    );
    let mut values = vec![];
    dc.run(mask::SWEEP, |event| {
        if let EventKind::Sweep { value, point } = event.kind {
            assert!(value.mul_add(-0.5, point.voltage("out")?).abs() < 1e-12);
            values.push(value);
        }
        Ok(Control::Continue)
    })?;
    assert_eq!(values, [1., 2., 3.]);
    let drive = Complex64::new(0., 4.);
    let drives = [("V", drive)];
    let mut ac = Simulation::new(
        &c,
        Analysis::Ac {
            frequencies: sweep.clone(),
            drives: &drives,
        },
    );
    let mut frequencies = vec![];
    ac.run(mask::SMALL_SIGNAL, |event| {
        let EventKind::SmallSignal { hz, point } = event.kind else {
            return Err(Error::InvalidValue("masked export".into()));
        };
        frequencies.push(hz);
        assert!((point.voltage("out")? - drive * 0.5).norm() < 1e-12);
        Ok(Control::Continue)
    })?;
    assert_eq!(frequencies, values);
    let mut noise = Simulation::new(
        &c,
        Analysis::Noise {
            frequencies: sweep,
            input: "V",
            output: ["out", "0"],
        },
    );
    let mut flags = vec![];
    let mut previous = None;
    noise.run(mask::EXPORTS, |event| {
        flags.push(event.kind.flag());
        match event.kind {
            EventKind::SmallSignal { hz, point } => previous = Some((hz, point.voltage("out")?)),
            EventKind::Noise(p) => {
                assert_eq!(previous.take(), Some((p.frequency_hz, p.gain)));
                assert!(p.output_density > 0.);
            }
            _ => {}
        }
        Ok(Control::Continue)
    })?;
    assert_eq!(flags, [1, 2, 4, 2, 4, 2, 4].map(Some));
    let mut replay = vec![];
    noise.rerun(mask::NOISE, |event| {
        if let EventKind::Noise(p) = event.kind {
            replay.push(p.frequency_hz);
        }
        Ok(Control::Continue)
    })?;
    assert_eq!(replay, frequencies);
    Ok(())
}

#[test]
fn overlapping_samplers_coalesce_independently_and_rewind_each_execution() -> Result<(), Error> {
    let c = divider()?;
    let first = Sampler {
        times: &[-1., -0.01, 0., 0.01, 0.25, 0.25, 0.26, 0.5, 1., 2.],
        min_delta: 0.015_625,
    };
    let second = Sampler::new(&[0.125, 0.25, 0.375, 0.75]);
    let schedule = TimeSweep {
        start: 0.75,
        samplers: &[first, second, Sampler::new(&[])],
        ..TimeSweep::new(Integration::Trapezoidal, 1., 1.)
    };
    let mut sim = Simulation::new(&c, Analysis::Transient(schedule));
    let mut calls = vec![];
    sim.run(mask::TRANSIENT | Action::AfterExecute as u32, |event| {
        match event.kind {
            EventKind::Sample { sampler, time, .. } => calls.push((sampler, time)),
            EventKind::Transient { time, .. } => calls.push((2, time)),
            EventKind::Action(Action::AfterExecute) if event.pass == 0 => {
                return Ok(Control::Repeat);
            }
            _ => {}
        }
        Ok(Control::Continue)
    })?;
    let expected = [
        (0, 0.),
        (1, 0.125),
        (0, 0.25),
        (1, 0.25),
        (1, 0.375),
        (0, 0.5),
        (1, 0.75),
        (2, 0.75),
        (0, 1.),
        (2, 1.),
    ];
    assert!(calls.into_iter().eq(expected.into_iter().chain(expected)));
    let mut replay = vec![];
    sim.rerun(0, |event| {
        if let EventKind::Sample { sampler, time, .. } = event.kind {
            replay.push((sampler, time));
        }
        Ok(Control::Continue)
    })?;
    assert!(
        replay
            .into_iter()
            .eq(expected.into_iter().filter(|(index, _)| *index != 2))
    );
    Ok(())
}

#[test]
fn sampler_targets_split_a_large_step_and_measure_the_actual_solution() -> Result<(), Error> {
    let c = divider()?;
    let times: Vec<_> = (0..100).map(|k| f64::from(k) * 1e-3).collect();
    let wave = Waveform::sine(2., 1., 100., 0., 0., 0.)?;
    let schedule = TimeSweep {
        sources: &[("V", &wave)],
        samplers: &[Sampler::new(&times)],
        ..TimeSweep::new(Integration::Trapezoidal, 1., 1.)
    };
    let mut samples = vec![];
    Simulation::new(&c, Analysis::Transient(schedule)).run(0, |event| {
        if let EventKind::Sample { time, point, .. } = event.kind {
            let input = 2. + (std::f64::consts::TAU * 100. * time).sin();
            assert!(input.mul_add(-0.5, point.voltage("out")?).abs() < 1e-12);
            samples.push(time);
        }
        Ok(Control::Continue)
    })?;
    assert_eq!(samples, times);
    Ok(())
}

#[test]
fn adaptive_exports_only_accepted_half_steps_and_recovers_after_observer_error() -> Result<(), Error>
{
    let c = Circuit::new([
        ("V", "in", "0", Voltage(0.)),
        ("R", "in", "out", Resistor(1e3)),
        ("C", "out", "0", Capacitor(1e-6)),
    ])?;
    let wave = Waveform::pwl([(0., 1.), (1e-3, 2.)])?;
    let sources = [("V", &wave)];
    let accuracy = TransientAccuracy {
        relative: 1e-3,
        voltage: 1e-5,
        current: 1e-7,
    };
    let config = TimeSweep {
        sources: &sources,
        samplers: &[Sampler::new(&[0., 1e-3])],
        accuracy: Some(accuracy),
        ..TimeSweep::new(Integration::Trapezoidal, 1e-3, 1e-3)
    };
    let mut sim = Simulation::new(&c, Analysis::Transient(config));
    let error = sim.run(u32::MAX, |event| {
        if let EventKind::Transient { time, .. } = event.kind
            && time > 0.
        {
            return Err(Error::InvalidValue("observer cancelled".into()));
        }
        Ok(Control::Continue)
    });
    assert_eq!(error, Err(Error::InvalidValue("observer cancelled".into())));
    let mut samples = vec![];
    let mut times = vec![];
    sim.rerun(mask::EXPORTS, |event| {
        match event.kind {
            EventKind::Sample { time, point, .. } => samples.push((time, point.voltage("out")?)),
            EventKind::Transient { time, .. } => times.push(time),
            _ => {}
        }
        Ok(Control::Continue)
    })?;
    // The circuit starts at the waveform's 1 V bias. A unit ramp over one
    // time constant adds exp(-1) volts to the capacitor voltage.
    assert_eq!(samples.len(), 2);
    assert!((samples[0].1 - 1.).abs() < 1e-12);
    assert!((samples[1].1 - 1. - (-1_f64).exp()).abs() < 0.004);
    let nominal = Circuit::new([
        ("V", "in", "0", Voltage(1.)),
        ("R", "in", "out", Resistor(1e3)),
        ("C", "out", "0", Capacitor(1e-6)),
    ])?;
    let report = nominal.transient(config.method)?.advance_adaptive(
        config.stop,
        config.max_step,
        &sources,
        accuracy,
    )?;
    assert!(report.rejected_trials > 0);
    assert_eq!(times.len(), report.accepted_steps + 1);
    assert!(times.windows(2).all(|t| t[0] < t[1]));
    assert_eq!(times.last(), Some(&config.stop));
    Ok(())
}

#[test]
fn invalid_schedules_fail_before_execute_and_masks_cannot_hide_failures() -> Result<(), Error> {
    let c = divider()?;
    let base = TimeSweep::new(Integration::Trapezoidal, 1., 0.1);
    for config in [
        TimeSweep { start: 2., ..base },
        TimeSweep {
            stop: f64::NAN,
            ..base
        },
        TimeSweep {
            max_step: 0.,
            ..base
        },
        TimeSweep {
            samplers: &[Sampler::new(&[1., 0.])],
            ..base
        },
        TimeSweep {
            samplers: &[Sampler::new(&[f64::INFINITY])],
            ..base
        },
        TimeSweep {
            samplers: &[Sampler {
                times: &[0.],
                min_delta: 0.,
            }],
            ..base
        },
    ] {
        let mut sim = Simulation::new(&c, Analysis::Transient(config));
        let mut actions = vec![];
        assert!(
            sim.run(u32::MAX, |event| {
                actions.push(event.kind.flag());
                Ok(Control::Continue)
            })
            .is_err()
        );
        assert_eq!(actions, [0x10000, 0x20000, 0x40000].map(Some));
        assert!(sim.rerun(0, |_| Ok(Control::Continue)).is_err());
    }
    let mut dc = Simulation::new(
        &c,
        Analysis::Dc {
            source: "R",
            sweep: Sweep::linear(0., 1., 1.)?,
        },
    );
    assert_eq!(
        dc.run(0, |_| Ok(Control::Continue)),
        Err(Error::InvalidExcitation("R".into()))
    );
    let mut op = Simulation::new(&c, Analysis::OperatingPoint);
    assert!(
        op.run(Action::BeforeSetup as u32, |_| Ok(Control::Repeat))
            .is_err()
    );
    let mut passes = vec![];
    op.run(mask::EXPORTS, |event| {
        passes.push(event.pass);
        Ok(if event.pass == 0 {
            Control::Repeat
        } else {
            Control::Continue
        })
    })?;
    assert_eq!(passes, [0, 1]);
    Ok(())
}
