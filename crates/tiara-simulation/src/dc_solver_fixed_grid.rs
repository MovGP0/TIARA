//! Fixed reporting times shared by the linear backend and TIARA's general solver.

use super::{
    Circuit, Error, Part, StepSpan, StepTarget, StoredEnergy, Table, TransientHistory,
    TransientRule, general_step, solve_at_fixed_storage, transient_columns, transient_row,
    transient_start,
};
use crate::linear::{Linear, labels};
use crate::spice_netlist::TransientInitialState;
use tiara_spice::{Integration, Point, Transient};

pub(super) fn run(
    circuit: &Circuit,
    initial_state: TransientInitialState,
    rule: TransientRule,
    samples: impl Iterator<Item = f64>,
    max_step: Option<f64>,
    omitted: &mut Vec<f64>,
) -> Result<Table, Error> {
    let columns = transient_columns(circuit);
    let count = samples.size_hint().0;
    if count.saturating_mul(columns.len()) > crate::run_results::MAX_TABLE_CELLS {
        return Err(Error::Beyond(
            "a transient that exceeds the result table size limit".into(),
        ));
    }
    let (mut history, table) = transient_start(circuit, initial_state, rule)?;
    let mut grid = Grid {
        circuit,
        max_step,
        steps: &mut 0,
        history: &mut history,
        cancelled: &|| false,
    };
    grid.collect(columns, 0.0, samples, Some(&table), omitted)
}

/// A decimal report can round a few ulps before a mathematically
/// simultaneous arrival. Sample the right limit on a private copy. Keep
/// the exact time grid for integration, error estimates and narrow pulses.
pub(super) fn report_row(
    circuit: &Circuit,
    history: &TransientHistory,
    columns: &[String],
    row: Vec<f64>,
    following: Option<f64>,
    steps: &mut u32,
) -> Result<Vec<f64>, Error> {
    let at = row[0];
    let Some(arrival) = history.waves.report_arrival(circuit, at) else {
        return Ok(row);
    };
    if following.is_some_and(|t| t <= arrival) {
        return Ok(row);
    }
    let (_, table) = general_step(
        circuit,
        &mut history.clone(),
        at,
        StepTarget::Exact(arrival),
        None,
        steps,
        || false,
    )?;
    transient_row(columns, &table, at)
}

pub(super) struct Grid<'a> {
    pub circuit: &'a Circuit,
    pub max_step: Option<f64>,
    pub steps: &'a mut u32,
    pub history: &'a mut TransientHistory,
    pub cancelled: &'a dyn Fn() -> bool,
}

impl Grid<'_> {
    pub fn advance(&mut self, at: f64, next: f64) -> Result<Table, Error> {
        self.collect(
            transient_columns(self.circuit),
            at,
            std::iter::once(next),
            None,
            &mut Vec::new(),
        )
    }

    pub(super) fn collect(
        &mut self,
        columns: Vec<String>,
        mut at: f64,
        samples: impl Iterator<Item = f64>,
        initial: Option<&Table>,
        omitted: &mut Vec<f64>,
    ) -> Result<Table, Error> {
        let circuit = self.circuit;
        let rule = self.history.rule;
        let names = labels(&circuit.parts);
        let linear = match rule {
            // PWL conductances must be recomputed at every integration step.
            _ if !circuit.clamps.is_empty() || circuit.has_models() => None,
            TransientRule::Trapezoidal if !self.history.ramp_caps.is_empty() => None,
            TransientRule::Gear(_) => None,
            _ => Linear::new(&circuit.parts, &names, false)?.map(|model| Linear {
                circuit: model.circuit.with_pivoting(circuit.pivoting),
                ..model
            }),
        };
        let mut backend = linear
            .as_ref()
            .map(|model| {
                let method = match rule {
                    TransientRule::Trapezoidal => Integration::Trapezoidal,
                    _ => Integration::BackwardEuler,
                };
                let initial = self
                    .history
                    .held
                    .iter()
                    .map(|(&i, state)| (names[i].as_str(), state.value, state.conjugate));
                let mut state = model.circuit.resume_transient(method, at, initial)?;
                if !self.history.has_step {
                    state.restart();
                }
                Ok::<_, Error>(Stepper {
                    state,
                    names: &names,
                    model,
                    circuit,
                })
            })
            .transpose()?;

        let mut rows = Vec::with_capacity(samples.size_hint().0);
        let mut samples = samples.peekable();
        while let Some(next) = samples.next() {
            if rows.len() >= crate::run_results::MAX_TABLE_CELLS / columns.len() {
                return Err(Error::Beyond(
                    "a transient that exceeds the result table size limit".into(),
                ));
            }
            if next == 0. && self.history.waves.singular {
                omitted.push(next);
                continue;
            }
            let mut accepted = next;
            let row = if next == 0.0 {
                transient_row(&columns, initial.ok_or(Error::DoesNotSettle)?, at)?
            } else if let Some(driver) = &mut backend {
                driver.advance(at, next, self, &columns)?
            } else {
                let target = if initial.is_some() {
                    StepTarget::Report(next)
                } else {
                    StepTarget::Exact(next)
                };
                let (time, table) = general_step(
                    circuit,
                    self.history,
                    at,
                    target,
                    self.max_step,
                    self.steps,
                    self.cancelled,
                )?;
                accepted = time;
                if initial.is_some() && self.history.waves.singular {
                    omitted.push(next);
                    at = next;
                    continue;
                }
                let row = transient_row(&columns, &table, next)?;
                if initial.is_some() {
                    report_row(
                        circuit,
                        self.history,
                        &columns,
                        row,
                        samples.peek().copied(),
                        self.steps,
                    )?
                } else {
                    row
                }
            };
            rows.push(row);
            at = accepted;
        }
        Ok(Table { columns, rows })
    }
}

struct Stepper<'c, 'a> {
    state: Transient<'c, 'a>,
    names: &'a [String],
    model: &'c Linear<'a>,
    circuit: &'a Circuit,
}

impl Stepper<'_, '_> {
    fn advance(
        &mut self,
        mut at: f64,
        to: f64,
        grid: &mut Grid<'_>,
        columns: &[String],
    ) -> Result<Vec<f64>, Error> {
        let mut span = StepSpan::new(at, grid.max_step);
        loop {
            if (grid.cancelled)() {
                return Err(Error::Cancelled);
            }
            let (next, jump) = span.next(self.circuit, at, to, grid.steps)?;
            let overrides: Vec<_> = self
                .circuit
                .drives
                .iter()
                .map(|(i, wave)| Ok((self.names[*i].as_str(), wave.checked_at(next, false)?)))
                .collect::<Result<_, Error>>()?;
            let point = self.state.step(next, &overrides)?;
            if jump {
                self.state.restart();
            }
            if next >= to {
                self.copy_storage(&point, grid.history)?;
                grid.history.has_step = !jump;
                if jump {
                    // The step arrived from the left. Report the new drive on
                    // the right without advancing the energy stores twice.
                    let edge = solve_at_fixed_storage(self.circuit, grid.history, next, &[])?;
                    return transient_row(columns, &edge, next);
                }
                let mut row = Vec::with_capacity(columns.len());
                row.push(next);
                row.extend(self.model.values(&point)?);
                return Ok(row);
            }
            at = next;
        }
    }

    fn copy_storage(
        &self,
        point: &Point<'_, f64>,
        history: &mut TransientHistory,
    ) -> Result<(), Error> {
        for (i, part) in self.circuit.parts.iter().enumerate() {
            if matches!(part, Part::Capacitor { .. } | Part::Inductor { .. }) {
                let [from, to] = super::ends_of(part);
                let voltage = point.voltage(from)? - point.voltage(to)?;
                let current = point.current(&self.names[i])?;
                let (value, conjugate) = if matches!(part, Part::Capacitor { .. }) {
                    (voltage, current)
                } else {
                    (current, voltage)
                };
                history.held.insert(i, StoredEnergy { value, conjugate });
            }
        }
        Ok(())
    }
}
