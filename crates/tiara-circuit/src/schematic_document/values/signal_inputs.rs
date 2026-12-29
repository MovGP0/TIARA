//! Shared, immutable circuit variables for the Interpreter and programmed sources.
use std::collections::BTreeMap;
use std::sync::Arc;

use super::{Bindings, Document, GeneratorWaveform, NativeValues, Part};
use crate::component_registry::LinearModel;
use crate::schematic_document::Id;
use tiara_formats::numeric_format::parse_engineering_number;

#[cfg(test)]
mod tests;

/// A case can be shared by multiple sources. Keep duplicates in traversal order
/// so the Interpreter can diagnose ambiguous names exactly as on the sheet.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SignalInputs(Arc<[(String, SignalInput)]>);

/// Only the scalar fields a program can read. IEEE bits preserve exact equality
/// for snapshots, including signed zeros.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignalInput {
    Scalar {
        bits: u64,
        origin: &'static str,
    },
    Periodic {
        amplitude: u64,
        frequency: u64,
        phase: Option<u64>,
    },
    /// The simulation crate parses SPICE source clauses for draft sheets.
    DraftSource(String),
    Unavailable(String),
}

impl SignalInputs {
    /// Capture the saved sheet without analysis overrides.
    #[must_use]
    pub fn from_document(document: &Document) -> Self {
        match Bindings::new(&document.global_parameters().rows) {
            Ok(globals) => Self::capture(document, &globals, None),
            Err(why) => Self::collect(document, Err(&why.to_string()), None),
        }
    }

    pub(crate) fn capture(
        document: &Document,
        globals: &Bindings,
        stepped: Option<&BTreeMap<Id, f64>>,
    ) -> Self {
        Self::collect(document, Ok(globals), stepped)
    }

    fn collect(
        document: &Document,
        globals: Result<&Bindings, &str>,
        stepped: Option<&BTreeMap<Id, f64>>,
    ) -> Self {
        let mut fields = Fields(Vec::new());
        for row in &document.global_parameters().rows {
            let name = row.name.trim();
            match globals {
                Ok(context) => match context.resolve(name) {
                    Ok(Some(value)) => fields.variable(name, value, "Global parameter"),
                    Ok(None) => fields.unavailable(name, "Undefined global parameter"),
                    Err(why) => fields.unavailable(name, &why.to_string()),
                },
                Err(why) => fields.unavailable(name, why),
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
            let step = stepped.and_then(|values| values.get(&part.id)).copied();
            let result = match globals {
                Err(why) => Err(why.to_owned()),
                Ok(context) if document.native_component_class(part.id).is_some() => {
                    NativeValues::resolve(part, context, step)
                        .map(|properties| fields.native_fields(name, &properties))
                }
                Ok(context) => fields.draft_fields(name, part, context, step),
            };
            if let Err(why) = result {
                fields.unavailable(name, &why);
            }
        }
        Self(fields.0.into())
    }

    pub fn entries(&self) -> impl Iterator<Item = (&str, &SignalInput)> {
        self.0.iter().map(|(name, input)| (name.as_str(), input))
    }
}

struct Fields(Vec<(String, SignalInput)>);

impl Fields {
    fn variable(&mut self, name: &str, value: f64, origin: &'static str) {
        self.0.push((
            name.to_owned(),
            SignalInput::Scalar {
                bits: value.to_bits(),
                origin,
            },
        ));
    }

    fn unavailable(&mut self, name: &str, why: &str) {
        self.0
            .push((name.to_owned(), SignalInput::Unavailable(why.to_owned())));
    }

    fn periodic_source(&mut self, name: &str, amplitude: f64, frequency: f64, phase: Option<f64>) {
        self.0.push((
            name.to_owned(),
            SignalInput::Periodic {
                amplitude: amplitude.to_bits(),
                frequency: frequency.to_bits(),
                phase: phase.map(f64::to_bits),
            },
        ));
    }

    fn draft_fields(
        &mut self,
        name: &str,
        part: &Part,
        context: &Bindings,
        stepped: Option<f64>,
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
        if let Some(value) = stepped {
            self.variable(name, value, "Component value");
        } else if source && crate::spice_netlist::is_source_clause(text) {
            self.0
                .push((name.to_owned(), SignalInput::DraftSource(text.to_owned())));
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
                self.periodic_source(name, amplitude, frequency, Some(phase));
            }
            GeneratorWaveform::Square {
                amplitude,
                frequency,
                edge,
            } => {
                self.periodic_source(name, amplitude, frequency, None);
                self.variable(&format!("{name}edge"), edge, "Rise/fall time (s)");
            }
            GeneratorWaveform::Triangle {
                amplitude,
                frequency,
            } => {
                self.periodic_source(name, amplitude, frequency, None);
            }
            GeneratorWaveform::Pulse { amplitude, width } => {
                self.variable(&format!("{name}A"), amplitude, "Amplitude");
                self.variable(&format!("{name}width"), width, "Pulse width (s)");
            }
            GeneratorWaveform::UnitStep { amplitude, shift } => {
                self.variable(&format!("{name}A"), amplitude, "Amplitude");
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
            | GeneratorWaveform::Program(_)
            | GeneratorWaveform::Noise(_) => {}
        }
    }
}
