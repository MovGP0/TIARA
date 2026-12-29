//! Two-port analyzer using the [DNA5000](https://www.rigol.com/intl/products/vector-network-analyzer/DNA5000.html)
//! trace workflow and TIARA's small-signal AC solver. Both ports have the
//! same real reference impedance. Normalize uses a measured trace. OSL and SOLT
//! estimate the simulated fixture errors separately.
mod fixture;
mod grid;
pub mod limits;
mod markers;
mod matrix;
mod processing;
pub use processing::{Extension, Math, Processing};
mod measure;
use fixture::{Calibration, Waves};
pub use fixture::{CalibrationStatus, Correction, Standard};
pub use grid::Segment;
pub use markers::{Direction, Marker, Search, Slope};
pub use matrix::NetworkMode;
pub use measure::Matching;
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

impl Parameter {
    const fn source(self) -> usize {
        match self {
            Self::S11 | Self::S21 | Self::Transfer => 0,
            Self::S12 | Self::S22 => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Format {
    Magnitude,
    Phase,
    Smith,
    Bode,
    Unwrapped,
    Delay,
    Polar,
    Swr,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
    #[serde(default)]
    pub segments: Vec<Segment>,
    #[serde(default = "default_aperture")]
    pub aperture: u32,
    #[serde(default)]
    pub reference_marker: Option<usize>,
    #[serde(default)]
    pub fixture: bool,
}

const fn default_aperture() -> u32 {
    11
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
            segments: vec![],
            aperture: default_aperture(),
            reference_marker: None,
            fixture: false,
        }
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
    pub band: usize,
    pub unwrapped_degrees: Option<f64>,
    pub delay_seconds: Option<f64>,
    pub aperture_hz: Option<f64>,
    pub matching: Option<Matching>,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Trace {
    pub points: Vec<Point>,
    pub markers: [Option<Point>; 2],
    pub calibrated: bool,
}

#[derive(Debug, Clone)]
pub struct Analyzer {
    connections: [Connection; 2],
    settings: Settings,
    trace: Option<Trace>,
    reference: Option<Vec<Complex64>>,
    markers: [Marker; 2],
    calibration: Calibration,
    processing: Processing,
    limits: limits::Limits,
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
            markers: [Marker::Normal; 2],
            calibration: Calibration::default(),
            processing: Processing::default(),
            limits: limits::Limits::default(),
        })
    }

    #[must_use]
    pub const fn connections(&self) -> &[Connection; 2] {
        &self.connections
    }
    #[must_use]
    pub fn settings(&self) -> Settings {
        self.settings.clone()
    }
    #[must_use]
    pub const fn trace(&self) -> Option<&Trace> {
        self.trace.as_ref()
    }

    pub fn reset(&mut self) {
        self.calibration = Calibration::default();
        self.processing.extensions = [Extension::default(); 2];
        self.clear_response();
    }

    fn clear_response(&mut self) {
        self.markers = [Marker::Normal; 2];
        self.reference = None;
        self.processing = Processing {
            extensions: self.processing.extensions,
            ..Processing::default()
        };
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
        if settings.reference_ohms.to_bits() != self.settings.reference_ohms.to_bits()
            || settings.fixture != self.settings.fixture
            || settings.grid()? != self.settings.grid()?
        {
            self.reset();
        } else if settings.parameter != self.settings.parameter {
            self.clear_response();
            if self
                .calibration
                .active
                .is_some_and(|method| !method.supports(settings.parameter))
            {
                self.apply(None)?;
            }
        } else {
            for (i, hz) in settings.markers_hz.iter().enumerate() {
                if hz.to_bits() != self.settings.markers_hz[i].to_bits() {
                    self.markers[i] = Marker::Normal;
                }
            }
        }
        self.limits.transition(settings.format);
        self.settings = settings;
        if let Some(memory) = &mut self.processing.memory {
            measure::derive(memory, self.settings.aperture as usize);
        }
        if let Some(trace) = &mut self.trace {
            measure::derive(&mut trace.points, self.settings.aperture as usize);
            trace.place(&self.markers, &mut self.settings.markers_hz);
        }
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
        if self.processing.math != Math::Off {
            return Err("Turn off trace math before normalizing.".into());
        }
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
        if let Err(why) = self.refresh() {
            self.reference = None;
            return Err(why);
        }
        Ok(())
    }

    /// Solve the selected scattering parameter or loaded voltage transfer.
    ///
    /// # Errors
    /// Rejects powered or unsupported networks, incomplete wiring and singular
    /// solves. On failure the preceding sweep remains available.
    pub fn sweep(&mut self, netlist: &Netlist) -> Result<(), String> {
        let settings = &self.settings;
        let grid::Grid { hz: grid, bands } = settings.grid()?;
        let source = settings.parameter.source();
        let samples = self.port_samples(netlist, settings.parameter, &grid)?;
        let mut points = Vec::with_capacity(grid.len());
        for (i, [input, output]) in samples.into_iter().enumerate() {
            points.push(self.correct(i, grid[i], bands[i], source, input, output)?);
        }
        let old = std::mem::replace(&mut self.processing.raw, points);
        if let Err(why) = self.refresh() {
            self.processing.raw = old;
            return Err(why);
        }
        Ok(())
    }

    // Both terminal voltages come from the same solve. Keep the driven
    // voltage intact for transfer measurements, including near a short.
    fn port_samples(
        &self,
        netlist: &Netlist,
        parameter: Parameter,
        grid: &[f64],
    ) -> Result<Vec<[Complex64; 2]>, String> {
        let settings = &self.settings;
        ImpedanceNetwork::for_active_meter(netlist, grid[0]).map_err(|why| why.to_string())?;
        let source = parameter.source();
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
        if short[source] {
            if parameter == Parameter::Transfer {
                return Err("Shorted transfer input".into());
            }
            return Ok(vec![[Complex64::ZERO; 2]; grid.len()]);
        }
        let table = ac_sweep_at(&deck, grid).map_err(|why| why.to_string())?;
        if table.rows.len() != grid.len() {
            return Err("Incomplete network response.".into());
        }
        let currents = NodalCurrents::new();
        table
            .rows
            .iter()
            .map(|row| {
                let point = NodalPoint::new(
                    self.connections[0].channel().instrument.circuit,
                    &table.columns,
                    std::slice::from_ref(row),
                    &currents,
                )?;
                let input = phasor(&point, &self.connections[source])?;
                let output = if short[1 - source] {
                    Complex64::ZERO
                } else {
                    phasor(&point, &self.connections[1 - source])?
                };
                Ok([input, output])
            })
            .collect()
    }

    fn correct(
        &self,
        index: usize,
        hz: f64,
        band: usize,
        port: usize,
        input: Complex64,
        output: Complex64,
    ) -> Result<Point, String> {
        let mut waves = Waves {
            reflection: input - Complex64::ONE,
            transmission: output,
        };
        if self.settings.fixture {
            waves = self.calibration.read(port, index, hz, waves)?;
        }
        let value = match self.settings.parameter {
            Parameter::Transfer if input == Complex64::ZERO => {
                return Err("Zero transfer input".into());
            }
            Parameter::Transfer => output / input,
            Parameter::S11 | Parameter::S22 => waves.reflection,
            Parameter::S21 | Parameter::S12 => waves.transmission,
        };
        Point::new(hz, value, band, &self.settings)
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
