//! Shared calculation state for the main Interactive menu.
//!
//! Document ownership, scheduling, cancellation and result-page replacement
//! belong to each host. A refresh consumes the session: a failed refresh leaves
//! no live state to continue, while the host keeps its last published result.

use serde::{Deserialize, Serialize};

use crate::dc_solver::TransientState;
use crate::simulator::Table;
use crate::spice_netlist::{Analysis, Netlist};

pub const STEPS_PER_TICK: usize = 32;
pub const MAX_DISPLAY_ROWS: usize = 1001;

/// Reference `pmIntDigitalClick` mode choices; choosing one does not start a run.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    #[default]
    Dc,
    Ac,
    Transient,
    TransientSingleShot,
    Digital,
}

impl Mode {
    pub const ALL: [Self; 5] = [
        Self::Dc,
        Self::Ac,
        Self::Transient,
        Self::TransientSingleShot,
        Self::Digital,
    ];

    #[must_use]
    pub const fn command(self) -> &'static str {
        match self {
            Self::Dc => "mnIntDC",
            Self::Ac => "mnIntAC",
            Self::Transient => "mnIntTransient",
            Self::TransientSingleShot => "mnIntTransientSingleShot",
            Self::Digital => "mnIntDigital",
        }
    }

    #[must_use]
    pub const fn caption(self) -> &'static str {
        match self {
            Self::Dc => "DC",
            Self::Ac => "AC",
            Self::Transient => "Transient",
            Self::TransientSingleShot => "Transient Single Shot",
            Self::Digital => "Digital",
        }
    }

    #[must_use]
    pub fn of(command: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|mode| mode.command() == command)
    }
}

#[derive(Debug, Clone)]
struct ContinuousTransient {
    state: TransientState,
    step: f64,
    display_start: f64,
    display_span: f64,
}

/// One live calculation, independent of a window, timer or simulation process.
#[derive(Debug, Clone)]
pub struct Session {
    mode: Mode,
    analysis: Option<Analysis>,
    transient: Option<ContinuousTransient>,
    table: Table,
}

impl Session {
    /// Starts a live session with the host's typed request and solver callback.
    /// DC, AC and Digital use the host; continuous Transient retains its own
    /// built-in solver state. Single Shot uses the host's ordinary run pipeline.
    /// # Errors
    /// Refuses mismatched requests, incomplete circuits, solver errors and bad tables.
    pub fn start(
        mode: Mode,
        analysis: Option<Analysis>,
        netlist: &Netlist,
        mut solve: impl FnMut(&Netlist) -> Result<Table, String>,
    ) -> Result<Self, String> {
        if mode == Mode::TransientSingleShot {
            return Err("Single Shot does not create a live session".into());
        }
        if !matches!(
            (mode, analysis.as_ref()),
            (Mode::Dc, Some(Analysis::OperatingPoint))
                | (Mode::Ac, Some(Analysis::Ac { .. }))
                | (Mode::Transient, Some(Analysis::TransientConfigured { .. }))
                | (Mode::Digital, None)
        ) {
            return Err("The Interactive mode and analysis request do not match".into());
        }
        check_circuit(netlist)?;
        let mut session = Self {
            mode,
            analysis,
            transient: None,
            table: Table::default(),
        };
        if let Some(Analysis::TransientConfigured {
            step: timestep,
            start,
            stop,
            max_step,
            initial_state,
            integration,
        }) = session.analysis.as_ref()
        {
            let increment = number(timestep)?;
            let start = number(start)?;
            let stop = number(stop)?;
            let span = stop - start;
            if increment <= 0.0 || start < 0.0 || span <= 0.0 || !span.is_finite() {
                return Err(
                    "Continuous Transient needs a positive timestep and display span".into(),
                );
            }
            let max_step = max_step.as_deref().map(number).transpose()?;
            let state =
                TransientState::with_step_limit(netlist, *initial_state, *integration, max_step)
                    .map_err(|error| error.to_string())?;
            session.table = state.sample().clone();
            check_table(&session.table)?;
            session.table.rows.retain(|row| row[0] >= start);
            session.transient = Some(ContinuousTransient {
                state,
                step: increment,
                display_start: start,
                display_span: span,
            });
        } else {
            session.table = session.solve(netlist, &mut solve)?;
        }
        Ok(session)
    }

    #[must_use]
    pub const fn mode(&self) -> Mode {
        self.mode
    }

    #[must_use]
    pub const fn analysis(&self) -> Option<&Analysis> {
        self.analysis.as_ref()
    }

    /// The current table can have no rows while waiting for Start display.
    #[must_use]
    pub const fn table(&self) -> &Table {
        &self.table
    }

    /// Updates a session after a circuit edit or one scheduling tick.
    /// The returned flag reports a new table. Idle ticks do not solve DC,
    /// AC or Digital. Transient advances only on a tick, retaining stored energy.
    /// # Errors
    /// A failure consumes the live session; the host must keep its prior result.
    pub fn refresh(
        mut self,
        netlist: &Netlist,
        circuit_changed: bool,
        tick: bool,
        mut solve: impl FnMut(&Netlist) -> Result<Table, String>,
    ) -> Result<(Self, bool), String> {
        if let Some(transient) = self.transient.as_mut() {
            if !tick {
                return Ok((self, false));
            }
            check_circuit(netlist)?;
            for _ in 0..STEPS_PER_TICK {
                let sample = transient
                    .state
                    .advance(netlist, transient.step)
                    .map_err(|error| error.to_string())?;
                self.table.rows.extend(sample.rows.iter().cloned());
            }
            let time = transient.state.sample().rows[0][0];
            let from = (time - transient.display_span).max(transient.display_start);
            self.table.rows.retain(|row| row[0] >= from);
            let excess = self.table.rows.len().saturating_sub(MAX_DISPLAY_ROWS);
            self.table.rows.drain(..excess);
        } else if circuit_changed {
            check_circuit(netlist)?;
            self.table = self.solve(netlist, &mut solve)?;
        } else {
            return Ok((self, false));
        }
        Ok((self, true))
    }

    fn solve(
        &self,
        netlist: &Netlist,
        solve: &mut impl FnMut(&Netlist) -> Result<Table, String>,
    ) -> Result<Table, String> {
        let mut request = netlist.clone();
        request.asking.clone_from(&self.analysis);
        let mut table = solve(&request)?;
        if self.mode == Mode::Dc {
            table.columns.insert(0, "sample".into());
            for row in &mut table.rows {
                row.insert(0, 0.0);
            }
        }
        check_table(&table)?;
        Ok(table)
    }
}

fn number(text: &str) -> Result<f64, String> {
    crate::expression::evaluate(text)
        .map_err(|error| error.to_string())
        .and_then(|value| {
            if value.is_finite() {
                Ok(value)
            } else {
                Err("Continuous Transient needs finite time values".into())
            }
        })
}

fn check_circuit(netlist: &Netlist) -> Result<(), String> {
    if netlist.wanting.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "Incomplete circuit: {}",
            netlist.wanting.join(", ")
        ))
    }
}

fn check_table(table: &Table) -> Result<(), String> {
    if table.columns.is_empty()
        || table.rows.is_empty()
        || table
            .rows
            .len()
            .checked_mul(table.columns.len())
            .is_none_or(|cells| cells > 5_000_000)
        || table
            .columns
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            != table.columns.len()
        || table.rows.iter().any(|row| {
            row.len() != table.columns.len() || row.iter().any(|value| !value.is_finite())
        })
    {
        return Err(
            "Interactive returned an empty, incomplete, non-finite or excessive table".into(),
        );
    }
    Ok(())
}

#[cfg(test)]
#[path = "interactive_tests.rs"]
mod tests;
