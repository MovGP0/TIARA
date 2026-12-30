//! Gear trial counts and analytical solutions (TIARA-klgf.18.10).
use super::{
    Circuit, Error, Table, TransientInitialState, TransientOutput, TransientRule, run_counted,
};
use crate::spice_netlist::Netlist;
use std::f64::consts::TAU;

fn circuit(lines: &[&str]) -> Result<Circuit, Error> {
    Circuit::read(&Netlist {
        lines: lines.iter().map(|line| (*line).to_owned()).collect(),
        ..Netlist::default()
    })
}

fn peak_error(table: &Table, stop: f64, expected: impl Fn(f64) -> f64) -> f64 {
    let times = table.column("time").unwrap();
    let voltage = table.column("V(x)").unwrap();
    assert_eq!(times[0].to_bits(), 0_f64.to_bits());
    assert_eq!(times.last().unwrap().to_bits(), stop.to_bits());
    assert!(times.windows(2).all(|pair| pair[0] < pair[1]));
    times
        .iter()
        .zip(voltage)
        .map(|(&time, value)| {
            assert!(value.is_finite());
            (value - expected(time)).abs()
        })
        .fold(0., f64::max)
}

fn linear_step(
    branch: &str,
    stop: f64,
    response: impl Fn(f64) -> f64,
    bounds: [f64; 2],
    max_steps: u32,
    max_rejected: u32,
) -> Result<(), Error> {
    let circuit = circuit(&["V1 in 0 1", branch, "C1 x 0 1u"])?;
    let grid = TransientOutput::AcceptedSteps { start: 0., stop };
    for order in 2..=6 {
        let (table, steps) = run_counted(
            &circuit,
            TransientInitialState::Zero,
            TransientRule::Gear(order),
            &grid,
            stop,
            &mut Vec::new(),
        )?;
        let error = peak_error(&table, stop, &response);
        // No edges or nested steps in these linear circuits. One full
        // solve and two half solves per trial, two rows per acceptance.
        let halves = u32::try_from(table.rows.len() - 1).unwrap();
        assert_eq!(halves % 2, 0);
        assert_eq!(steps % 3, 0);
        let rejected = steps / 3 - halves / 2;
        eprintln!("{branch} Gear {order}: {steps} steps, {rejected} rejected, {error:e} V peak");
        assert!(
            error < bounds[usize::from(order > 2)],
            "Gear {order}: {error:e} V"
        );
        assert!(
            rejected <= max_rejected && steps <= max_steps,
            "Gear {order}: {rejected} rejected, {steps} steps"
        );
    }
    Ok(())
}

#[test]
fn gear_resolves_two_rc_time_constants() -> Result<(), Error> {
    let tau = 1e3 * 1e-6;
    linear_step(
        "R1 in x 1k",
        2. * tau,
        |t| -(-t / tau).exp_m1(),
        [3.1e-7, 3.1e-9],
        3600,
        260,
    )
}

#[test]
fn gear_resolves_one_lossless_lc_period() -> Result<(), Error> {
    let time_scale = (1e-3_f64 * 1e-6).sqrt();
    linear_step(
        "L1 in x 1m",
        TAU * time_scale,
        |t| 1. - (t / time_scale).cos(),
        [3.4e-6, 2.5e-8],
        16_500,
        1100,
    )
}

const STOP: f64 = 2e-3;

const REPORT: f64 = 2e-6;

fn trace(circuit: &Circuit, order: u8, fixed: bool) -> Result<Table, Error> {
    let interval = if fixed { REPORT } else { 0. };
    let timing = crate::transient_timing::TransientTiming::new(interval, 0., STOP, STOP).unwrap();
    let table = crate::dc_solver::timed_run(
        circuit,
        timing,
        interval,
        TransientInitialState::Zero,
        TransientRule::Gear(order),
    )?;
    if fixed {
        let times = table.column("time").unwrap();
        assert_eq!(times.len(), 1001);
        for (index, time) in (0_u32..).zip(times) {
            assert!(f64::from(index).mul_add(-REPORT, time).abs() < 1e-18);
        }
    }
    Ok(table)
}

#[test]
fn gear_resolves_reverse_junction_charge_on_both_grids() -> Result<(), Error> {
    let mut device = circuit(&["V1 in 0 -1", "R1 in x 1k", "D1 x 0 pn"])?;
    let model = tiara_spice::DiodeModel {
        capacitance: 1e-6,
        potential: 1.,
        grading: 0.5,
        saturation_current: 1e-20,
        junction_shunt: 0.,
        ..tiara_spice::DiodeModel::default()
    };
    device.diode_models.insert(2, ("D1".into(), model));
    // With negligible leakage, u = sqrt(1-v) satisfies
    // 2 R C0 du/dt = 2-u², u(0)=1. Solve for v at every output.
    let voltage = |t: f64| {
        let root = 2_f64.sqrt();
        let z = (root - 1.) / (root + 1.) * (-root * t / 1e-3).exp();
        let u = root * (1. - z) / (1. + z);
        u.mul_add(-u, 1.)
    };
    for configured in [false, true] {
        if configured {
            device.error_control.charge = Some(1e-14);
            device.error_control.truncation = Some(7.);
        }
        for order in [2, 6] {
            for fixed in [false, true] {
                let table = trace(&device, order, fixed)?;
                if fixed && !configured {
                    // Verify the actual first Euler step by charge balance.
                    let first = table.column("V(x)").unwrap()[1];
                    let charge = 2e-6 * (1. - (1. - first).sqrt());
                    let current = (-1. - first) / 1e3;
                    assert!(current.mul_add(REPORT, -charge).abs() < 1e-16);
                }
                let error = peak_error(&table, STOP, voltage);
                let bound = match (order, fixed) {
                    // Without controls a fixed report is a full integration
                    // step. The first step uses Euler, with O((h/RC)^2)
                    // voltage error on this unit step.
                    (_, true) if !configured => (REPORT / 1e-3).powi(2),
                    (2, _) => 5e-7,
                    (_, true) => 1e-9,
                    (_, false) => 5e-9,
                };
                eprintln!(
                    "Junction Gear {order} configured {configured} fixed {fixed}: {error:e} V peak"
                );
                assert!(error < bound, "Gear {order}, fixed {fixed}: {error:e}");
                assert!(
                    table
                        .column("V(x)")
                        .unwrap()
                        .windows(2)
                        .all(|p| p[0] >= p[1])
                );
            }
        }
    }
    Ok(())
}

#[test]
fn gear_restarts_after_pulse_and_switch_edges_between_reports() -> Result<(), Error> {
    let mut driven = circuit(&[
        "V1 in 0 PULSE(0 1 257u 0 0 509u 2m)",
        "R1 in x 1k",
        "C1 x 0 1u",
    ])?;
    let mut switched = circuit(&[
        "V1 in 0 1",
        "Vg g 0 PULSE(0 1 257u 0 0 509u 2m)",
        "C1 x 0 1u",
    ])?;
    driven.error_control.truncation = Some(7.);
    switched.error_control.truncation = Some(7.);
    let model = tiara_spice::SwitchModel {
        threshold: 0.5,
        on_resistance: 1e3,
        off_resistance: 2e3,
        ..tiara_spice::SwitchModel::default()
    };
    switched.switches.push(crate::dc_solver::BoundSwitch::new(
        &["S1", "in", "x", "g", "0"].map(String::from),
        None,
        model,
        false,
    ));
    for order in [2, 6] {
        for fixed in [false, true] {
            let pulse = trace(&driven, order, fixed)?;
            let switch = trace(&switched, order, fixed)?;
            let on = |t: f64| (t - 257e-6).clamp(0., 509e-6);
            let pulse_error = peak_error(&pulse, STOP, |t| {
                -(-on(t) / 1e-3).exp_m1() * (-(t - 766e-6).max(0.) / 1e-3).exp()
            });
            // The supply stays high. The RC time constant is 2 ms
            // except for the on interval, when it drops to 1 ms.
            let switch_error = peak_error(&switch, STOP, |t| -(-(t + on(t)) / 2e-3).exp_m1());
            eprintln!("Gear {order} fixed {fixed}: pulse {pulse_error:e}, switch {switch_error:e}");
            assert!(pulse_error < 5e-7 && switch_error < 1.5e-6);
            if !fixed {
                for table in [&pulse, &switch] {
                    let times = table.column("time").unwrap();
                    for edge in [257e-6, 766e-6] {
                        assert!(times.iter().any(|t| (t - edge).abs() < 1e-18));
                    }
                }
            }
        }
    }
    Ok(())
}
