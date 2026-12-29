//! Analysis menu projection from two equally terminated differential ports.
use super::{Analyzer, Complex64, Netlist, Parameter};
use serde::Deserialize;
use tiara_simulation::simulator::Table;
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum NetworkMode {
    S,
    Z,
    Y,
    H,
    Impedance,
    Transmission,
    Reflection,
}

impl NetworkMode {
    #[must_use]
    pub const fn unit(self, index: usize) -> &'static str {
        match (self, index) {
            (Self::Z | Self::Impedance, _) | (Self::H, 0) => "Ω",
            (Self::Y, _) | (Self::H, 3) => "S",
            _ => "",
        }
    }

    fn entry(
        self,
        [s11, s12, s21, s22]: [Complex64; 4],
        index: usize,
        z0: f64,
    ) -> Result<Complex64, String> {
        let cross = s12 * s21;
        let plus = (1.0 + s11) * (1.0 + s22) - cross;
        let minus = (1.0 - s11) * (1.0 - s22) - cross;
        let first = (1.0 + s11) * (1.0 - s22) + cross;
        let second = (1.0 - s11) * (1.0 + s22) + cross;
        let (num, den) = match self {
            Self::S | Self::Reflection | Self::Transmission => {
                return Ok([s11, s12, s21, s22][index]);
            }
            Self::Z => ([first, 2.0 * s12, 2.0 * s21, second][index] * z0, minus),
            Self::Y => ([second, -2.0 * s12, -2.0 * s21, first][index] / z0, plus),
            Self::H => (
                [plus * z0, 2.0 * s12, -2.0 * s21, minus / z0][index],
                second,
            ),
            Self::Impedance => {
                let reflection = [s11, s22][index / 3];
                ((1.0 + reflection) * z0, 1.0 - reflection)
            }
        };
        if den.norm() <= 64.0 * f64::EPSILON || !(num / den).norm().is_finite() {
            return Err(format!(
                "Singular {self:?} parameter conversion. Check port returns and terminations."
            ));
        }
        Ok(num / den)
    }
}

type MatrixSample = (f64, [Complex64; 4]);

impl Analyzer {
    // Drive each required column once. The result is independent of the
    // recorder, its fixture calibration, display math and marker settings.
    fn scattering(
        &self,
        netlist: &Netlist,
        column: Option<usize>,
    ) -> Result<Vec<MatrixSample>, String> {
        let grid = self.settings.grid()?.hz;
        let mut matrix = vec![[Complex64::ZERO; 4]; grid.len()];
        for parameter in [Parameter::S11, Parameter::S22] {
            let source = parameter.source();
            if column.is_some_and(|index| index != source) {
                continue;
            }
            let samples = self.port_samples(netlist, parameter, &grid)?;
            for (row, [input, output]) in matrix.iter_mut().zip(samples) {
                let reflected = input - Complex64::ONE;
                if !reflected.norm().is_finite() || !output.norm().is_finite() {
                    return Err("Non-finite network response".into());
                }
                row[3 * source] = reflected;
                row[2 - source] = output;
            }
        }
        Ok(grid.into_iter().zip(matrix).collect())
    }

    /// Full two-port scattering data for Smith charts. Each row holds
    /// frequency in Hz followed by rectangular S11, S12, S21 and S22 pairs.
    ///
    /// # Errors
    /// Rejects invalid port bindings, unsupported networks or incomplete solves.
    pub fn smith_rows(&self, netlist: &Netlist) -> Result<Vec<Vec<f64>>, String> {
        Ok(self
            .scattering(netlist, None)?
            .into_iter()
            .map(|(hz, matrix)| {
                let mut row = Vec::with_capacity(9);
                row.push(hz);
                for value in matrix {
                    row.extend([value.re, value.im]);
                }
                row
            })
            .collect())
    }

    /// An independent analysis uses the actual port pairs, without consuming
    /// calibration or replacing the device's last recorded sweep.
    /// # Errors
    /// Rejects unavailable ports, invalid mode/entry pairs and singular conversions.
    pub fn network_response(
        &self,
        netlist: &Netlist,
        mode: NetworkMode,
        index: usize,
    ) -> Result<Table, String> {
        let diagonal = matches!(index, 0 | 3);
        if index > 3
            || (mode == NetworkMode::Transmission && diagonal)
            || (matches!(mode, NetworkMode::Impedance | NetworkMode::Reflection) && !diagonal)
        {
            return Err("Select a valid port pair for this network mode.".into());
        }
        let column = (!matches!(mode, NetworkMode::Z | NetworkMode::Y | NetworkMode::H))
            .then_some(index % 2);
        let matrix = self.scattering(netlist, column)?;
        let name = format!("{mode:?}{}{}", index / 2 + 1, index % 2 + 1);
        let mut result = Table {
            columns: vec![
                "frequency".into(),
                format!("H({name})"),
                format!("P({name})"),
            ],
            rows: Vec::new(),
        };
        for (hz, values) in matrix {
            let v = mode
                .entry(values, index, self.settings.reference_ohms)
                .map_err(|why| format!("{hz} Hz: {why}"))?;
            result.rows.push(vec![hz, v.norm(), v.arg().to_degrees()]);
        }
        Ok(result)
    }
}
