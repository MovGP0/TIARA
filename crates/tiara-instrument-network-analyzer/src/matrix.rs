//! Analysis menu projection from two equally terminated differential ports.
use super::{Analyzer, Complex64, Netlist, Parameter, Point};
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

impl Analyzer {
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
        let mut instrument = Self::new(self.connections.clone())?;
        let mut matrix = vec![[Complex64::ZERO; 4]; self.settings.grid()?.hz.len()];
        let mut axis = vec![0.0; matrix.len()];
        for (i, parameter) in [
            Parameter::S11,
            Parameter::S12,
            Parameter::S21,
            Parameter::S22,
        ]
        .into_iter()
        .enumerate()
        {
            if i != index && !matches!(mode, NetworkMode::Z | NetworkMode::Y | NetworkMode::H) {
                continue;
            }
            instrument.configure(super::Settings {
                parameter,
                format: super::Format::Magnitude,
                fixture: false,
                ..self.settings.clone()
            })?;
            instrument.sweep(netlist)?;
            let trace = instrument.trace().ok_or("Missing network sweep.")?;
            for (
                (f, row),
                &Point {
                    frequency_hz,
                    real,
                    imaginary,
                    ..
                },
            ) in axis.iter_mut().zip(&mut matrix).zip(&trace.points)
            {
                row[i] = Complex64::new(real, imaginary);
                *f = frequency_hz;
            }
        }
        let name = format!("{mode:?}{}{}", index / 2 + 1, index % 2 + 1);
        let mut result = Table {
            columns: vec![
                "frequency".into(),
                format!("H({name})"),
                format!("P({name})"),
            ],
            rows: Vec::new(),
        };
        for (hz, values) in axis.into_iter().zip(matrix) {
            let v = mode
                .entry(values, index, self.settings.reference_ohms)
                .map_err(|why| format!("{hz} Hz: {why}"))?;
            result.rows.push(vec![hz, v.norm(), v.arg().to_degrees()]);
        }
        Ok(result)
    }
}
