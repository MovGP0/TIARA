//! Bind local diode models before translating the device cards for DC.
use super::{Diagnostic, Model, NodeVoltage, Program};
use crate::{
    dc_solver::{self, Part},
    linear,
};
use spicesharp::{Circuit, DiodeModel, Element, Error};
use std::collections::BTreeMap;

/// Parse one isolated declaration with the same rules as a local deck.
/// The first physical line of a SPICE deck is reserved for its title.
pub fn selected_diode(card: &str) -> Result<DiodeModel, String> {
    let deck = format!("Selected diode\n{card}\n");
    let source = tiara_format_spice::source::scan(&deck).map_err(|_| "Invalid diode card.")?;
    let [record] = source.records.as_slice() else {
        return Err("Expected one diode model.".into());
    };
    Model::read(record)
        .and_then(|model| model.diode())
        .map_err(|e| e.message)
}

impl Model {
    fn diode(&self) -> Result<DiodeModel, Diagnostic> {
        let mut model = DiodeModel::default();
        let mut ibv = None;
        for param in &self.parameters {
            let value = param.value;
            match param.name.text.to_ascii_uppercase().as_str() {
                "IS" => model.saturation_current = value,
                "N" => model.emission = value,
                "RS" => model.resistance = value,
                "TT" => model.transit_time = value,
                "CJO" => model.capacitance = value,
                "VJ" => model.potential = value,
                "M" => model.grading = value,
                "BV" => model.breakdown = Some(value),
                "IBV" => {
                    model.breakdown_current = value;
                    ibv = Some(&param.name);
                }
                _ => {
                    return Err(Diagnostic {
                        bytes: param.name.bytes.clone(),
                        message: "Unsupported diode parameter.".into(),
                    });
                }
            }
        }
        if let Some(key) = ibv
            && model.breakdown.is_none()
        {
            return Err(Diagnostic {
                bytes: key.bytes.clone(),
                message: format!("Model {} requires BV to use IBV.", self.name.text),
            });
        }
        if !model.valid() {
            return Err(Diagnostic {
                bytes: self.name.bytes.clone(),
                message: "Diode parameters exceed the solver's numeric range.".into(),
            });
        }
        Ok(model)
    }
}

impl Program {
    pub(super) fn solve_error(&self, error: &Error) -> Diagnostic {
        let bytes = match error {
            Error::NoConvergence(name) | Error::InvalidValue(name) => self
                .elements
                .iter()
                .find(|e| e.reference.text == *name)
                .map(|e| e.reference.bytes.clone()),
            Error::Singular(name) => self
                .elements
                .iter()
                .flat_map(|e| &e.nodes)
                .find(|n| n.text == *name)
                .map(|n| n.bytes.clone()),
            _ => None,
        };
        Diagnostic {
            bytes: bytes.unwrap_or(0..0),
            message: error.to_string(),
        }
    }

    pub(super) fn device_cards(&self) -> Result<&[String], Diagnostic> {
        // Only the device cards go to the legacy parser. It supplies terminals
        // and source values, never the default diode parameters.
        self.netlist
            .lines
            .get(..self.elements.len())
            .ok_or_else(|| Diagnostic {
                bytes: 0..0,
                message: "Missing device cards.".into(),
            })
    }

    pub(super) fn device_parts(&self) -> Result<Vec<Part>, Diagnostic> {
        let parts = dc_solver::read_devices(self.device_cards()?).map_err(|why| Diagnostic {
            bytes: 0..0,
            message: why.to_string(),
        })?;
        if parts.len() != self.elements.len() {
            return Err(Diagnostic {
                bytes: 0..0,
                message: "Incomplete circuit.".into(),
            });
        }
        Ok(parts)
    }

    pub(super) fn diode_models(&self) -> Result<BTreeMap<usize, DiodeModel>, Diagnostic> {
        let models: BTreeMap<_, _> = self
            .models
            .iter()
            .map(|m| (m.name.text.to_ascii_uppercase(), m))
            .collect();
        let mut bound = BTreeMap::new();
        for (index, device) in self.elements.iter().enumerate() {
            if let Some(reference) = &device.model {
                let model = models
                    .get(&reference.text.to_ascii_uppercase())
                    .ok_or_else(|| Diagnostic {
                        bytes: reference.bytes.clone(),
                        message: "Unknown local diode model.".into(),
                    })?;
                bound.insert(index, model.diode()?);
            }
        }
        Ok(bound)
    }

    pub(super) fn bound_circuit<'a>(
        &'a self,
        parts: &'a [Part],
        bias: bool,
    ) -> Result<Circuit<'a>, Diagnostic> {
        let models = self.diode_models()?;
        let mut devices = Vec::with_capacity(parts.len());
        for (index, (part, device)) in parts.iter().zip(&self.elements).enumerate() {
            let name = &device.reference;
            let model = match (part, models.get(&index)) {
                (Part::Diode { .. }, Some(model)) => Some(Element::Diode(*model)),
                (_, None) => linear::element(part, bias),
                _ => None,
            }
            .ok_or_else(|| Diagnostic {
                bytes: name.bytes.clone(),
                message: format!(
                    "Cannot represent {} in a circuit with diode models.",
                    name.text
                ),
            })?;
            let [from, to] = dc_solver::ends_of(part);
            devices.push((name.text.as_str(), from, to, model));
        }
        Circuit::new(devices).map_err(|e| self.solve_error(&e))
    }

    pub(super) fn diode_bias(
        &self,
        nodes: &BTreeMap<String, &str>,
    ) -> Result<Vec<NodeVoltage>, Diagnostic> {
        let parts = self.device_parts()?;
        let circuit = self.bound_circuit(&parts, true)?;
        let point = circuit.op().map_err(|e| self.solve_error(&e))?;
        nodes
            .values()
            .map(|&name| {
                let volts = point.voltage(name).map_err(|e| self.solve_error(&e))?;
                Ok(NodeVoltage {
                    node: name.into(),
                    volts,
                })
            })
            .collect()
    }
}
