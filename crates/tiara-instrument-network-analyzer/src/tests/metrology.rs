use super::*;

fn segment(start_hz: f64, stop_hz: f64, points: u32) -> Segment {
    Segment {
        start_hz,
        stop_hz,
        points,
        enabled: true,
    }
}

#[test]
fn segmented_ports_skip_disabled_bands_and_never_report_a_gap() -> Result<(), String> {
    let mut device = analyzer(1, ["a", "b"], Parameter::S21)?;
    let network = deck(&["R1 a b 100", "C1 b 0 1u"]);
    device.sweep(&network)?;
    device.calibrate()?;
    let settings = Settings {
        segments: vec![
            segment(1e3, 3e3, 3),
            Segment {
                enabled: false,
                ..segment(4e3, 8e3, 1601)
            },
            segment(10e3, 11e3, 2),
        ],
        markers_hz: [8e3, 10_750.],
        logarithmic: false,
        ..device.settings()
    };
    device.configure(settings.clone())?;
    assert!(device.trace().is_none());
    device.sweep(&network)?;
    let trace = device.trace().ok_or("missing")?;
    assert!(!trace.calibrated && trace.markers[0].is_none());
    close(trace.markers[1].ok_or("marker")?.frequency_hz, 11e3);
    assert_eq!(trace.points.len(), 5);
    for (p, hz) in trace.points.iter().zip([1e3, 2e3, 3e3, 10e3, 11e3]) {
        close(p.frequency_hz, hz);
        close(
            p.aperture_hz.ok_or("span")?,
            if hz < 4e3 { 2e3 } else { 1e3 },
        );
    }
    let table = device.network_response(&network, NetworkMode::S, 2)?;
    assert_eq!(table.rows.len(), 5);
    for segments in [
        vec![segment(1., 2., 801), segment(3., 4., 801)],
        vec![segment(1., 2., 2), segment(2., 3., 3)],
        vec![Segment {
            enabled: false,
            ..segment(1., 3., 3)
        }],
        (0..33)
            .map(|i| segment(f64::from(i * 3 + 1), f64::from(i * 3 + 2), 2))
            .collect(),
    ] {
        assert!(
            device
                .configure(Settings {
                    segments,
                    ..settings.clone()
                })
                .is_err()
        );
    }
    assert!(device.trace().is_some());
    Ok(())
}

#[test]
fn delay_unwraps_constant_flight_on_nonuniform_grids_and_restarts_at_nulls() -> Result<(), String> {
    for logarithmic in [false, true] {
        let settings = Settings {
            start_hz: 1e6,
            stop_hz: 100e6,
            points: 601,
            logarithmic,
            ..Settings::default()
        };
        let flight = 30e-9;
        let mut points = settings
            .grid()?
            .hz
            .into_iter()
            .map(|hz| Point::new(hz, C::from_polar(1., -TAU * flight * hz), 0, &settings))
            .collect::<Result<Vec<_>, _>>()?;
        measure::derive(&mut points, 7);
        for p in &points {
            close(p.delay_seconds.ok_or("delay")? * 1e9, flight * 1e9);
            close(
                p.unwrapped_degrees.ok_or("phase")?,
                -360. * flight * p.frequency_hz,
            );
        }
        points[1] = Point::new(points[1].frequency_hz, C::ZERO, 0, &settings)?;
        measure::derive(&mut points, 7);
        assert!(points[0].delay_seconds.is_none() && points[1].unwrapped_degrees.is_none());
        close(
            points[2].delay_seconds.ok_or("after null")? * 1e9,
            flight * 1e9,
        );
    }
    Ok(())
}
use num_complex::Complex64 as C;

#[test]
fn measured_rc_group_delay_uses_the_actual_aperture() -> Result<(), String> {
    let mut d = analyzer(1, ["a", "b"], Parameter::S21)?;
    d.configure(Settings {
        aperture: 3,
        ..d.settings()
    })?;
    d.sweep(&deck(&["R1 a b 100", "C1 b 0 1u"]))?;
    let p = &d.trace().ok_or("rc")?.points;
    let tau = (150. * 50. / 200.) * 1e-6;
    let phi = |i: usize| (TAU * tau * p[i].frequency_hz).atan();
    let expected = (phi(5) - phi(3)) / (TAU * (p[5].frequency_hz - p[3].frequency_hz));
    close(p[4].delay_seconds.ok_or("delay")? * 1e9, expected * 1e9);
    Ok(())
}

#[test]
fn reflection_readouts_distinguish_singular_limits_and_complex_loads() -> Result<(), String> {
    for (high, load, expected) in [
        ("a", vec![], None),
        ("0", vec![], Some(C::ZERO)),
        ("a", vec!["R1 a 0 75"], Some(C::new(75., 0.))),
        ("a", vec!["R1 a 0 150"], Some(C::new(150., 0.))),
        (
            "a",
            vec!["C1 a 0 1u"],
            Some(C::new(0., -1. / (TAU * 1000. * 1e-6))),
        ),
    ] {
        let mut d = analyzer(1, [high, "b"], Parameter::S11)?;
        d.configure(Settings {
            reference_ohms: 75.,
            format: Format::Swr,
            ..d.settings()
        })?;
        d.sweep(&deck(&load))?;
        let m = d.trace().ok_or("trace")?.points[0]
            .matching
            .ok_or("no data")?;
        if let Some(z) = expected {
            let [resistance, reactance] = m.impedance.ok_or("Z")?;
            close(resistance, z.re);
            close(reactance, z.im);
            if z == C::ZERO {
                assert!(m.admittance.is_none());
            } else {
                let [g, b] = m.admittance.ok_or("Y")?;
                close(g, z.inv().re);
                close(b, z.inv().im);
            }
            if z.re > 0. {
                close(m.swr.ok_or("swr")?, z.re / 75.);
            } else {
                assert!(m.swr.is_none());
            }
        } else {
            assert!(m.impedance.is_none() && m.swr.is_none());
        }
        assert!(
            d.configure(Settings {
                parameter: Parameter::S21,
                ..d.settings()
            })
            .is_err()
        );
    }
    Ok(())
}

fn kit(d: &mut Analyzer, port: usize) -> Result<(), String> {
    for s in [Standard::Open, Standard::Short, Standard::Load] {
        d.collect(port, s)?;
    }
    Ok(())
}

#[test]
fn osl_and_solt_recover_both_directions_and_are_bound_to_the_setup() -> Result<(), String> {
    let mut d = analyzer(1, ["a", "b"], Parameter::S11)?;
    let rc = deck(&["R1 a b 100", "C1 b 0 1u"]);
    d.configure(Settings {
        fixture: true,
        ..d.settings()
    })?;
    d.sweep(&rc)?;
    let raw = d.trace().ok_or("raw")?.points[0].real;
    assert!(d.apply(Some(Correction::Osl1)).is_err());
    kit(&mut d, 0)?;
    d.apply(Some(Correction::Osl1))?;
    d.sweep(&rc)?;
    assert!((d.trace().ok_or("cal")?.points[0].real - raw).abs() > 1e-3);
    d.configure(Settings {
        parameter: Parameter::S22,
        ..d.settings()
    })?;
    assert!(d.calibration().active.is_none());
    kit(&mut d, 1)?;
    d.apply(Some(Correction::Osl2))?;
    d.sweep(&rc)?;
    let y = C::new(1. / 150., TAU * 1000. * 1e-6);
    close(
        d.trace().ok_or("cal")?.points[0].real,
        ((1. - 50. * y) / (1. + 50. * y)).re,
    );
    d.collect(0, Standard::Through)?;
    assert!(d.apply(Some(Correction::Solt)).is_err());
    d.collect(1, Standard::Through)?;
    d.apply(Some(Correction::Solt))?;
    for parameter in [
        Parameter::S11,
        Parameter::S21,
        Parameter::S12,
        Parameter::S22,
    ] {
        d.configure(Settings {
            parameter,
            ..d.settings()
        })?;
        d.sweep(&rc)?;
        for p in &d.trace().ok_or("dut")?.points {
            let yc = C::new(0., TAU * p.frequency_hz * 1e-6);
            let z = (yc + 1. / 50.).inv();
            let expected = match parameter {
                Parameter::S11 => (50. + z) / (150. + z),
                Parameter::S22 => {
                    let z = (yc + 1. / 150.).inv();
                    (z - 50.) / (z + 50.)
                }
                _ => 2. * z / (150. + z),
            };
            close(p.real, expected.re);
            close(p.imaginary, expected.im);
        }
    }
    d.calibrate()?;
    d.configure(Settings {
        format: Format::Polar,
        ..d.settings()
    })?;
    assert_eq!(d.calibration().active, Some(Correction::Solt));
    assert!(d.trace().ok_or("normalized")?.calibrated);
    for settings in [
        Settings {
            points: 17,
            ..d.settings()
        },
        Settings {
            reference_ohms: 75.,
            ..d.settings()
        },
    ] {
        let mut changed = d.clone();
        changed.configure(settings)?;
        assert!(
            changed.calibration().active.is_none() && changed.calibration().standards[0].is_empty()
        );
    }
    d.reconnect(analyzer(1, ["b", "a"], Parameter::S22)?.connections)?;
    assert!(d.calibration().active.is_none() && d.trace().is_none());
    Ok(())
}

#[test]
fn two_peaks_directional_search_fixed_and_tracking_are_independent() -> Result<(), String> {
    let mut device = analyzer(1, ["a", "b"], Parameter::S21)?;
    device.configure(Settings {
        markers_hz: [100., 400.],
        reference_marker: Some(0),
        ..device.settings()
    })?;
    let response = |device: &mut Analyzer, db: &[f64]| -> Result<(), String> {
        let mut points = Vec::new();
        for (i, &value) in (1..).zip(db) {
            points.push(Point::new(
                f64::from(i) * 100.,
                C::new(10_f64.powf(value / 20.), 0.),
                0,
                &device.settings,
            )?);
        }
        let mut trace = Trace {
            points,
            markers: [None; 2],
            calibrated: false,
        };
        trace.place(&device.markers, &mut device.settings.markers_hz);
        device.trace = Some(trace);
        Ok(())
    };
    response(&mut device, &[-50., -5., -20., -40., -10., -3., -10.])?;
    let search = Search {
        direction: Direction::Right,
        start_hz: 100.,
        stop_hz: 700.,
        target_db: None,
        slope: Slope::Either,
        tracking: false,
    };
    device.search(0, search)?;
    close(device.settings.markers_hz[0], 200.);
    device.fix_marker(0, true)?;
    device.search(
        1,
        Search {
            tracking: true,
            ..search
        },
    )?;
    close(device.settings.markers_hz[1], 600.);
    response(&mut device, &[-50., -10., -20., -40., -7., -13., -23.])?;
    let t = device.trace().ok_or("missing")?;
    close(t.markers[0].and_then(|p| p.db).ok_or("fixed")?, -5.);
    close(t.markers[1].ok_or("tracking")?.frequency_hz, 500.);
    device.search(
        1,
        Search {
            direction: Direction::Left,
            ..search
        },
    )?;
    close(device.settings.markers_hz[1], 200.);
    let target = Search {
        target_db: Some(-13.),
        slope: Slope::Falling,
        start_hz: 400.,
        ..search
    };
    device.search(1, target)?;
    close(device.settings.markers_hz[1], 600.);
    let saved = device.trace().cloned();
    assert!(
        device
            .search(
                1,
                Search {
                    target_db: Some(-2.),
                    ..target
                }
            )
            .is_err()
    );
    assert_eq!(device.trace(), saved.as_ref());
    let t = device.trace.as_mut().ok_or("missing")?;
    t.points[6].band = 1;
    assert!(
        device
            .search(
                1,
                Search {
                    target_db: Some(-22.),
                    ..target
                }
            )
            .is_err()
    );
    Ok(())
}

#[test]
fn extension_compensates_only_traversed_ports_and_is_reversible() -> Result<(), String> {
    let network = deck(&["R1 a b 100"]);
    let port = Extension {
        enabled: true,
        delay_seconds: 10e-9,
        loss_db: 3.,
    };
    for (parameter, trips) in [
        (Parameter::S11, 2.),
        (Parameter::S22, 0.),
        (Parameter::S21, 1.),
        (Parameter::S12, 1.),
    ] {
        let mut d = analyzer(1, ["a", "b"], parameter)?;
        d.sweep(&network)?;
        let original = d.trace().cloned().ok_or("no trace")?;
        d.extend_ports([port, Extension::default()])?;
        for p in &d.trace().ok_or("trace")?.points {
            let expected = C::from_polar(
                0.5 * 10_f64.powf(3. * trips / 20.),
                TAU * p.frequency_hz * 10e-9 * trips,
            );
            close(p.real, expected.re);
            close(p.imaginary, expected.im);
        }
        d.extend_ports([
            Extension {
                delay_seconds: -10e-9,
                loss_db: -3.,
                ..port
            },
            Extension::default(),
        ])?;
        close(
            d.trace().ok_or("trace")?.points[0].magnitude,
            0.5 * 10_f64.powf(-3. * trips / 20.),
        );
        d.extend_ports([Extension::default(); 2])?;
        assert_eq!(d.trace(), Some(&original));
    }
    Ok(())
}

#[test]
fn complex_memory_restores_data_and_refuses_a_zero_divisor() -> Result<(), String> {
    let mut device = analyzer(1, ["a", "b"], Parameter::S21)?;
    assert!(device.arithmetic(Math::Ratio).is_err());
    device.sweep(&deck(&["R1 a b 100"]))?;
    device.store_memory()?;
    // The highest frequency is 1 MHz. A quarter period gives j relative to memory.
    device.extend_ports([
        Extension {
            enabled: true,
            delay_seconds: 0.25e-6,
            loss_db: 0.,
        },
        Extension::default(),
    ])?;
    let original = device.trace().cloned();
    for (operation, expected) in [
        (Math::Sum, C::new(0.5, 0.5)),
        (Math::Difference, C::new(-0.5, 0.5)),
        (Math::Product, C::new(0., 0.25)),
        (Math::Ratio, C::I),
    ] {
        device.arithmetic(operation)?;
        let p = device.trace().and_then(|t| t.points.last()).ok_or("last")?;
        close(p.real, expected.re);
        close(p.imaginary, expected.im);
        assert!(device.calibrate().is_err());
    }
    device.arithmetic(Math::Off)?;
    assert_eq!(device.trace(), original.as_ref());
    device.sweep(&deck(&["R1 a 0 50", "R2 b 0 50"]))?;
    device.store_memory()?;
    device.sweep(&deck(&["R1 a b 50"]))?;
    let before = device.trace().cloned();
    assert!(device.arithmetic(Math::Ratio).is_err());
    assert_eq!(device.trace(), before.as_ref());
    device.configure(Settings {
        points: 17,
        ..device.settings()
    })?;
    assert!(device.processing().memory.is_none());
    Ok(())
}
