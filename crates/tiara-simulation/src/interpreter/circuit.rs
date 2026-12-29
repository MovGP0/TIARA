//! Circuit variables for the active sheet. Captions supply names only.
use std::f64::consts::TAU;
use tiara_circuit::schematic_document::Document;
use tiara_circuit::schematic_document::values::{SignalInput, SignalInputs};

use super::Bindings;

#[cfg(test)]
mod tests;

impl Bindings {
    /// Add a snapshot of the active sheet, without solving or traversing macro
    /// interiors. A row's display checkbox affects annotations only.
    pub fn bind_circuit(&mut self, document: &Document) {
        self.bind_inputs(&SignalInputs::from_document(document));
    }

    pub(crate) fn bind_inputs(&mut self, inputs: &SignalInputs) {
        for (name, field) in inputs.entries() {
            match field {
                SignalInput::Scalar { bits, origin } => {
                    self.variable(name, f64::from_bits(*bits), origin);
                }
                SignalInput::Periodic {
                    amplitude,
                    frequency,
                    phase,
                } => {
                    self.periodic_source(
                        name,
                        f64::from_bits(*amplitude),
                        f64::from_bits(*frequency),
                    );
                    if let Some(degrees) = phase {
                        self.phase(name, f64::from_bits(*degrees));
                    }
                }
                SignalInput::DraftSource(text) => {
                    if let Err(why) = self.draft_source(name, text) {
                        self.unavailable(name, &why);
                    }
                }
                SignalInput::Unavailable(why) => self.unavailable(name, why),
            }
        }
    }

    fn draft_source(&mut self, name: &str, text: &str) -> Result<(), String> {
        let fields = crate::source_parameters(text).map_err(|why| why.to_string())?;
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
        Ok(())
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
