//! Single-frequency AC analysis of the current draft. Sweep directives
//! are validated during compilation but do not override the test frequency.
use super::{Diagnostic, Program};
use crate::{ac_solver, dc_solver};

#[derive(Debug)]
pub struct AcNodeVoltage {
    pub node: String,
    pub magnitude: f64,
    pub phase_degrees: f64,
}

fn circuit_error(why: &dc_solver::Error) -> Diagnostic {
    Diagnostic {
        bytes: 0..0,
        message: why.to_string(),
    }
}

impl AcNodeVoltage {
    fn new(name: &str, magnitude: f64, phase: f64) -> Result<Self, Diagnostic> {
        if !magnitude.is_finite() || magnitude < 0. || !phase.is_finite() {
            return Err(circuit_error(&dc_solver::Error::DoesNotSettle));
        }
        Ok(Self {
            node: name.into(),
            magnitude,
            phase_degrees: if magnitude == 0. { 0. } else { phase },
        })
    }
}

impl Program {
    /// Return phasor magnitudes and angles relative to ground at one frequency.
    ///
    /// # Errors
    /// Reject invalid frequencies, circuit errors or an incomplete solution.
    pub fn ac_nodal_voltages(mut self, frequency: f64) -> Result<Vec<AcNodeVoltage>, Diagnostic> {
        if !frequency.is_finite() || frequency <= 0. {
            return Err(Diagnostic {
                bytes: 0..0,
                message: "Frequency must be finite and positive.".into(),
            });
        }
        let nodes = Self::checked_nodes(&self.elements, true)?;
        if self.elements.iter().any(|e| e.model.is_some()) {
            let parts = self.device_parts()?;
            let circuit = self.bound_circuit(&parts, false)?;
            let sources =
                ac_solver::named_drives(self.device_cards()?).map_err(|why| circuit_error(&why))?;
            let point = circuit
                .ac(frequency, &sources)
                .map_err(|e| self.solve_error(&e))?;
            return nodes
                .values()
                .map(|&name| {
                    let v = point.voltage(name).map_err(|e| self.solve_error(&e))?;
                    AcNodeVoltage::new(name, v.re.hypot(v.im), v.im.atan2(v.re).to_degrees())
                })
                .collect();
        }

        // Retain TIARA's AC-only fallback for networks without a DC path.
        self.netlist.lines.truncate(self.elements.len());
        let table =
            ac_solver::ac_nodal(&self.netlist, frequency).map_err(|why| circuit_error(&why))?;
        let missing = || Diagnostic {
            bytes: 0..0,
            message: "The AC solution did not contain every node voltage.".into(),
        };
        let [values] = table.rows.as_slice() else {
            return Err(missing());
        };
        if values.len() != table.columns.len()
            || !values.iter().all(|v| v.is_finite())
            || values.first().map(|f| f.to_bits()) != Some(frequency.to_bits())
        {
            return Err(missing());
        }
        let columns: std::collections::BTreeMap<_, _> = table
            .columns
            .iter()
            .zip(values)
            .map(|(key, &value)| (key.as_str(), value))
            .collect();
        nodes
            .values()
            .map(|&name| {
                let value = |kind| {
                    columns
                        .get(format!("{kind}({name})").as_str())
                        .copied()
                        .ok_or_else(missing)
                };
                AcNodeVoltage::new(name, value('V')?, value('P')?)
            })
            .collect()
    }
}
