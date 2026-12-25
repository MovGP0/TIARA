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
