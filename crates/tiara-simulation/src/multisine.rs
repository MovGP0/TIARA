//! Coherent transient excitation. Each reported tone completes a whole
//! number of cycles in the retained window, including both band edges.
use crate::{
    analysis_request::{AcTransferSettings, StartingPoint},
    dc_solver, expression, independent_source,
    simulator::Table,
    spice_netlist::{GROUND, Netlist, VoltageOutput},
};
use serde::Deserialize;
use std::{f64::consts::TAU, fmt::Write};
use tiara_spice::Complex64;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Settings {
    pub sweep: AcTransferSettings,
    pub source: String,
    pub amplitude: String,
    pub cycles: u32,
    pub settling: String,
    pub starting_point: StartingPoint,
    pub impulse_width: Option<String>,
}

fn number(name: &str, text: &str) -> Result<f64, String> {
    if text.len() <= 256
        && let Ok(n) = expression::evaluate(text)
        && n.is_finite()
    {
        return Ok(n);
    }
    Err(format!("Invalid {name}."))
}

struct Excitation {
    step: f64,
    count: u32,
    skip: u32,
    bins: Vec<u32>,
    amplitude: f64,
    width: Option<f64>,
}

impl Settings {
    fn signal(&self) -> Result<Excitation, String> {
        let points = self.sweep.points.trim().parse::<u32>().unwrap_or_default();
        if !(2..=64).contains(&points) || !(1..=128).contains(&self.cycles) {
            return Err("Choose 2 to 64 tones and 1 to 128 cycles.".into());
        }
        let request = self.sweep.spice_grid_request()?;
        let start = request.setup.start;
        let end_hz = request.setup.stop;
        let grid = request.logarithmic_grid.unwrap_or_else(|| {
            (0..points)
                .map(|i| (end_hz - start).mul_add(f64::from(i) / f64::from(points - 1), start))
                .collect()
        });
        let amplitude = number("source amplitude", &self.amplitude)?;
        let settling = number("steady-state time", &self.settling)?;
        if amplitude <= 0.0 || settling < 0.0 {
            return Err(
                "Use a positive source amplitude and a nonnegative steady-state time.".into(),
            );
        }
        let duration = f64::from(self.cycles) / start;
        let mut bins = Vec::new();
        for frequency in grid {
            let bin = frequency * duration;
            if !(1.0 - 1e-8..=512.0 + 1e-8).contains(&bin) || (bin - bin.round()).abs() > 1e-8 {
                return Err("Multisine needs whole periods for every tone (up to 512). Adjust cycles or use a linear harmonic grid.".into());
            }
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            bins.push(bin.round() as u32);
        }
        let count = (bins[points as usize - 1] * 32).max(256);
        let step = duration / f64::from(count);
        if !step.is_finite() || step <= 0.0 || settling / step > 32768.0 {
            return Err("Steady-state time exceeds the 32768-sample settling limit.".into());
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let skip = (settling / step).ceil() as u32;
        let width = self
            .impulse_width
            .as_ref()
            .map(|w| number("impulse width", w))
            .transpose()?;
        if width.is_some_and(|w| w < step || w >= duration) {
            return Err(format!(
                "Impulse width must be at least {step} s and less than {duration} s."
            ));
        }
        Ok(Excitation {
            step,
            count,
            skip,
            bins,
            amplitude,
            width,
        })
    }

    /// Drive a copy of the selected voltage card, keeping its DC bias and
    /// measuring each output relative to the actual input terminal voltage.
    /// # Errors
    /// Rejects incoherent grids, missing probes, absent spectral energy and
    /// unsupported transient circuits before publishing any result.
    pub fn run(&self, deck: &Netlist, outputs: &[VoltageOutput]) -> Result<Table, String> {
        let signal = self.signal()?;
        if outputs.is_empty() || outputs.len() > 64 {
            return Err(
                "AC Multisine needs 1 to 64 voltage outputs. Place an output marker.".into(),
            );
        }
        let mut test = deck.clone();
        let mut cards = test.lines.iter_mut().filter(|line| {
            line.split_whitespace().next().is_some_and(|name| {
                name.eq_ignore_ascii_case(self.source.trim()) && name.starts_with(['V', 'v'])
            })
        });
        let Some(card) = cards.next() else {
            return Err(format!(
                "Choose a voltage source for AC Multisine ({}).",
                self.source
            ));
        };
        if cards.next().is_some() {
            return Err("Ambiguous Multisine source.".into());
        }
        let bias = independent_source::read(card)
            .map_err(|why| why.to_string())?
            .dc;
        let parts = card.split_whitespace().take(3).collect::<Vec<_>>();
        let [name, positive, negative] = parts.as_slice() else {
            return Err("Incomplete Multisine source.".into());
        };
        let input = VoltageOutput {
            name: (*name).into(),
            node: (*positive).into(),
            reference: (*negative).into(),
        };
        *card = format!(
            "{name} {positive} {negative} DC {bias:e} {}",
            signal.waveform(bias)
        );
        let end = f64::from(signal.count + signal.skip) * signal.step;
        let samples = dc_solver::transient_with_initial_state(
            &test,
            signal.step,
            end,
            self.starting_point.transient_initial_state(),
        )
        .map_err(|why| format!("Multisine transient: {why}"))?;
        signal.response(&samples, &input, outputs)
    }
}

impl Excitation {
    fn waveform(&self, bias: f64) -> String {
        let mut out = "PWL(".to_owned();
        if let Some(width) = self.width {
            let high = bias + self.amplitude;
            let duration = f64::from(self.count) * self.step;
            let _ = write!(
                out,
                "0 {high:e} {width:e} {high:e} {width:e} {bias:e} {duration:e} {bias:e}"
            );
        } else {
            for i in 0..=self.count {
                let t = self.step * f64::from(i);
                let angle = TAU * f64::from(i % self.count) / f64::from(self.count);
                let sum = self
                    .bins
                    .iter()
                    .map(|&bin| (angle * f64::from(bin)).sin())
                    .sum::<f64>();
                let value = self.amplitude.mul_add(sum, bias);
                let _ = write!(out, " {t:e} {value:e}");
            }
        }
        out.push_str(") R=0");
        out
    }

    fn response(
        &self,
        samples: &Table,
        input: &VoltageOutput,
        outputs: &[VoltageOutput],
    ) -> Result<Table, String> {
        let mut columns = vec!["frequency".into()];
        let mut probes = Vec::new();
        for probe in std::iter::once(input).chain(outputs) {
            let index = |node: &str| {
                if node == GROUND {
                    Ok(None)
                } else {
                    samples
                        .columns
                        .iter()
                        .position(|c| c.eq_ignore_ascii_case(&format!("V({node})")))
                        .map(Some)
                        .ok_or_else(|| format!("{} needs node {node}.", probe.name))
                }
            };
            probes.push([index(&probe.node)?, index(&probe.reference)?]);
        }
        for output in outputs {
            columns.extend([format!("H({})", output.name), format!("P({})", output.name)]);
        }
        let window = samples
            .rows
            .get(self.skip as usize..(self.skip + self.count) as usize)
            .ok_or("Incomplete Multisine transient.")?;
        let mut rows = Vec::new();
        for &bin in &self.bins {
            let hz = f64::from(bin) / (self.step * f64::from(self.count));
            let mut phasors = vec![Complex64::ZERO; probes.len()];
            for (i, sample) in (0..self.count).zip(window) {
                let time = f64::from(i + self.skip) * self.step;
                if (sample[0] - time).abs() > self.step * 1e-6 {
                    return Err("Multisine requires uniformly sampled transient data.".into());
                }
                let basis =
                    Complex64::from_polar(1.0, -TAU * f64::from(bin * i) / f64::from(self.count));
                let at = |index: Option<usize>| index.map_or(0.0, |j| sample[j]);
                for (value, &[p, n]) in phasors.iter_mut().zip(&probes) {
                    *value += basis * (at(p) - at(n));
                }
            }
            let reference = phasors[0];
            if reference.norm() <= self.amplitude * f64::from(self.count) * 1e-10 {
                return Err(format!(
                    "No excitation at {hz} Hz. Check the source or impulse width."
                ));
            }
            let mut row = vec![hz];
            for v in &phasors[1..] {
                let gain = v / reference;
                if !gain.norm().is_finite() {
                    return Err(format!("Non-finite gain at {hz} Hz."));
                }
                row.extend([gain.norm(), gain.arg().to_degrees()]);
            }
            rows.push(row);
        }
        Ok(Table { columns, rows })
    }
}
#[cfg(test)]
mod tests;
