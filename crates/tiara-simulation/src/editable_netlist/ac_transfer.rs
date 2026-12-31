//! AC frequency response for one captured editor draft.
use super::{Diagnostic, Program};
use crate::{
    ac_response::{self, Plot},
    ac_solver,
    analysis_request::{AcTransferSettings, Spacing, spice_ac_grid},
    simulator::Table,
    spice_netlist::Sweep,
};

impl From<crate::parallel::Cancelled> for Diagnostic {
    fn from(cancelled: crate::parallel::Cancelled) -> Self {
        Self {
            bytes: 0..0,
            message: cancelled.into(),
        }
    }
}

#[derive(Debug)]
pub struct AcResponse {
    pub table: Table,
    pub plots: Vec<Plot>,
}

#[derive(Debug)]
pub enum AcTransfer {
    Settings,
    Results {
        voltages: AcResponse,
        currents: Option<AcResponse>,
    },
}

fn frequencies(fields: &AcTransferSettings) -> Result<Vec<f64>, String> {
    let request = fields.spice_grid_request()?;
    let setup = request.setup;
    if let Some(grid) = request.logarithmic_grid {
        return Ok(grid);
    }
    if setup.points == 1 {
        return Ok(vec![setup.start]);
    }
    spice_ac_grid(crate::spice_commands::ac::Arguments {
        sweep: Sweep::Linear,
        points: u32::from(setup.points) - 1,
        start_hz: setup.start,
        end_hz: setup.stop,
    })
}

fn magnitude_phase(re: f64, im: f64) -> [f64; 2] {
    let amplitude = re.hypot(im);
    [
        amplitude,
        if amplitude == 0. {
            0.
        } else {
            im.atan2(re).to_degrees()
        },
    ]
}

impl Program {
    /// Solve an authored AC directive or ask for a dialog grid if it is absent.
    ///
    /// # Errors
    /// Invalid settings, unsupported devices or a single failed frequency
    /// invalidate the entire response.
    pub fn ac_transfer(
        mut self,
        settings: Option<&AcTransferSettings>,
    ) -> Result<AcTransfer, Diagnostic> {
        self.prepare_ac();
        let location = self
            .analyses
            .locations
            .iter()
            .find(|l| l.keyword.eq_ignore_ascii_case(".ac"))
            .map_or(0..0, |l| l.bytes.clone());
        let problem = |message: String| Diagnostic {
            bytes: location.clone(),
            message,
        };
        let (grid, fields) = match (self.analyses.requests.ac, settings) {
            (Some(command), None) => {
                let sweep_type = if command.sweep == Sweep::Linear {
                    Spacing::Linear
                } else {
                    Spacing::Logarithmic
                };
                (
                    spice_ac_grid(command).map_err(problem)?,
                    AcTransferSettings {
                        sweep_type,
                        ..AcTransferSettings::default()
                    },
                )
            }
            (Some(_), Some(_)) => {
                return Err(problem(
                    "Edit the existing .AC directive to change its sweep.".into(),
                ));
            }
            (None, Some(fields)) => (frequencies(fields).map_err(problem)?, fields.clone()),
            (None, None) => return Ok(AcTransfer::Settings),
        };
        self.netlist.lines.truncate(self.elements.len());
        let nodes = Self::checked_nodes(&self.elements, true)?;
        let branches = ac_solver::voltage_branches(&self.netlist).collect::<Vec<_>>();
        let count = nodes.len() + branches.len();
        let samples = grid.len().saturating_mul(count);
        if samples.saturating_mul(2).saturating_add(grid.len() * 2)
            > crate::dc_sweep::MAX_RESULT_CELLS
            || samples.saturating_mul(ac_response::quantities(&fields).len()) > 1_000_000
        {
            return Err(problem("AC result exceeds the table or diagram size limit. Reduce the sweep or diagram choices.".into()));
        }
        let (table, current) = if self.requires_binding() {
            self.biased_grid(
                &grid,
                &nodes.values().copied().collect::<Vec<_>>(),
                &branches,
            )?
        } else {
            // Preserve AC-only networks, including capacitive dividers.
            let table = ac_solver::solve_grid(&self.netlist, &grid, true)
                .map_err(|why| problem(why.to_string()))?;
            split_currents(table, nodes.len(), &branches).map_err(problem)?
        };
        let plots = ac_response::plots(&table, &fields).map_err(problem)?;
        let currents = if branches.is_empty() {
            None
        } else {
            let plots = ac_response::current_plots(&current, &fields).map_err(problem)?;
            Some(AcResponse {
                table: current,
                plots,
            })
        };
        Ok(AcTransfer::Results {
            voltages: AcResponse { table, plots },
            currents,
        })
    }

    fn biased_grid(
        &self,
        grid: &[f64],
        nodes: &[&str],
        branches: &[&str],
    ) -> Result<(Table, Table), Diagnostic> {
        let parts = self.device_parts()?;
        let circuit = self.bound_circuit(&parts, false)?;
        let drives = ac_solver::named_drives(self.device_cards()?).map_err(|why| Diagnostic {
            bytes: 0..0,
            message: why.to_string(),
        })?;
        let mut voltage = empty_table('V', nodes);
        let mut current = empty_table('I', branches);
        let samples = crate::parallel::map_ordered(grid, |frequency| -> Result<_, Diagnostic> {
            let error = |why| {
                let mut d = self.solve_error(&why);
                d.message = format!("At {frequency} Hz: {}", d.message);
                d
            };
            let point = circuit.ac(frequency, &drives).map_err(error)?;
            let mut row = Vec::with_capacity(voltage.columns.len());
            row.push(frequency);
            for &name in nodes {
                let value = point.voltage(name).map_err(error)?;
                row.extend(magnitude_phase(value.re, value.im));
            }
            let mut currents = Vec::new();
            if !branches.is_empty() {
                currents.reserve(current.columns.len());
                currents.push(frequency);
                for &name in branches {
                    let value = point.current(name).map_err(error)?;
                    currents.extend(magnitude_phase(value.re, value.im));
                }
            }
            Ok((row, currents))
        })?;
        if branches.is_empty() {
            voltage.rows = samples.into_iter().map(|(row, _)| row).collect();
        } else {
            (voltage.rows, current.rows) = samples.into_iter().unzip();
        }
        Ok((voltage, current))
    }
}

fn empty_table(prefix: char, names: &[&str]) -> Table {
    let mut columns = vec!["frequency".into()];
    for name in names {
        columns.extend([format!("{prefix}({name})"), format!("P({name})")]);
    }
    Table {
        columns,
        rows: Vec::new(),
    }
}

fn split_currents(
    mut table: Table,
    nodes: usize,
    branches: &[&str],
) -> Result<(Table, Table), String> {
    let end = 1 + 2 * nodes;
    let width = end + 2 * branches.len();
    if table.columns.len() != width || table.rows.iter().any(|r| r.len() != width) {
        return Err("The AC solution did not contain every voltage and current.".into());
    }
    let mut current = empty_table('I', branches);
    if !branches.is_empty() {
        table.columns.truncate(end);
        for row in &mut table.rows {
            let mut values = vec![row[0]];
            for pair in row[end..].as_chunks::<2>().0 {
                values.extend(magnitude_phase(pair[0], pair[1]));
            }
            current.rows.push(values);
            row.truncate(end);
        }
    }
    Ok((table, current))
}
