use crate::run_results::MAX_TABLE_CELLS;
use crate::simulator::Table;
use crate::spice_netlist::TransientInitialState;

use super::{
    Circuit, Error, TransientRule, transient_boundary, transient_columns, transient_row,
    transient_start, transient_step,
};

const ABSOLUTE_TOLERANCE: f64 = 1e-9;

pub(super) fn run(
    circuit: &Circuit,
    initial_state: TransientInitialState,
    rule: TransientRule,
    start: f64,
    stop: f64,
    max_step: f64,
) -> Result<Table, Error> {
    let (mut history, initial) = transient_start(circuit, initial_state, rule)?;
    let mut output = Table {
        columns: transient_columns(circuit),
        rows: Vec::new(),
    };
    if start == 0.0 {
        output
            .rows
            .push(transient_row(&output.columns, &initial, 0.0)?);
    }

    let mut at = 0.0;
    let mut rounding = 0.0;
    let mut rejected = None;
    let mut steps = 0;
    let max_step = circuit.line_limit(Some(max_step)).unwrap_or(max_step);
    let mut trial_interval = max_step.min((stop / 128.0).max(f64::from_bits(1)));
    loop {
        if at >= stop {
            return Ok(output);
        }
        let drive_limit = circuit
            .drives
            .iter()
            .map(|(_, wave)| wave.adaptive_step_limit(at))
            .fold(max_step, f64::min);
        // Avoid a final half-step a few ulps wide after adding step limits.
        // Its companion conductance would amplify roundoff into a current.
        // Compensate repeated additions. Carry the rounding residual only
        // when this trial is accepted without snapping to a boundary.
        let increment = trial_interval.min(drive_limit) - rounding;
        let proposed = at + increment;
        let bound = if stop - proposed <= 8. * f64::EPSILON * stop && proposed > at.midpoint(stop) {
            stop
        } else {
            proposed
        };
        let (next, _) = transient_boundary(circuit, at, bound, 4. * f64::EPSILON * bound);
        let (next, _) = history.waves.limit(at, next, false);
        if next <= at {
            return Err(rejected.unwrap_or(Error::DoesNotSettle));
        }
        let middle = at.midpoint(next);
        let elapsed = next - at;
        if middle <= at || middle >= next {
            let table = transient_step(circuit, &mut history, at, next, None, &mut steps)?;
            emit(&mut output, &table, next, start)?;
            at = next;
            rounding = 0.;
            continue;
        }

        // Estimate local error by comparing one step against two half steps
        // from the same history. Only accepted half steps advance the state.
        let mut coarse_history = history.clone();
        let mut fine_history = history.clone();
        let attempt = (|| {
            let coarse = transient_step(circuit, &mut coarse_history, at, next, None, &mut steps)?;
            let first = transient_step(circuit, &mut fine_history, at, middle, None, &mut steps)?;
            let last = transient_step(circuit, &mut fine_history, middle, next, None, &mut steps)?;
            Ok((
                first,
                transient_row(&output.columns, &coarse, next)?,
                transient_row(&output.columns, &last, next)?,
            ))
        })();
        let (first, coarse_row, fine_row) = match attempt {
            // Reducing dt lowers the capacitor companion resistance. If it
            // falls below the stamping floor, report what forced the retry.
            Err(Error::StepResistance) => return Err(rejected.unwrap_or(Error::StepResistance)),
            Err(why) if retryable(&why) => {
                // Both trial histories are discarded. Keep the failing device
                // if the next halving can no longer yield a usable interval.
                if !(elapsed * 0.25).recip().is_finite() {
                    return Err(why);
                }
                rejected = Some(why);
                trial_interval = elapsed * 0.5;
                continue;
            }
            other => other?,
        };
        rejected = None;
        let error = trial_error(
            &coarse_row,
            &fine_row,
            &history,
            &coarse_history,
            &fine_history,
        );
        if error > 1.0 {
            trial_interval = elapsed * 0.5;
            continue;
        }
        emit(&mut output, &first, middle, start)?;
        if next >= start {
            append(&mut output, fine_row)?;
        }
        history = fine_history;
        rounding = if next.to_bits() == proposed.to_bits() {
            elapsed - increment
        } else {
            0.
        };
        at = next;
        trial_interval = if error < 0.25 {
            (2.0 * trial_interval).min(max_step)
        } else {
            elapsed
        };
    }
}

const fn retryable(error: &Error) -> bool {
    matches!(
        error,
        Error::DoesNotSettle
            | Error::Newton {
                phase: super::NewtonPhase::Step,
                ..
            }
    )
}

fn normalized_error(coarse: f64, fine: f64) -> f64 {
    let tolerance = coarse
        .abs()
        .max(fine.abs())
        .mul_add(1e-5, ABSOLUTE_TOLERANCE);
    (coarse - fine).abs() / tolerance
}

fn storage_error(initial: f64, coarse: f64, fine: f64) -> f64 {
    // Both trials can settle to the same value after stepping over a fast
    // transition. Limit the storage change even when their estimates agree.
    let scale = initial.abs().max(fine.abs()).max(ABSOLUTE_TOLERANCE);
    let change = (fine - initial).abs() / (0.875 * scale);
    normalized_error(coarse, fine).max(change)
}

fn emit(output: &mut Table, table: &Table, at: f64, start: f64) -> Result<(), Error> {
    if at >= start {
        append(output, transient_row(&output.columns, table, at)?)?;
    }
    Ok(())
}

fn append(output: &mut Table, row: Vec<f64>) -> Result<(), Error> {
    if output.rows.len() >= MAX_TABLE_CELLS / output.columns.len() {
        return Err(Error::Beyond(
            "a transient that exceeds the result table size limit".into(),
        ));
    }
    output.rows.push(row);
    Ok(())
}

fn trial_error(
    coarse_row: &[f64],
    fine_row: &[f64],
    history: &super::TransientHistory,
    coarse_history: &super::TransientHistory,
    fine_history: &super::TransientHistory,
) -> f64 {
    coarse_row[1..]
        .iter()
        .zip(&fine_row[1..])
        .map(|(&coarse, &fine)| normalized_error(coarse, fine))
        .chain(fine_history.held.iter().map(|(&part, fine)| {
            let coarse = coarse_history.at(part).value;
            // An ideal ramp fixes the capacitor voltage exactly. Its zero
            // crossing is not an unresolved storage transient. Limiting
            // relative change there forces attosecond steps and loses
            // precision in the computed pin current.
            if history.ramp_caps.contains(&part) {
                normalized_error(coarse, fine.value)
            } else {
                storage_error(history.at(part).value, coarse, fine.value)
            }
        }))
        .fold(0.0_f64, f64::max)
}
