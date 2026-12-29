//! Transient iteration for passive networks driven by constant sources.
//!
//! A small change between consecutive states alone can be misleading on
//! a slow circuit. Compare every capacitor voltage and inductor current
//! with a separately solved, unconstrained DC equilibrium. Keep checking
//! through the final horizon and publish only a complete converged trace.

use super::{
    Circuit, Part, Table, TransientHistory, TransientIntegration, TransientRule, fixed_grid::Grid,
    transient_columns, transient_row, transient_start,
};
use crate::spice_netlist::{Netlist, TransientInitialState};

// Internal resolution, independent of the dialog's time fields. Each
// comparison spans a window of integration samples. A saved maximum
// integration step may further subdivide those samples.
const WINDOWS: u32 = 64;
const SAMPLES: u32 = 16;

#[derive(Debug, Clone, Copy)]
pub struct Settings {
    pub display_start: f64,
    pub search_until: f64,
    pub check_until: f64,
    /// Fraction, not percentage.
    pub accuracy: f64,
    /// Zero selects the built-in search budget.
    pub iteration_limit: u32,
    pub initial: TransientInitialState,
    pub integration: TransientIntegration,
    pub max_step: Option<f64>,
    pub draw_excitation: bool,
}

impl Settings {
    fn validate(self) -> Result<(), String> {
        if !(self.search_until >= 0.
            && self.search_until < self.check_until
            && self.check_until.is_finite())
        {
            return Err("Final checking time must exceed a nonnegative search horizon.".into());
        }
        if !(0. ..self.check_until).contains(&self.display_start) {
            return Err(
                "Start display must be nonnegative and precede the final checking time.".into(),
            );
        }
        if !(self.accuracy > 0. && self.accuracy < 1.) {
            return Err("Final accuracy must be greater than 0% and less than 100%.".into());
        }
        if self
            .max_step
            .is_some_and(|step| !step.is_finite() || step <= 0.)
        {
            return Err("Maximum integration step must be positive and finite.".into());
        }
        Ok(())
    }
}

#[derive(Debug)]
pub struct Prepared {
    circuit: Circuit,
    fields: Vec<usize>,
    settings: Settings,
    rule: TransientRule,
    excitations: Vec<(String, f64)>,
}

#[derive(Debug)]
struct State {
    part: usize,
    target: f64,
    scale: f64,
}

impl State {
    fn settled(&mut self, history: &TransientHistory, accuracy: f64) -> bool {
        let value = history.at(self.part).value;
        self.scale = self.scale.max(value.abs());
        value.is_finite() && (value - self.target).abs() <= accuracy * self.scale
    }
}

impl Prepared {
    /// Binds the supported linear circuit before a result or Repeat can change.
    /// # Errors
    /// Rejects unsupported cards, varying drives, invalid limits and missing storage.
    pub fn new(deck: &Netlist, settings: Settings) -> Result<Self, String> {
        settings.validate()?;
        let rule =
            TransientRule::selected(Some(settings.integration)).map_err(|e| e.to_string())?;
        let circuit = Circuit::read(deck).map_err(|e| e.to_string())?;
        if !circuit.drives.is_empty() {
            return Err("The state convergence solver requires constant independent sources. Time-varying excitation is unavailable.".into());
        }
        let mut fields = Vec::new();
        for (index, part) in circuit.parts.iter().enumerate() {
            match part {
                Part::Capacitor { farads, .. } if *farads > 0. => fields.push(index),
                Part::Inductor { henries, .. } if *henries > 0. => fields.push(index),
                Part::Voltage { .. } | Part::Current { .. } => (),
                Part::Resistor { ohms, .. } if *ohms > 0. => (),
                _ => {
                    return Err(format!(
                        "The state convergence solver supports only positive R, L, C and independent sources. Unsupported element: {part:?}"
                    ));
                }
            }
        }
        if fields.is_empty() {
            return Err("The state convergence solver needs a capacitor or inductor.".into());
        }
        let mut excitations = Vec::new();
        if settings.draw_excitation {
            for line in &deck.lines {
                let Some(name) = line.split_whitespace().next() else {
                    continue;
                };
                if deck.hidden_excitations.contains(name) {
                    continue;
                }
                if let Some(kind @ (b'V' | b'I')) =
                    name.as_bytes().first().map(u8::to_ascii_uppercase)
                {
                    let source =
                        crate::independent_source::read(line).map_err(|e| e.to_string())?;
                    excitations.push((
                        format!("Excitation {}({name})", char::from(kind)),
                        source.dc,
                    ));
                }
            }
        }
        Ok(Self {
            circuit,
            fields,
            settings,
            rule,
            excitations,
        })
    }

    fn states(&self, history: &TransientHistory) -> Result<Vec<State>, String> {
        let mut dc = self.circuit.clone();
        // Initial voltages are startup constraints, not permanent sources.
        dc.voltage_presets.clear();
        let (target, _) = transient_start(&dc, TransientInitialState::OperatingPoint, self.rule)
            .map_err(|e| format!("Cannot establish a DC equilibrium: {e}"))?;
        Ok(self
            .fields
            .iter()
            .map(|&part| {
                let target = target.at(part).value;
                State {
                    part,
                    target,
                    scale: target.abs().max(history.at(part).value.abs()),
                }
            })
            .collect())
    }

    /// Integrate, search for convergence, then verify the complete checking interval.
    /// # Errors
    /// Returns no partial table on integration failure or a missed convergence limit.
    pub fn solve(&self) -> Result<Table, String> {
        let s = self.settings;
        let (mut history, first) =
            transient_start(&self.circuit, s.initial, self.rule).map_err(|e| e.to_string())?;
        let mut states = self.states(&history)?;
        let columns = transient_columns(&self.circuit);
        let mut trace = Table {
            rows: vec![transient_row(&columns, &first, 0.).map_err(|e| e.to_string())?],
            columns,
        };
        let mut grid = Grid {
            circuit: &self.circuit,
            max_step: s.max_step,
            steps: &mut 0,
            history: &mut history,
            cancelled: &|| false,
        };
        let mut converged = settled(&mut states, grid.history, s.accuracy);
        if s.search_until == 0. && !converged {
            return Err(
                "Steady state did not converge by the maximum searching time of 0 s.".into(),
            );
        }
        let mut at = 0.;
        for (start, end, checking) in [
            (0., s.search_until, false),
            (s.search_until, s.check_until, true),
        ] {
            if start >= end {
                continue;
            }
            for window in 1..=WINDOWS {
                if !checking && !converged && s.iteration_limit != 0 && window > s.iteration_limit {
                    return Err(format!(
                        "Steady state did not converge within {} search iterations.",
                        s.iteration_limit
                    ));
                }
                let next = if window == WINDOWS {
                    end
                } else {
                    (end - start).mul_add(f64::from(window) / f64::from(WINDOWS), start)
                };
                advance(&mut grid, &mut trace, at, next)?;
                at = next;
                converged = settled(&mut states, grid.history, s.accuracy);
                if checking && !converged {
                    return Err(format!("Steady state failed the final check at {at} s."));
                }
            }
            if !converged {
                return Err(format!(
                    "Steady state did not converge by the maximum searching time of {end} s."
                ));
            }
        }
        trim_display(&mut trace, s.display_start);
        if trace.rows.len()
            > crate::run_results::MAX_TABLE_CELLS / (trace.columns.len() + self.excitations.len())
        {
            return Err("Steady-state trace exceeds the result table size limit.".into());
        }
        for (name, level) in &self.excitations {
            trace.columns.push(name.clone());
            for row in &mut trace.rows {
                row.push(*level);
            }
        }
        Ok(trace)
    }
}

fn settled(states: &mut [State], history: &TransientHistory, accuracy: f64) -> bool {
    // Update every component's own scale, even if an earlier state failed.
    let mut all = true;
    for state in states {
        all &= state.settled(history, accuracy);
    }
    all
}

// Moving the display start must not perturb integration or convergence.
fn trim_display(trace: &mut Table, start: f64) {
    let first = trace.rows.partition_point(|row| row[0] < start);
    if first == 0 {
        return;
    }
    let (hidden, shown) = trace.rows.split_at_mut(first);
    let previous = &mut hidden[first - 1];
    let next = &shown[0];
    if next[0] <= start {
        trace.rows.drain(..first);
        return;
    }
    let fraction = (start - previous[0]) / (next[0] - previous[0]);
    previous[0] = start;
    for (before, after) in previous.iter_mut().zip(next).skip(1) {
        *before = (after - *before).mul_add(fraction, *before);
    }
    trace.rows.drain(..first - 1);
}

fn advance(grid: &mut Grid<'_>, trace: &mut Table, at: f64, next: f64) -> Result<(), String> {
    let mut times = Vec::with_capacity(SAMPLES as usize);
    for i in 1..SAMPLES {
        times.push((next - at).mul_add(f64::from(i) / f64::from(SAMPLES), at));
    }
    times.push(next);
    if times[0] <= at || times.windows(2).any(|pair| pair[0] >= pair[1]) {
        return Err("Steady-state time range is too small to resolve.".into());
    }
    if trace.rows.len() + times.len() > crate::run_results::MAX_TABLE_CELLS / trace.columns.len() {
        return Err("Steady-state trace exceeds the result table size limit.".into());
    }
    let table = grid
        .collect(
            trace.columns.clone(),
            at,
            times.into_iter(),
            None,
            &mut Vec::new(),
        )
        .map_err(|e| e.to_string())?;
    trace.rows.extend(table.rows);
    Ok(())
}

#[cfg(test)]
#[path = "dc_solver_steady_tests.rs"]
mod tests;
