//! Two-port analyzer using the [DNA5000](https://www.rigol.com/intl/products/vector-network-analyzer/DNA5000.html)
//! trace workflow and TIARA's small-signal AC solver. Both ports have the
//! same real reference impedance. Calibration is complex response normalization
//! against a measured reference trace, without a fixture error model.

mod matrix;
pub use matrix::NetworkMode;
use num_complex::Complex64;
use serde::{Deserialize, Serialize};
use tiara_circuit::spice_netlist::Netlist;
use tiara_simulation::{
    ac_solver::{ImpedanceNetwork, ac_sweep_at},
    instrument::{Connection, NodalCurrents, NodalPoint, PointReading, Port},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Parameter {
    S11,
    S21,
    S12,
    S22,
    Transfer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Format {
    Magnitude,
    Phase,
    Smith,
    Bode,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Settings {
    pub start_hz: f64,
    pub stop_hz: f64,
    pub points: u32,
    pub logarithmic: bool,
    pub reference_ohms: f64,
    pub parameter: Parameter,
    pub format: Format,
    pub markers_hz: [f64; 2],
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            start_hz: 1000.0,
            stop_hz: 1e6,
            points: 201,
            logarithmic: true,
            reference_ohms: 50.0,
            parameter: Parameter::S21,
            format: Format::Magnitude,
            markers_hz: [1e4, 1e5],
        }
    }
}

impl Settings {
    /// # Errors
    /// Invalid sweep limits and nonpositive reference impedances are refused.
    pub fn validate(&self) -> Result<(), String> {
        if !(self.start_hz > 0.0
            && self.start_hz < self.stop_hz
            && self.stop_hz <= 4.5e9
            && (2..=1601).contains(&self.points)
            && (1.0..=1e6).contains(&self.reference_ohms)
            && self
                .markers_hz
                .iter()
                .all(|hz| hz.is_finite() && *hz >= 0.0))
        {
            return Err("Invalid network analyzer sweep, reference impedance or markers".into());
        }
        Ok(())
    }

    fn grid(self) -> Vec<f64> {
        (0..self.points)
            .map(|i| {
                if i == 0 {
                    return self.start_hz;
                }
                if i == self.points - 1 {
                    return self.stop_hz;
                }
                let fraction = f64::from(i) / f64::from(self.points - 1);
                let interpolate = |a: f64, b: f64| (b - a).mul_add(fraction, a);
                if self.logarithmic {
                    interpolate(self.start_hz.ln(), self.stop_hz.ln()).exp()
                } else {
                    interpolate(self.start_hz, self.stop_hz)
                }
            })
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Point {
    pub frequency_hz: f64,
    pub real: f64,
    pub imaginary: f64,
    pub magnitude: f64,
    pub db: Option<f64>,
    pub phase_degrees: Option<f64>,
}

impl Point {
    fn new(frequency_hz: f64, value: Complex64) -> Result<Self, String> {
        let magnitude = value.norm();
        if !magnitude.is_finite() {
            return Err("Non-finite network response".into());
        }
        Ok(Self {
            frequency_hz,
            real: value.re,
            imaginary: value.im,
            magnitude,
            db: (magnitude > 0.0).then(|| 20.0 * magnitude.log10()),
            phase_degrees: (magnitude > 0.0).then(|| value.arg().to_degrees()),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Trace {
    pub points: Vec<Point>,
    pub markers: [Point; 2],
    pub calibrated: bool,
}

impl Trace {
    fn place(&mut self, markers: [f64; 2]) {
        self.markers = markers.map(|hz| {
            self.points
                .iter()
                .copied()
                .min_by(|a, b| {
                    (a.frequency_hz - hz)
                        .abs()
                        .total_cmp(&(b.frequency_hz - hz).abs())
                })
                .unwrap_or(self.points[0])
        });
    }
}

#[derive(Debug, Clone)]
pub struct Analyzer {
    connections: [Connection; 2],
    settings: Settings,
    trace: Option<Trace>,
    reference: Option<Vec<Complex64>>,
}

impl Analyzer {
    /// # Errors
    /// Both differential ports must belong to one instrument.
    pub fn new(connections: [Connection; 2]) -> Result<Self, String> {
        if connections[0].channel() == connections[1].channel()
            || connections[0].channel().instrument != connections[1].channel().instrument
            || connections
                .iter()
                .any(|c| !matches!(c.port(), Port::Terminals(_)))
        {
            return Err("Bind two separate terminal pairs on this analyzer".into());
        }
        Ok(Self {
            connections,
            settings: Settings::default(),
            trace: None,
            reference: None,
        })
    }

    #[must_use]
    pub const fn connections(&self) -> &[Connection; 2] {
        &self.connections
    }
    #[must_use]
    pub const fn settings(&self) -> Settings {
        self.settings
    }
    #[must_use]
    pub const fn trace(&self) -> Option<&Trace> {
        self.trace.as_ref()
    }

    pub fn reset(&mut self) {
        self.reference = None;
        self.trace = None;
    }

    /// # Errors
    /// Rewiring must preserve the instrument. A new fixture loses calibration.
    pub fn reconnect(&mut self, connections: [Connection; 2]) -> Result<(), String> {
        if self.connections[0].channel().instrument != connections[0].channel().instrument {
            return Err("Foreign analyzer ports".into());
        }
        self.connections = Self::new(connections)?.connections;
        self.reset();
        Ok(())
    }

    /// # Errors
    /// Rejects invalid settings. Display and marker changes preserve calibration.
    pub fn configure(&mut self, settings: Settings) -> Result<(), String> {
        settings.validate()?;
        let display = Settings {
            format: settings.format,
            markers_hz: settings.markers_hz,
            ..self.settings
        };
        if settings != display {
            self.reset();
        } else if let Some(trace) = &mut self.trace {
            trace.place(settings.markers_hz);
        }
        self.settings = settings;
        Ok(())
    }

    /// Store the current uncorrected complex trace as a unity reference.
    ///
    /// # Errors
    /// Refuses missing, already normalized or singular reference traces.
    pub fn calibrate(&mut self) -> Result<(), String> {
        let trace = self
            .trace
            .as_mut()
            .ok_or("Sweep the reference fixture first")?;
        if trace.calibrated || trace.points.iter().any(|p| p.magnitude <= f64::EPSILON) {
            return Err(
                "Reset calibration and measure a nonzero reference at every frequency".into(),
            );
        }
        self.reference = Some(
            trace
                .points
                .iter()
                .map(|p| Complex64::new(p.real, p.imaginary))
                .collect(),
        );
        for p in &mut trace.points {
            *p = Point::new(p.frequency_hz, Complex64::ONE)?;
        }
        trace.calibrated = true;
        trace.place(self.settings.markers_hz);
        Ok(())
    }

    /// Solve the selected scattering parameter or loaded voltage transfer.
    ///
    /// # Errors
    /// Rejects powered or unsupported networks, incomplete wiring and singular
    /// solves. On failure the preceding sweep remains available.
    pub fn sweep(&mut self, netlist: &Netlist) -> Result<(), String> {
        let settings = self.settings;
        let grid = settings.grid();
        ImpedanceNetwork::for_active_meter(netlist, grid[0]).map_err(|why| why.to_string())?;
        let (source, receiver) = match settings.parameter {
            Parameter::S11 => (0, 0),
            Parameter::S21 | Parameter::Transfer => (0, 1),
            Parameter::S12 => (1, 0),
            Parameter::S22 => (1, 1),
        };
        let mut deck = netlist.clone();
        let mut short = [false; 2];
        // A Norton source of 2/Z0 A into its shunt launches a unit incident
        // voltage. The driven port measures 1+Sii and the other measures Sji.
        for (i, c) in self.connections.iter().enumerate() {
            let Port::Terminals([Some(hi), Some(lo)]) = c.port() else {
                return Err("Connect both analyzer ports".into());
            };
            short[i] = hi == lo;
            if !short[i] {
                deck.lines
                    .push(format!("Rport{i} {hi} {lo} {}", settings.reference_ohms));
                if i == source {
                    deck.lines.push(format!(
                        "Iport{i} {lo} {hi} AC {}",
                        2.0 / settings.reference_ohms
                    ));
                }
            }
        }
        let mut points = Vec::with_capacity(grid.len());
        if short[source] || short[receiver] {
            if settings.parameter == Parameter::Transfer && short[source] {
                return Err("Shorted transfer input".into());
            }
            let value = if source == receiver {
                -Complex64::ONE
            } else {
                Complex64::ZERO
            };
            for (i, hz) in grid.into_iter().enumerate() {
                points.push(self.correct(i, hz, value)?);
            }
        } else {
            let table = ac_sweep_at(&deck, &grid).map_err(|why| why.to_string())?;
            let currents = NodalCurrents::new();
            for (i, row) in table.rows.iter().enumerate() {
                let point = NodalPoint::new(
                    self.connections[0].channel().instrument.circuit,
                    &table.columns,
                    std::slice::from_ref(row),
                    &currents,
                )?;
                let output = phasor(&point, &self.connections[receiver])?;
                let value = if settings.parameter == Parameter::Transfer {
                    let input = phasor(&point, &self.connections[source])?;
                    if input == Complex64::ZERO {
                        return Err("Zero transfer input".into());
                    }
                    output / input
                } else if source == receiver {
                    output - Complex64::ONE
                } else {
                    output
                };
                points.push(self.correct(i, grid[i], value)?);
            }
        }
        let first = *points.first().ok_or("Missing network response")?;
        let mut trace = Trace {
            points,
            markers: [first; 2],
            calibrated: self.reference.is_some(),
        };
        trace.place(settings.markers_hz);
        self.trace = Some(trace);
        Ok(())
    }

    fn correct(&self, index: usize, hz: f64, value: Complex64) -> Result<Point, String> {
        Point::new(
            hz,
            self.reference
                .as_ref()
                .map_or(value, |reference| value / reference[index]),
        )
    }
}

fn phasor(point: &NodalPoint<'_>, connection: &Connection) -> Result<Complex64, String> {
    match point.read(connection)? {
        PointReading::AcVolts { rms: (re, im), .. } => Ok(Complex64::new(re, im)),
        _ => Err("Missing network port phasor".into()),
    }
}

#[cfg(test)]
mod tests;
