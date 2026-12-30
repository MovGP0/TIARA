//! Noise spectra from one captured, fully bound deck.
use super::{Diagnostic, Program};
use crate::{
    analysis_request::spice_ac_grid, noise::integrated_output, spice_commands::ac::Arguments,
    spice_netlist::Sweep,
};
use tiara_spice::{NoiseKind, NoisePoint, NoiseReference};

#[derive(Debug)]
pub struct NoiseRun {
    pub source: String,
    pub probe: String,
    pub columns: Vec<String>,
    /// Frequency, output, optional input, cumulative RMS, unit gain magnitude,
    /// then one output-referred spectral density per independent noise source.
    pub rows: Vec<Vec<Option<f64>>>,
}

// Inline SPICE LIN counts samples and DEC/OCT count samples per log interval.
// Never extend a partial decade past the requested stop frequency.
fn inline_grid(args: Arguments) -> Result<Vec<f64>, String> {
    let Arguments {
        points,
        start_hz: start,
        end_hz: end,
        sweep,
    } = args;
    let count = f64::from(points);
    let mut grid = Vec::new();
    let limit = "Reduce the .NOISE sweep to at most 65536 frequencies.";
    match sweep {
        Sweep::Linear => {
            if points > 65536 {
                return Err(limit.into());
            }
            grid.push(start);
            if points > 1 {
                grid.extend(
                    (1..points - 1)
                        .map(|i| (end - start).mul_add(f64::from(i) / (count - 1.), start)),
                );
                grid.push(end);
            }
        }
        Sweep::Decade | Sweep::Octave => {
            let base = if sweep == Sweep::Decade { 10_f64 } else { 2. };
            let span = (end.ln() - start.ln()) / base.ln();
            let tolerance = 16. * f64::EPSILON * start.ln().abs().max(end.ln().abs()).max(1.);
            for i in 0..=65536 {
                let step = f64::from(i) / count;
                if step > span + tolerance {
                    break;
                }
                if i == 65536 {
                    return Err(limit.into());
                }
                if i == 0 {
                    grid.push(start);
                } else if (step - span).abs() <= tolerance {
                    grid.push(end);
                    break;
                } else {
                    grid.push(step.mul_add(base.ln(), start.ln()).exp());
                }
            }
        }
    }
    if grid
        .windows(2)
        .any(|p| p[1] <= p[0] || p[1] > end || !p[1].is_finite())
    {
        return Err("The .NOISE frequency grid is not representable.".into());
    }
    Ok(grid)
}

fn headings(point: &NoisePoint<'_>) -> Vec<String> {
    let (input, gain) = match point.reference {
        NoiseReference::Voltage => ("Input [V/√Hz]", "Gain [V/V]"),
        NoiseReference::Current => ("Input [A/√Hz]", "Transimpedance [Ω]"),
    };
    let mut columns = [
        "Frequency [Hz]",
        "Output [V/√Hz]",
        input,
        "Output RMS [V]",
        gain,
    ]
    .map(str::to_owned)
    .to_vec();
    for term in &point.contributions {
        let kind = match term.kind {
            NoiseKind::Thermal => "thermal",
            NoiseKind::Flicker => "flicker",
            NoiseKind::Channel => "channel",
            NoiseKind::CollectorEmitter => "collector-emitter",
            NoiseKind::BaseEmitter => "base-emitter",
            NoiseKind::BaseCollector => "base-collector",
            NoiseKind::CollectorResistance => "collector resistance",
            NoiseKind::BaseResistance => "base resistance",
            NoiseKind::EmitterResistance => "emitter resistance",
            NoiseKind::GateSource => "gate-source",
            NoiseKind::GateDrain => "gate-drain",
            NoiseKind::BodySource => "body-source",
            NoiseKind::BodyDrain => "body-drain",
            NoiseKind::DrainResistance => "drain resistance",
            NoiseKind::SourceResistance => "source resistance",
            NoiseKind::Junction => "junction",
            NoiseKind::SeriesResistance => "series",
        };
        columns.push(format!("{} {kind} [V/√Hz]", term.name));
    }
    columns
}

impl Program {
    /// Solve the .NOISE probe using its own frequency sweep or a separate .AC.
    ///
    /// # Errors
    /// Report missing controls, unavailable device noise models or solver errors.
    pub fn noise(&self) -> Result<NoiseRun, Diagnostic> {
        let card = |key: &str| {
            self.analyses
                .locations
                .iter()
                .find(|l| l.keyword.eq_ignore_ascii_case(key))
                .map_or(0..0, |l| l.bytes.clone())
        };
        let problem = |message: String| Diagnostic {
            bytes: card(".noise"),
            message,
        };
        let selector = self.analyses.requests.noise.as_ref().ok_or_else(|| {
            problem("Add a noise probe, for example .NOISE V(out) Vin DEC 20 1 1Meg.".into())
        })?;
        let frequencies = if let Some(sweep) = self.analyses.noise_sweep {
            inline_grid(sweep).map_err(problem)?
        } else {
            let ac=self.analyses.requests.ac.ok_or_else(||problem("Add LIN, DEC or OCT with count, start and stop to .NOISE or provide an .AC sweep.".into()))?;
            spice_ac_grid(ac).map_err(|message| Diagnostic {
                bytes: card(".ac"),
                message,
            })?
        };
        let nodes = Self::checked_nodes(&self.elements, true)?;
        let canonical = |node: &str| {
            nodes
                .get(&node.to_ascii_uppercase())
                .copied()
                .unwrap_or("0")
        };
        let positive = canonical(&selector.node);
        let negative = canonical(selector.reference.as_deref().unwrap_or("0"));
        let source = self
            .elements
            .iter()
            .find(|e| e.reference.text.eq_ignore_ascii_case(&selector.source))
            .ok_or_else(|| problem("Missing noise source.".into()))?
            .reference
            .text
            .clone();
        let parts = self.device_parts()?;
        let circuit = self.bound_circuit(&parts, false)?;
        let mut analysis = circuit
            .noise(&source, positive, negative)
            .map_err(|e| self.solve_error(&e))?;
        analysis
            .set_ambient_temperature(self.analyses.temperatures.ambient() + 273.15)
            .map_err(|e| self.solve_error(&e))?;
        for (resistor, kelvin) in &self.resistor_temperatures {
            analysis
                .set_resistor_temperature(resistor, *kelvin)
                .map_err(|e| self.solve_error(&e))?;
        }
        let mut columns = Vec::new();
        let mut rows = Vec::with_capacity(frequencies.len());
        let mut output = Vec::with_capacity(frequencies.len());
        for &hz in &frequencies {
            let p = analysis.at(hz).map_err(|e| self.solve_error(&e))?;
            if columns.is_empty() {
                columns = headings(&p);
                if frequencies.len().saturating_mul(columns.len())
                    > crate::dc_sweep::MAX_RESULT_CELLS
                {
                    return Err(problem(
                        "Noise result exceeds the table size limit. Reduce the sweep.".into(),
                    ));
                }
            }
            output.push(p.output_density);
            let mut row = vec![
                Some(hz),
                Some(p.output_density),
                p.input_density,
                None,
                Some(p.gain.norm()),
            ];
            row.extend(p.contributions.iter().map(|term| Some(term.density)));
            rows.push(row);
        }
        for (row, rms) in rows
            .iter_mut()
            .zip(integrated_output(&frequencies, &output).map_err(problem)?)
        {
            row[3] = Some(rms);
        }
        Ok(NoiseRun {
            source,
            probe: format!("V({positive},{negative})"),
            columns,
            rows,
        })
    }
}
