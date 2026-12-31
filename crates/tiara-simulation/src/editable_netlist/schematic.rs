//! Share the editor's verified device model binding with schematic analyses.
//! Keep schematic source order, DC current ordinals and rectangular AC branch
//! currents, which are also used by meters and the phasor diagram.
use super::{Diagnostic, Program};
use crate::{ac_solver, dc_solver::Error, simulator::Table, spice_netlist::Netlist};

fn invalid(why: Diagnostic) -> Error {
    Error::Beyond(why.message)
}

pub fn schematic_models(netlist: &Netlist) -> Result<Option<Program>, Error> {
    let names = || {
        netlist
            .lines
            .iter()
            .filter_map(|line| line.split_whitespace().next())
    };
    if !netlist.wanting.is_empty()
        || !names().any(|name| name.starts_with(['D', 'd', 'Q', 'q', 'J', 'j', 'M', 'm']))
        || !names().any(|name| {
            name.eq_ignore_ascii_case(".MODEL") || name.eq_ignore_ascii_case(".INCLUDE")
        })
    {
        return Ok(None);
    }
    // Only the catalogue's captured include prefix may be expanded. The
    // compiler has no access to arbitrary paths mentioned by an input deck.
    let mut snapshot = netlist.clone();
    snapshot.asking = None;
    snapshot.title = "TIARA schematic".into();
    let text = snapshot.simulator_text().map_err(Error::Beyond)?;
    super::compile(&text).map(Some).map_err(invalid)
}

impl Program {
    pub(crate) fn schematic_bias(&self, measure_coils: bool) -> Result<Table, Error> {
        let nodes = Self::checked_nodes(&self.elements, false).map_err(invalid)?;
        let parts = self.device_parts().map_err(invalid)?;
        let circuit = self.bound_circuit(&parts, true).map_err(invalid)?;
        let point = circuit.op()?;
        let mut columns = Vec::new();
        let mut row = Vec::new();
        for &name in nodes.values() {
            columns.push(format!("V({name})"));
            row.push(point.voltage(name)?);
        }
        for (index, name) in ac_solver::voltage_branches(&self.netlist).enumerate() {
            columns.push(format!("I(V{})", index + 1));
            row.push(point.current(name)?);
        }
        if measure_coils {
            for (index, name) in crate::dc_solver::winding_names(&self.netlist).enumerate() {
                columns.push(format!("I(L{})", index + 1));
                row.push(point.current(name)?);
            }
        }
        Ok(Table {
            columns,
            rows: vec![row],
        })
    }

    pub(crate) fn schematic_ac(
        &self,
        grid: &[f64],
        include_currents: bool,
    ) -> Result<Table, Error> {
        let nodes = Self::checked_nodes(&self.elements, true).map_err(invalid)?;
        let parts = self.device_parts().map_err(invalid)?;
        let circuit = self.bound_circuit(&parts, false).map_err(invalid)?;
        let drives = ac_solver::named_drives(self.device_cards().map_err(invalid)?)?;
        let mut columns = vec!["frequency".into()];
        for &name in nodes.values() {
            columns.extend([format!("V({name})"), format!("P({name})")]);
        }
        let mut branches = Vec::new();
        if include_currents {
            for name in ac_solver::voltage_branches(&self.netlist) {
                columns.extend([format!("Re(I({name}))"), format!("Im(I({name}))")]);
                branches.push(name);
            }
        }
        crate::dc_solver::check_table_size("AC", grid.len(), columns.len())?;
        let rows = crate::parallel::map_ordered(grid, |frequency| -> Result<_, Error> {
            let point = circuit.ac(frequency, &drives)?;
            let mut row = Vec::with_capacity(columns.len());
            row.push(frequency);
            for &name in nodes.values() {
                let voltage = point.voltage(name)?;
                row.extend([voltage.norm(), voltage.arg().to_degrees()]);
            }
            for name in &branches {
                let current = point.current(name)?;
                row.extend([current.re, current.im]);
            }
            Ok(row)
        })?;
        Ok(Table { columns, rows })
    }
}
