//! Small-signal Noise Analysis settings, circuit bindings and spectra.

use serde::{Deserialize, Serialize};

use crate::ac_response::{Curve, Plot};
use crate::ac_solver::thermal_spectra;
use crate::analysis_request::AcTransferSettings;
use crate::schematic_document::Document;
use crate::simulator::{Simulator, Table};
use crate::spice_netlist::{self, Netlist, VoltageOutput};

#[path = "noise_external.rs"]
mod external;
#[path = "noise_source.rs"]
mod source;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NoiseDiagram {
    Output,
    Input,
    Total,
    SignalToNoise,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NoiseSettings {
    pub start_frequency: String,
    pub end_frequency: String,
    pub points: String,
    pub signal_amplitude: String,
    pub diagrams: Vec<NoiseDiagram>,
}

impl Default for NoiseSettings {
    fn default() -> Self {
        let ac = AcTransferSettings::default();
        Self {
            start_frequency: ac.start_frequency,
            end_frequency: ac.end_frequency,
            points: ac.points,
            signal_amplitude: "1m".into(),
            diagrams: vec![NoiseDiagram::Output],
        }
    }
}

impl NoiseSettings {
    /// Validates all controls before accepting the Noise Analysis dialog.
    ///
    /// # Errors
    /// Reports malformed values and invalid or indistinguishable frequency ranges.
    pub fn validate(&self) -> Result<(), String> {
        self.frequencies()?;
        self.signal()?;
        Ok(())
    }

    /// Reads the signal amplitude for the signal-to-noise view.
    ///
    /// # Errors
    /// Refuses unrepresentable or malformed amplitude text.
    pub fn signal(&self) -> Result<f64, String> {
        number("S/N signal amplitude", &self.signal_amplitude)
    }

    fn frequencies(&self) -> Result<Vec<f64>, String> {
        let start = number("Start frequency", &self.start_frequency)?;
        let stop = number("End frequency", &self.end_frequency)?;
        let intervals = self
            .points
            .trim()
            .parse::<u16>()
            .ok()
            .filter(|count| *count > 0)
            .ok_or("Number of points must be an integer between 1 and 65535.")?;
        if start <= 0.0 || stop <= start {
            return Err("End frequency must be greater than a positive start frequency.".into());
        }
        // FUN_014F5850 calls FUN_017C58F0 with a logarithmic interval count
        // and visits indices 0 through that count, including both endpoints.
        let start_log = start.ln();
        let delta = (stop.ln() - start_log) / f64::from(intervals);
        let frequencies: Vec<_> = std::iter::once(start)
            .chain((1..intervals).map(|index| delta.mul_add(f64::from(index), start_log).exp()))
            .chain(std::iter::once(stop))
            .collect();
        if frequencies.windows(2).any(|pair| pair[0] >= pair[1]) {
            return Err("The requested noise frequencies cannot be distinguished.".into());
        }
        Ok(frequencies)
    }
}

fn number(label: &str, text: &str) -> Result<f64, String> {
    (text.len() <= 256)
        .then(|| crate::expression::evaluate(text).ok())
        .flatten()
        .filter(|value| value.abs() <= 1e50)
        .ok_or_else(|| format!("{label} must be a number between -1e50 and 1e50."))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoiseInputKind {
    Voltage,
    Current,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoiseInput {
    pub name: String,
    pub kind: NoiseInputKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoiseChannel {
    pub name: String,
    /// Noise amplitude spectral density at the voltage output, in V/√Hz.
    pub output_density: Vec<f64>,
    /// Input-referred amplitude spectral density, in V/√Hz or A/√Hz.
    pub input_density: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoiseSpectra {
    pub input: NoiseInput,
    pub frequencies: Vec<f64>,
    pub channels: Vec<NoiseChannel>,
}

pub struct NoiseView {
    pub diagram: NoiseDiagram,
    pub plot: Plot,
    pub table: Table,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoiseSample {
    pub frequency_hz: f64,
    pub output_density: f64,
    pub input_density: f64,
    pub total_rms: f64,
}

#[derive(Debug)]
pub struct NoiseResultChannel {
    pub name: String,
    pub samples: Vec<NoiseSample>,
}

#[derive(Debug)]
pub struct NoiseResult {
    pub input_kind: NoiseInputKind,
    pub signal_amplitude: f64,
    pub channels: Vec<NoiseResultChannel>,
}

impl NoiseDiagram {
    const ORDER: [Self; 4] = [Self::Output, Self::Input, Self::Total, Self::SignalToNoise];

    const fn labels(
        self,
        input_kind: NoiseInputKind,
    ) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Output => ("Output Noise", "Output noise [V/√Hz]", "V/√Hz"),
            Self::Input => match input_kind {
                NoiseInputKind::Voltage => ("Input Noise", "Input noise [V/√Hz]", "V/√Hz"),
                NoiseInputKind::Current => ("Input Noise", "Input noise [A/√Hz]", "A/√Hz"),
            },
            Self::Total => ("Total Noise", "Total noise [V]", "V"),
            Self::SignalToNoise => ("Signal to Noise", "Signal to Noise [dB]", "dB"),
        }
    }

    /// Reads the quantity displayed by this Noise Analysis curve.
    #[must_use]
    pub fn value(self, sample: NoiseSample, signal_amplitude: f64) -> f64 {
        match self {
            Self::Output => sample.output_density,
            Self::Input => sample.input_density,
            Self::Total => sample.total_rms,
            Self::SignalToNoise => signal_to_noise(signal_amplitude, sample.total_rms),
        }
    }
}

impl NoiseSpectra {
    /// Retains every noise quantity and integrates the output power once.
    ///
    /// # Errors
    /// Refuses malformed spectra and non-finite cumulative noise.
    pub fn summarize(&self, signal_amplitude: f64) -> Result<NoiseResult, String> {
        if !signal_amplitude.is_finite()
            || self.frequencies.is_empty()
            || self
                .frequencies
                .iter()
                .any(|frequency| !frequency.is_finite() || *frequency <= 0.0)
            || self.frequencies.windows(2).any(|pair| pair[0] >= pair[1])
            || self.channels.is_empty()
            || self.channels.iter().any(|channel| {
                [&channel.output_density, &channel.input_density]
                    .into_iter()
                    .any(|density| {
                        density.len() != self.frequencies.len()
                            || density
                                .iter()
                                .any(|value| !value.is_finite() || *value < 0.0)
                    })
            })
        {
            return Err("The noise spectra or signal amplitude are invalid.".into());
        }
        let channels = self
            .channels
            .iter()
            .map(|channel| {
                let total = integrated_output(&self.frequencies, &channel.output_density)?;
                let samples = self
                    .frequencies
                    .iter()
                    .zip(&channel.output_density)
                    .zip(&channel.input_density)
                    .zip(total)
                    .map(
                        |(((&frequency_hz, &output_density), &input_density), total_rms)| {
                            NoiseSample {
                                frequency_hz,
                                output_density,
                                input_density,
                                total_rms,
                            }
                        },
                    )
                    .collect();
                Ok(NoiseResultChannel {
                    name: channel.name.clone(),
                    samples,
                })
            })
            .collect::<Result<_, String>>()?;
        Ok(NoiseResult {
            input_kind: self.input.kind,
            signal_amplitude,
            channels,
        })
    }
}

impl NoiseResult {
    /// Projects the selected diagrams in the order used by TINA.
    #[must_use]
    pub fn views(&self, diagrams: &[NoiseDiagram]) -> Vec<NoiseView> {
        NoiseDiagram::ORDER
            .into_iter()
            .filter(|diagram| diagrams.contains(diagram))
            .map(|diagram| self.view(diagram))
            .collect()
    }

    fn view(&self, diagram: NoiseDiagram) -> NoiseView {
        const FREQUENCY_LABEL: &str = "Frequency [Hz]";
        let (title, y_label, units) = diagram.labels(self.input_kind);
        let mut columns = vec![FREQUENCY_LABEL.into()];
        let mut rows: Vec<_> = self
            .channels
            .first()
            .into_iter()
            .flat_map(|channel| &channel.samples)
            .map(|sample| vec![sample.frequency_hz])
            .collect();
        let mut curves = Vec::new();
        for channel in &self.channels {
            columns.push(format!("{} [{units}]", channel.name));
            let mut points = Vec::with_capacity(rows.len());
            for (row, &sample) in rows.iter_mut().zip(&channel.samples) {
                let value = diagram.value(sample, self.signal_amplitude);
                row.push(value);
                points.push(Some([sample.frequency_hz, value]));
            }
            curves.push(Curve {
                name: channel.name.clone(),
                points,
            });
        }
        NoiseView {
            diagram,
            plot: Plot {
                title,
                x_label: FREQUENCY_LABEL,
                y_label,
                logarithmic: true,
                logarithmic_y: false,
                curves,
            },
            table: Table { columns, rows },
        }
    }
}

fn integrated_output(frequencies: &[f64], output: &[f64]) -> Result<Vec<f64>, String> {
    // FUN_01CC5030 accumulates output power using the adjacent frequency step
    // from FUN_01CC4F60 and the trapezoid in FUN_00C43C00.
    let mut total = Vec::with_capacity(frequencies.len());
    total.push(0.0);
    let mut power = 0.0;
    for (frequency, density) in frequencies.windows(2).zip(output.windows(2)) {
        let width = frequency[1] - frequency[0];
        let squared = density[0].mul_add(density[0], density[1] * density[1]);
        power = (width * 0.5).mul_add(squared, power);
        if !power.is_finite() {
            return Err("Integrated output noise exceeds the finite power range.".into());
        }
        total.push(power.sqrt());
    }
    Ok(total)
}

fn signal_to_noise(signal: f64, rms: f64) -> f64 {
    // FUN_01CCA8E0 reads the cumulative output field. Subtract logarithms
    // to avoid overflowing the amplitude ratio for finite positive values.
    if rms <= 0.0 {
        -100.0
    } else if signal <= 0.0 {
        100.0
    } else {
        20.0 * (signal.log10() - rms.log10())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoiseEngine {
    BuiltIn,
    External,
}

#[derive(Debug, Clone)]
pub struct PreparedNoise {
    deck: Netlist,
    input: NoiseInput,
    outputs: Vec<VoltageOutput>,
    frequencies: Vec<f64>,
}

impl PreparedNoise {
    /// Resolves Noise Analysis inputs and voltage measurements on a schematic.
    ///
    /// # Errors
    /// Names missing or ambiguous bindings and unsupported circuit data.
    pub fn from_schematic(document: &Document, settings: &NoiseSettings) -> Result<Self, String> {
        let outputs = spice_netlist::voltage_outputs(document)?;
        Self::from_netlist(
            spice_netlist::of(document, "TIARA Noise Analysis"),
            None,
            outputs,
            settings,
        )
    }

    /// Stages a circuit and an optional explicitly selected independent input.
    ///
    /// # Errors
    /// Names invalid analysis settings, probes and source selections.
    pub fn from_netlist(
        mut deck: Netlist,
        input_name: Option<&str>,
        outputs: Vec<VoltageOutput>,
        settings: &NoiseSettings,
    ) -> Result<Self, String> {
        let frequencies = settings.frequencies()?;
        settings.signal()?;
        if !deck.wanting.is_empty() {
            return Err(deck.wanting.join("\n"));
        }
        if deck.lines.iter().any(|line| {
            line.split_whitespace().next().is_some_and(|card| {
                card.eq_ignore_ascii_case(".NOISE") || card.eq_ignore_ascii_case(".END")
            })
        }) {
            return Err("Supply the circuit without an embedded .NOISE or .END card.".into());
        }
        if outputs.is_empty() {
            return Err(
                "Noise Analysis needs a connected output marker, voltage pin, or voltmeter.".into(),
            );
        }
        for output in &outputs {
            if (output.node == spice_netlist::GROUND && output.reference == spice_netlist::GROUND)
                || !spice_token(&output.node)
                || !spice_token(&output.reference)
            {
                return Err(format!(
                    "{} needs valid output nodes, including a non-ground node.",
                    output.name
                ));
            }
        }
        if outputs.len().saturating_mul(frequencies.len()) > 1_000_000 {
            return Err("Select fewer Noise Analysis outputs or frequency points.".into());
        }
        let input = noise_input(&deck, input_name)?;
        deck.asking = None;
        Ok(Self {
            deck,
            input,
            outputs,
            frequencies,
        })
    }

    /// Uses the built-in passive circuit solver or the configured external simulator.
    ///
    /// # Errors
    /// Reports the unsupported model or solver error and missing backend.
    pub fn run(&self) -> Result<(NoiseEngine, NoiseSpectra), String> {
        match thermal_spectra(&self.deck, &self.input, &self.outputs, &self.frequencies) {
            Ok(channels) => Ok((NoiseEngine::BuiltIn, self.spectra(channels))),
            Err(reason) => {
                let simulator = Simulator::found().ok_or_else(|| {
                    format!("Noise Analysis cannot run on the built-in solver: {reason}. No external simulator was found.")
                })?;
                self.run_external(&simulator)
                    .map(|spectra| (NoiseEngine::External, spectra))
            }
        }
    }

    /// Runs the exact frequency grid per output through the standard CLI adapter.
    ///
    /// # Errors
    /// Names the output whose run or result decoding failed.
    pub fn run_external(&self, simulator: &Simulator) -> Result<NoiseSpectra, String> {
        // RSpice uses the normal AC solution for input referral. Match the
        // built-in unit transfer by driving only the selected source.
        let deck = source::with_unit_noise_input(&self.deck, &self.input.name);
        let channels = self
            .outputs
            .iter()
            .map(|output| {
                external::channel(
                    simulator,
                    &deck,
                    &self.input.name,
                    output,
                    &self.frequencies,
                )
                .map_err(|reason| format!("Noise Analysis for {}: {reason}", output.name))
            })
            .collect::<Result<_, _>>()?;
        Ok(self.spectra(channels))
    }

    fn spectra(&self, channels: Vec<NoiseChannel>) -> NoiseSpectra {
        NoiseSpectra {
            input: self.input.clone(),
            frequencies: self.frequencies.clone(),
            channels,
        }
    }
}

fn spice_token(value: &str) -> bool {
    !value.is_empty()
        && value.bytes().all(|byte| {
            byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b':' | b'$' | b'-')
        })
}

fn noise_input(deck: &Netlist, requested: Option<&str>) -> Result<NoiseInput, String> {
    let candidates: Vec<_> = deck
        .lines
        .iter()
        .filter_map(|line| {
            let name = line.split_whitespace().next()?;
            let kind = match name.as_bytes().first().map(u8::to_ascii_uppercase) {
                Some(b'V') => NoiseInputKind::Voltage,
                Some(b'I') => NoiseInputKind::Current,
                _ => return None,
            };
            Some((
                line,
                NoiseInput {
                    name: name.into(),
                    kind,
                },
            ))
        })
        .collect();
    let inputs: Vec<_> = candidates
        .iter()
        .filter(|(line, input)| match requested {
            Some(requested) => input.name.eq_ignore_ascii_case(requested),
            None if candidates.len() > 1 => {
                line.split_whitespace().skip(3).any(|word| {
                    word.split('=')
                        .next()
                        .is_some_and(|keyword| keyword.eq_ignore_ascii_case("AC"))
                }) && crate::independent_source::read(line)
                    .is_ok_and(|value| value.magnitude != 0.0)
            }
            None => true,
        })
        .collect();
    match (inputs.as_slice(), requested) {
        ([(_, input)], _)
            if spice_token(&input.name)
                && candidates
                    .iter()
                    .filter(|(_, other)| other.name.eq_ignore_ascii_case(&input.name))
                    .count()
                    == 1 =>
        {
            Ok(input.clone())
        }
        (_, Some(name)) => Err(format!(
            "{name} must name one available independent voltage or current source."
        )),
        (_, None) if candidates.is_empty() => {
            Err("Noise Analysis needs an independent voltage or current input source.".into())
        }
        _ => {
            let names = candidates
                .iter()
                .map(|(_, input)| input.name.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            Err(format!(
                "Noise Analysis needs a unique independent input source or one explicitly excited AC source. Candidates: {names}."
            ))
        }
    }
}

fn read_noise_channel(
    output: &VoltageOutput,
    frequencies: &[f64],
    table: &Table,
) -> Result<NoiseChannel, String> {
    let column = |name: &str| {
        let mut matches = table
            .columns
            .iter()
            .enumerate()
            .filter(|(_, column)| column.eq_ignore_ascii_case(name));
        match (matches.next(), matches.next()) {
            (Some((index, _)), None) => Ok(index),
            _ => Err(format!("The simulator must return one {name} column.")),
        }
    };
    let frequency_index = column("frequency")?;
    let output_index = column("onoise_spectrum")?;
    let input_index = column("inoise_spectrum")?;
    if table.rows.len() != frequencies.len() {
        return Err("The simulator returned a different number of noise frequency points.".into());
    }
    let mut channel = NoiseChannel {
        name: output.name.clone(),
        output_density: Vec::with_capacity(frequencies.len()),
        input_density: Vec::with_capacity(frequencies.len()),
    };
    for (row, &expected) in table.rows.iter().zip(frequencies) {
        if row.len() != table.columns.len() {
            return Err("The simulator returned a ragged noise row.".into());
        }
        let frequency = row[frequency_index];
        let output = row[output_index];
        let input = row[input_index];
        if !frequency.is_finite() || (frequency / expected - 1.0).abs() > 1e-10 {
            return Err(format!(
                "The simulator returned an unexpected noise frequency at {expected:e} Hz."
            ));
        }
        if !output.is_finite() || !input.is_finite() || output < 0.0 || input < 0.0 {
            return Err(format!(
                "The simulator returned an invalid noise density at {expected:e} Hz."
            ));
        }
        channel.output_density.push(output);
        channel.input_density.push(input);
    }
    Ok(channel)
}

#[cfg(test)]
#[path = "noise_tests.rs"]
mod tests;
