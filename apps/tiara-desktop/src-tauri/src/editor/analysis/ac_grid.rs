//! Exact frequency lists are already resolved by the caller. A SPICE DEC
//! directive would reinterpret the number of samples as points per decade.
use std::cell::OnceCell;

use super::{
    Netlist, Simulator, Table, TableAttempt, ac_solver, dc_solver, split_ac_nodal_samples,
};

pub(super) fn solve(
    deck: &Netlist,
    grid: &[f64],
    engine: &OnceCell<Option<Simulator>>,
) -> TableAttempt {
    let (result, external) = match ac_solver::ac_sweep_at(deck, grid) {
        Ok(table) => (Ok(table), false),
        Err(dc_solver::Error::Cancelled) => {
            (Err(tiara_simulation::parallel::Cancelled.into()), false)
        }
        Err(dc_solver::Error::PwlDomain(reason)) => (Err(reason), false),
        Err(error) if deck.programs.is_some() => (Err(error.to_string()), false),
        Err(error) => {
            let result = engine
                .get_or_init(Simulator::found)
                .as_ref()
                .ok_or_else(|| format!("{error}; no external simulator was found"))
                .and_then(|simulator| {
                    simulator
                        .run_ac_grid(deck, grid)
                        .map_err(|why| why.to_string())
                })
                .and_then(grid_voltages);
            (result, true)
        }
    };
    TableAttempt {
        result,
        dc_width: 0,
        external,
        voltage_solution_unavailable: false,
    }
}

fn grid_voltages(table: Table) -> Result<Table, String> {
    if super::ac_response::column_pairs(&table.columns, &table.rows).is_ok() {
        return Ok(table);
    }
    let mut voltages = Table {
        columns: Vec::new(),
        rows: Vec::with_capacity(table.rows.len()),
    };
    for row in table.rows {
        let point = Table {
            columns: table.columns.clone(),
            rows: vec![row],
        };
        let (point, _) = split_ac_nodal_samples(point)?;
        if voltages.columns.is_empty() {
            voltages.columns = point.columns;
        }
        voltages.rows.extend(point.rows);
    }
    Ok(voltages)
}
