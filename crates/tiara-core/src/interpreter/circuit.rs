//! Circuit variables for the active sheet. Captions supply names only.
use std::f64::consts::TAU;
use tiara_circuit::component_registry::LinearModel;
use tiara_circuit::schematic_document::values::{GeneratorWaveform, NativeValues, SheetValues};
use tiara_circuit::schematic_document::{Document, Part};
use tiara_formats::numeric_format::parse_engineering_number;

use super::Bindings;

#[cfg(test)]
mod tests;

impl Bindings {
    /// Add a snapshot of the active sheet, without solving or traversing macro
    /// interiors. A row's display checkbox affects annotations only.
    pub fn bind_circuit(&mut self, document: &Document) {
        let rows = &document.global_parameters().rows;
        let values = SheetValues::new(document).map_err(|why| why.to_string());
        for row in rows {
            let name = row.name.trim();
            match &values {
                Ok(context) => match context.evaluate(&row.value) {
                    Ok(value) => self.variable(name, value, "Global parameter"),
                    Err(why) => self.unavailable(name, &why),
                },
                Err(why) => self.unavailable(name, why),
            }
        }
        for part in document.parts() {
            let name = part
                .label
                .split([',', '='])
                .next()
                .unwrap_or_default()
                .trim();
            if name.is_empty() || part.hidden || document.macro_body(part.id).is_some() {
                continue;
            }
            let result = match &values {
                Err(why) => Err(why.clone()),
                Ok(context) if document.native_component_class(part.id).is_some() => context
                    .native(part)
                    .map(|properties| self.native_fields(name, &properties)),
                Ok(context) => self.draft_fields(name, part, context),
            };
            if let Err(why) = result {
                self.unavailable(name, &why);
            }
        }
    }

    fn draft_fields(
        &mut self,
        name: &str,
        part: &Part,
        context: &SheetValues,
    ) -> Result<(), String> {
        let source = if let Some(registry) = &part.registry {
            match registry.linear_model() {
                Some(LinearModel::Resistor | LinearModel::Capacitor | LinearModel::Inductor) => {
                    false
                }
                _ => return Err("unsupported registry component".into()),
            }
        } else if part.catalogue.is_none() {
            match part.kind.as_str() {
                "R" | "L" | "C" => false,
                "V" | "VS" | "VG" | "I" | "IS" | "IG" => true,
                _ => return Err("no supported scalar property".into()),
            }
        } else {
            return Err("no supported catalogue property".into());
        };
        let text = part.value.trim();
        if text.is_empty() {
            return Err("component value is missing".into());
        }
        if source && tiara_circuit::spice_netlist::is_source_clause(text) {
            let fields =
                tiara_simulation::source_parameters(text).map_err(|why| why.to_string())?;
            self.variable(name, fields.dc, "Source DC level");
            if let Some([magnitude, phase]) = fields.ac {
                self.variable(&format!("{name}AC"), magnitude, "Small-signal magnitude");
                self.variable(
                    &format!("{name}ACphase"),
                    phase,
                    "Small-signal phase (degrees)",
                );
                if fields.sine.is_none() {
                    self.amplitude(name, magnitude);
                    self.phase(name, phase);
                }
            }
            if let Some([offset, amplitude, frequency, phase]) = fields.sine {
                self.variable(&format!("{name}offset"), offset, "Sinusoidal offset");
                self.periodic_source(name, amplitude, frequency);
                self.phase(name, phase);
            }
        } else {
            let value = parse_engineering_number(text).or_else(|_| context.evaluate(text))?;
            self.variable(name, value, "Component value");
        }
        Ok(())
    }

    fn native_fields(&mut self, name: &str, fields: &NativeValues) {
        self.variable(name, fields.nominal, "Component value");
        for (suffix, value, origin) in [
            (
                "RPar",
                fields.parallel_resistance,
                "Parallel resistance (ohms)",
            ),
            ("RSer", fields.series_resistance, "Series resistance (ohms)"),
            (
                "R",
                fields.internal_resistance,
                "Internal resistance (ohms)",
            ),
        ] {
            if let Some(value) = value {
                self.variable(&format!("{name}{suffix}"), value, origin);
            }
        }
        match &fields.signal {
            Some(Ok(signal)) => self.signal_fields(name, signal),
            Some(Err(why)) => {
                for suffix in ["A", "f", "w", "phase", "phi"] {
                    self.unavailable(&format!("{name}{suffix}"), why);
                }
            }
            None => {}
        }
    }

    fn signal_fields(&mut self, name: &str, signal: &GeneratorWaveform) {
        match *signal {
            GeneratorWaveform::Sinusoidal {
                amplitude,
                frequency,
                phase,
                ..
            } => {
                self.periodic_source(name, amplitude, frequency);
                self.phase(name, phase);
            }
            GeneratorWaveform::Square {
                amplitude,
                frequency,
                edge,
            } => {
                self.periodic_source(name, amplitude, frequency);
                self.variable(&format!("{name}edge"), edge, "Rise/fall time (s)");
            }
            GeneratorWaveform::Triangle {
                amplitude,
                frequency,
            } => {
                self.periodic_source(name, amplitude, frequency);
            }
            GeneratorWaveform::Pulse { amplitude, width } => {
                self.amplitude(name, amplitude);
                self.variable(&format!("{name}width"), width, "Pulse width (s)");
            }
            GeneratorWaveform::UnitStep { amplitude, shift } => {
                self.amplitude(name, amplitude);
                self.variable(&format!("{name}shift"), shift, "Time shift (s)");
            }
            GeneratorWaveform::Trapezoidal {
                amplitudes,
                intervals,
                shift,
            } => {
                for (i, value) in (1..).zip(amplitudes) {
                    self.variable(&format!("{name}A{i}"), value, "Waveform level");
                }
                for (i, value) in (1..).zip(intervals) {
                    self.variable(&format!("{name}T{i}"), value, "Time interval (s)");
                }
                self.variable(&format!("{name}shift"), shift, "Time shift (s)");
            }
            GeneratorWaveform::PiecewiseLinear(_)
            | GeneratorWaveform::Wav(_)
            | GeneratorWaveform::Noise(_) => {}
        }
    }

    fn amplitude(&mut self, name: &str, amplitude: f64) {
        self.variable(&format!("{name}A"), amplitude, "Amplitude");
    }

    fn periodic_source(&mut self, name: &str, amplitude: f64, frequency: f64) {
        self.amplitude(name, amplitude);
        self.variable(&format!("{name}f"), frequency, "Frequency (Hz)");
        self.variable(
            &format!("{name}w"),
            TAU * frequency,
            "Angular frequency (rad/s)",
        );
    }

    fn phase(&mut self, name: &str, degrees: f64) {
        self.variable(&format!("{name}phase"), degrees, "Phase (degrees)");
        self.variable(
            &format!("{name}phi"),
            degrees.to_radians(),
            "Phase (radians)",
        );
    }
}
