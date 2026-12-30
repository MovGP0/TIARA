use crate::run_results::MAX_TABLE_CELLS;
use crate::simulator::Table;
use crate::spice_netlist::TransientInitialState;
use crate::transient_timing::TransientOutput;

use super::{
    Circuit, Error, Part, TransientHistory, TransientRule, transient_boundary, transient_columns,
    transient_row, transient_start, transient_step,
};

const ABSOLUTE_TOLERANCE: f64 = 1e-9;

// Accepted-step output exposes both accepted half steps. For a fixed
// reporting grid, end an integration trial at the next requested time.
// Never interpolate across a jump or emit intermediate trial points.
struct Reports<'a> {
    stop: f64,
    start: f64,
    remaining: Option<&'a [f64]>,
}

impl<'a> Reports<'a> {
    fn new(grid: &'a TransientOutput, width: usize) -> Result<Self, Error> {
        match grid {
            TransientOutput::AcceptedSteps { start, stop } => Ok(Self {
                start: *start,
                stop: *stop,
                remaining: None,
            }),
            TransientOutput::FixedGrid(times) => {
                if times.len().saturating_mul(width) > MAX_TABLE_CELLS {
                    return Err(Error::Beyond(
                        "a transient that exceeds the result table size limit".into(),
                    ));
                }
                Ok(Self {
                    start: *times.first().ok_or(Error::DoesNotSettle)?,
                    stop: *times.last().ok_or(Error::DoesNotSettle)?,
                    remaining: Some(times),
                })
            }
        }
    }

    fn due(&mut self, time: f64) -> bool {
        let Some(points) = self.remaining else {
            return time >= self.start;
        };
        if let Some((next, rest)) = points.split_first()
            && time >= *next
        {
            self.remaining = Some(rest);
            return true;
        }
        false
    }

    fn record(
        &mut self,
        circuit: &Circuit,
        history: &TransientHistory,
        output: &mut Table,
        mut row: Vec<f64>,
        steps: &mut u32,
        omitted: &mut Vec<f64>,
    ) -> Result<(), Error> {
        if let Some(&report) = self.remaining.and_then(|times| times.first())
            && history.waves.report_at_jump(circuit, report)
        {
            row[0] = report;
        }
        if self.due(row[0]) {
            if history.waves.singular {
                omitted.push(row[0]);
                return Ok(());
            }
            let row = if let Some(rest) = self.remaining {
                super::fixed_grid::report_row(
                    circuit,
                    history,
                    &output.columns,
                    row,
                    rest.first().copied(),
                    steps,
                )?
            } else {
                row
            };
            append(output, row)?;
        }
        Ok(())
    }

    fn bound(&self, at: f64, proposed: f64) -> f64 {
        // Snap the integration ceiling only. Keep source edges distinct.
        let limit = self
            .remaining
            .and_then(|times| times.first())
            .copied()
            .unwrap_or(self.stop);
        if limit - proposed <= 8. * f64::EPSILON * limit && proposed > at.midpoint(limit) {
            limit
        } else {
            proposed
        }
    }
}

#[cfg(test)]
pub(super) fn run(
    circuit: &Circuit,
    initial_state: TransientInitialState,
    rule: TransientRule,
    grid: &TransientOutput,
    max_step: f64,
) -> Result<Table, Error> {
    run_counted(
        circuit,
        initial_state,
        rule,
        grid,
        max_step,
        &mut Vec::new(),
    )
    .map(|(table, _)| table)
}

fn initial_output<'a>(
    circuit: &Circuit,
    history: &TransientHistory,
    initial: &Table,
    grid: &'a TransientOutput,
    omitted: &mut Vec<f64>,
) -> Result<(Table, Reports<'a>), Error> {
    let mut output = Table {
        columns: transient_columns(circuit),
        rows: Vec::new(),
    };
    let mut reports = Reports::new(grid, output.columns.len())?;
    if reports.due(0.) {
        if history.waves.singular {
            omitted.push(0.);
        } else {
            output
                .rows
                .push(transient_row(&output.columns, initial, 0.)?);
        }
    }

    Ok((output, reports))
}

// Return the existing integration budget counter alongside the output so
// tests can measure discarded work without timing or global state.
pub(super) fn run_counted(
    circuit: &Circuit,
    initial_state: TransientInitialState,
    rule: TransientRule,
    grid: &TransientOutput,
    max_step: f64,
    omitted: &mut Vec<f64>,
) -> Result<(Table, u32), Error> {
    let (mut history, initial) = transient_start(circuit, initial_state, rule)?;
    let (mut output, mut reports) = initial_output(circuit, &history, &initial, grid, omitted)?;
    let paths = clamped_storage(circuit, rule, output.columns.len());
    let stop = reports.stop;
    let mut at = 0.0;
    let mut rounding = 0.0;
    let mut rejected = None;
    let mut hold_growth = 0;
    let mut steps = 0;
    let max_step = circuit.line_limit(Some(max_step)).unwrap_or(max_step);
    let mut trial_interval = max_step.min((stop / 128.0).max(f64::from_bits(1)));
    loop {
        if at >= stop || reports.remaining.is_some_and(<[f64]>::is_empty) {
            if reports.remaining.is_some_and(|times| !times.is_empty()) {
                return Err(Error::DoesNotSettle);
            }
            return Ok((output, steps));
        }
        // Avoid a final half-step a few ulps wide after adding step limits.
        // Its companion conductance would amplify roundoff into a current.
        // Compensate repeated additions. Carry the rounding residual only
        // when this trial is accepted without snapping to a boundary.
        let intended = trial_interval
            .min(drive_limit(circuit, at, max_step))
            .min(history.waves.startup_limit(max_step));
        let increment = intended - rounding;
        let proposed = at + increment;
        let bound = reports.bound(at, proposed);
        let (next, _) = transient_boundary(circuit, at, bound, 4. * f64::EPSILON * bound);
        let (next, _) = history.waves.limit(at, next, false);
        if next <= at {
            return Err(rejected.unwrap_or(Error::DoesNotSettle));
        }
        let middle = at.midpoint(next);
        let elapsed = next - at;
        if middle <= at || middle >= next {
            let table = transient_step(circuit, &mut history, at, next, None, &mut steps)?;
            let row = transient_row(&output.columns, &table, next)?;
            reports.record(circuit, &history, &mut output, row, &mut steps, omitted)?;
            at = next;
            rounding = 0.;
            continue;
        }

        // Halve the intended interval on retries. Subtracting rounded
        // endpoints here would bake a time error into every later step
        // and can leave a spurious, ill-conditioned sliver at the stop.
        // When clipped, halve only the span up to the actual boundary.
        let unclipped = next.to_bits() == proposed.to_bits();
        let retry = 0.5 * if unclipped { intended } else { elapsed };

        // Estimate local error by comparing one step against two half steps
        // from the same history. Only accepted half steps advance the state.
        let result = trial(
            circuit,
            &history,
            &output.columns,
            &paths,
            at,
            next,
            &mut steps,
        );
        let Trial {
            first,
            fine_row,
            fine_history,
            error,
        } = match result {
            // Reducing dt lowers the capacitor companion resistance. If it
            // underflows to zero, report what forced the retry.
            Err(Error::StepResistance) => return Err(rejected.unwrap_or(Error::StepResistance)),
            Err(why) if retryable(&why) => {
                // Both trial histories are discarded. Keep the failing device
                // if the next halving can no longer yield a usable interval.
                if !(elapsed * 0.25).recip().is_finite() {
                    return Err(why);
                }
                rejected = Some(why);
                trial_interval = retry;
                continue;
            }
            other => other?,
        };
        rejected = None;
        if error > 1.0 {
            hold_growth = growth_delay(grid, rule);
            trial_interval = retry;
            continue;
        }
        emit(&mut output, &first, middle, &mut reports)?;
        reports.record(
            circuit,
            &fine_history,
            &mut output,
            fine_row,
            &mut steps,
            omitted,
        )?;
        history = fine_history;
        rounding = if unclipped { elapsed - increment } else { 0. };
        at = next;
        trial_interval = if hold_growth == 0 && error < 0.25 {
            (2.0 * trial_interval).min(max_step)
        } else {
            hold_growth = hold_growth.saturating_sub(1);
            retained_interval(next, proposed, intended, elapsed)
        };
    }
}

struct Trial {
    first: Table,
    fine_row: Vec<f64>,
    fine_history: TransientHistory,
    error: f64,
}

fn trial(
    circuit: &Circuit,
    history: &TransientHistory,
    columns: &[String],
    paths: &[(usize, usize, f64)],
    at: f64,
    next: f64,
    steps: &mut u32,
) -> Result<Trial, Error> {
    let middle = at.midpoint(next);
    let mut coarse_history = history.clone();
    let mut fine_history = history.clone();
    let coarse = transient_step(circuit, &mut coarse_history, at, next, None, steps)?;
    let first = transient_step(circuit, &mut fine_history, at, middle, None, steps)?;
    // Save the first half's current directly. Subtracting accumulated
    // charges can lose low bits on small steps after a long ramp.
    let currents: Vec<_> = paths
        .iter()
        .map(|&(_, key, _)| fine_history.at(key).conjugate)
        .collect();
    let last = transient_step(circuit, &mut fine_history, middle, next, None, steps)?;
    let fine_row = transient_row(columns, &last, next)?;
    let mut estimate = std::borrow::Cow::from(fine_row.as_slice());
    let weight = (middle - at) / (next - at);
    for (&(column, key, sign), initial) in paths.iter().zip(currents) {
        let difference = fine_history.at(key).conjugate - initial;
        let value = &mut estimate.to_mut()[column];
        *value = (sign * weight).mul_add(difference, *value);
    }
    let error = trial_error(
        circuit,
        &transient_row(columns, &coarse, next)?,
        &estimate,
        history,
        &coarse_history,
        &fine_history,
    );
    Ok(Trial {
        first,
        fine_row,
        fine_history,
        error,
    })
}

// Reusing a rounded difference defeats compensated addition. Keep the
// intended interval unless a boundary shortened it beyond rounding error.
fn retained_interval(next: f64, proposed: f64, intended: f64, elapsed: f64) -> f64 {
    if (next - proposed).abs() <= 8. * f64::EPSILON * next {
        intended
    } else {
        elapsed
    }
}

// After two accepted half steps, doubling the next trial gives the coarse
// Gear solve a 4:1 jump and can force Euler again. Allow enough accepted
// pairs to refill the history before growing. Fixed reports already bound
// the interval at each requested time.
const fn growth_delay(grid: &TransientOutput, rule: TransientRule) -> usize {
    match (grid, rule) {
        (TransientOutput::AcceptedSteps { .. }, TransientRule::Gear(_)) => {
            tiara_spice::GEAR_HISTORY.div_ceil(2)
        }
        _ => 0,
    }
}

fn drive_limit(circuit: &Circuit, at: f64, max_step: f64) -> f64 {
    circuit
        .drives
        .iter()
        .map(|(_, wave)| wave.adaptive_step_limit(at))
        .fold(max_step, f64::min)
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

// A MOS storage branch directly across a path of ideal voltage sources
// contributes -dQ/dt to each aligned source current. Backward Euler
// reports an interval average. For step doubling compare the two charge
// transfers over the SAME interval, preserving other endpoint currents.
// The correction belongs only to the estimator, never the displayed row.
fn clamped_storage(
    circuit: &Circuit,
    rule: TransientRule,
    width: usize,
) -> Vec<(usize, usize, f64)> {
    use std::collections::BTreeMap;
    if circuit.mosfets.is_empty() || !matches!(rule, TransientRule::BackwardEuler) {
        return Vec::new();
    }
    let mut sources = BTreeMap::<&str, Vec<(&str, usize, f64)>>::new();
    let mut column = width;
    for part in circuit.parts.iter().rev() {
        if let Part::Voltage { from, to, .. } = part {
            column -= 1;
            sources.entry(from).or_default().push((to, column, 1.));
            sources.entry(to).or_default().push((from, column, -1.));
        }
    }
    let mut paths = Vec::new();
    for (base, fet) in circuit.mos_devices() {
        for (i, (start, end)) in fet.storage_nodes().into_iter().enumerate() {
            if start == end || !sources.contains_key(end) {
                continue;
            }
            let mut parents = BTreeMap::new();
            let mut pending = vec![start];
            while let Some(node) = pending.pop() {
                if node == end {
                    let mut at = end;
                    while at != start {
                        let (prior, col, sign) = parents[at];
                        paths.push((col, base + i, sign));
                        at = prior;
                    }
                    break;
                }
                for &(next, col, sign) in sources.get(node).into_iter().flatten() {
                    if next != start
                        && let std::collections::btree_map::Entry::Vacant(slot) =
                            parents.entry(next)
                    {
                        slot.insert((node, col, sign));
                        pending.push(next);
                    }
                }
            }
        }
    }
    paths
}

fn normalized_error(coarse: f64, fine: f64, floor: f64) -> f64 {
    if (coarse - fine).abs() == 0. {
        return 0.;
    }
    let tolerance = coarse.abs().max(fine.abs()).mul_add(1e-5, floor);
    (coarse - fine).abs() / tolerance
}

fn change_limit(initial: f64, fine: f64, floor: f64) -> f64 {
    // Both trials can settle to the same value after stepping over a fast
    // transition. Limit the storage change even when their estimates agree.
    let scale = initial.abs().max(fine.abs()).max(floor);
    (fine - initial).abs() / (0.875 * scale)
}

fn emit(
    output: &mut Table,
    table: &Table,
    at: f64,
    reports: &mut Reports<'_>,
) -> Result<(), Error> {
    if reports.due(at) {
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

// Keep the pre-existing voltage and current error scales independent of
// the Newton limits. An explicit TRTOL of 7 retains the usual step budget.
const NOMINAL_TRTOL: f64 = 7.;
const DEFAULT_CHGTOL: f64 = 1e-14;

fn trial_error(
    circuit: &Circuit,
    coarse_row: &[f64],
    fine_row: &[f64],
    history: &TransientHistory,
    coarse_history: &TransientHistory,
    fine_history: &TransientHistory,
) -> f64 {
    let controls = circuit.error_control;
    let charge = controls.charge.unwrap_or(DEFAULT_CHGTOL);
    let mut error = coarse_row[1..]
        .iter()
        .zip(&fine_row[1..])
        .map(|(&coarse, &fine)| normalized_error(coarse, fine, ABSOLUTE_TOLERANCE))
        .fold(0.0_f64, f64::max);
    let mut guard = 0_f64;
    for (&part, fine) in &fine_history.held {
        let coarse = coarse_history.at(part).value;
        let fine = fine.value;
        let mut floor = ABSOLUTE_TOLERANCE;
        let mut change_floor = ABSOLUTE_TOLERANCE;
        if controls.configured() {
            match circuit.parts.get(part) {
                // Charge = C V. Divide the entire charge comparison by C
                // to avoid overflowing either Q or the difference of two Qs.
                Some(Part::Capacitor { farads, .. }) => floor = charge / farads,
                Some(Part::Inductor { .. }) => {}
                None if let Some(line) = circuit.line_storage(part) => {
                    // Local line states use the same volts and amperes
                    // as discrete reactive components.
                    if let tiara_spice::LumpedLine::Shunt { capacitance, .. } = line {
                        floor = charge / capacitance;
                    }
                }
                // Diodes use their card index. JFET, MOS and bipolar slots
                // follow the ordinary cards and already contain coulombs.
                _ => {
                    floor = charge;
                    change_floor = charge;
                }
            }
        }
        error = error.max(normalized_error(coarse, fine, floor));
        // A forced ramp is exact even across a zero crossing. Keep the
        // fast-transition guard independent of truncation tolerance.
        if !history.ramp_caps.contains(&part) {
            guard = guard.max(change_limit(history.at(part).value, fine, change_floor));
        }
    }
    if let Some(trtol) = controls.truncation {
        error = (error * NOMINAL_TRTOL) / trtol;
    }
    guard.max(error)
}

#[cfg(test)]
#[path = "dc_solver_transient_adaptive_tests.rs"]
mod tests;
