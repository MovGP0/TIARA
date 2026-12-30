//! Resolve local semiconductor models before building the solver circuit.
use super::{Diagnostic, Model, NodeVoltage, Program};
use crate::{
    dc_solver::{self, Part},
    linear,
};
use std::collections::BTreeMap;
use tiara_spice::{Circuit, DiodeModel, DiodeTemperature, Element, Error};

/// Parse one isolated declaration with the same rules as a local deck.
pub fn selected_diode(
    record: &tiara_format_spice::source::Record<'_>,
) -> Result<DiodeModel, String> {
    Model::read(record)
        .and_then(|model| {
            model.diode_law().and_then(|law| {
                law.at(300.15).map_err(|why| Diagnostic {
                    bytes: model.name.bytes.clone(),
                    message: why.to_string(),
                })
            })
        })
        .map_err(|e| e.message)
}

pub(super) fn canonical(key: &str) -> String {
    match key.to_ascii_uppercase().as_str() {
        "TRS" => "TRS1",
        "TBV1" => "TCV",
        name => name,
    }
    .into()
}

#[derive(Default, Debug)]
pub(super) struct Instance {
    local: Option<f64>,
    offset: f64,
}

impl Instance {
    pub(super) fn read(fields: &[super::Token<'_>]) -> Result<Self, Diagnostic> {
        let options = tiara_format_spice::diode::options(fields).map_err(super::problem)?;
        let local = options.temp.as_ref().map(super::number).transpose()?;
        if let Some(t) = options.temp
            && local.is_some_and(|v| v <= -273.15)
        {
            return Err(Diagnostic::at(
                &t,
                "Diode TEMP must be above absolute zero.",
            ));
        }
        let offset = options
            .dtemp
            .as_ref()
            .map(super::number)
            .transpose()?
            .unwrap_or_default();
        Ok(Self { local, offset })
    }
}

impl super::Element {
    pub(super) fn diode_at(&self, model: &Model, ambient: f64) -> Result<DiodeModel, Diagnostic> {
        let celsius = self.diode.local.unwrap_or(ambient + self.diode.offset);
        model
            .diode_law()?
            .at(celsius + 273.15)
            .map_err(|why| Diagnostic {
                bytes: self.reference.bytes.clone(),
                message: format!("{} at {celsius} °C: {why}.", self.reference.text),
            })
    }
}

impl Model {
    fn diode_law(&self) -> Result<DiodeTemperature, Diagnostic> {
        if self.device_kind() != b'D' {
            return Err(Diagnostic {
                bytes: self.family.bytes.clone(),
                message: "Expected a diode model.".into(),
            });
        }
        let mut law = DiodeTemperature::default();
        let model = &mut law.nominal;
        model.kelvin = self.default_nominal_kelvin;
        model.junction_shunt = self.junction_shunt;
        let mut requires_bv = None;
        for param in &self.parameters {
            let value = param.value;
            match canonical(&param.name.text).as_str() {
                "TNOM" => model.kelvin = value + 273.15,
                "EG" => law.activation_energy = value,
                "XTI" => law.exponent = value,
                "TRS1" => law.resistance_coefficients[0] = value,
                "TRS2" => law.resistance_coefficients[1] = value,
                "TCV" => {
                    law.breakdown_coefficient = value;
                    requires_bv = Some(&param.name);
                }
                "IS" => model.saturation_current = value,
                "N" => model.emission = value,
                "RS" => model.resistance = value,
                "TT" => model.transit_time = value,
                "KF" => model.flicker_coefficient = value,
                "AF" => model.flicker_exponent = value,
                "CJO" => model.capacitance = value,
                "VJ" => model.potential = value,
                "M" => model.grading = value,
                "BV" => model.breakdown = Some(value),
                "IBV" => {
                    model.breakdown_current = value;
                    requires_bv = Some(&param.name);
                }
                _ => {
                    return Err(Diagnostic {
                        bytes: param.name.bytes.clone(),
                        message: "Unsupported diode parameter.".into(),
                    });
                }
            }
        }
        if let Some(key) = requires_bv
            && model.breakdown.is_none()
        {
            return Err(Diagnostic {
                bytes: key.bytes.clone(),
                message: format!("Model {} requires BV to use {}.", self.name.text, key.text),
            });
        }
        if !model.valid() {
            return Err(Diagnostic {
                bytes: self.name.bytes.clone(),
                message: "Diode parameters exceed the solver's numeric range.".into(),
            });
        }
        Ok(law)
    }
}

impl Program {
    pub(super) fn solve_error(&self, error: &Error) -> Diagnostic {
        if let Error::Singular(name) | Error::InvalidValue(name) = error
            && let Some(part) = self.modal_owner(name)
        {
            let label = part.text.clone();
            let location = if matches!(error, Error::Singular(_)) {
                Error::Singular(label)
            } else {
                Error::InvalidValue(label)
            };
            return Diagnostic {
                bytes: part.bytes.clone(),
                message: location.to_string(),
            };
        }
        let bytes = match error {
            Error::NoConvergence(name)
            | Error::InvalidValue(name)
            | Error::UnsupportedNoise(name, _) => self
                .elements
                .iter()
                .find(|e| e.reference.text == *name)
                .map(|e| e.reference.bytes.clone()),
            Error::Pivot(_) => self.analyses.pivot_key.clone(),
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

    pub(super) fn has_direct_devices(&self) -> bool {
        self.elements
            .iter()
            .any(|e| e.reference.text.starts_with(super::DIRECT))
    }

    /// The legacy reader handles only two-terminal and controlled devices.
    /// Keep transistors and switches out of it and consume this list in the same filtered order.
    pub(super) fn device_parts(&self) -> Result<Vec<Part>, Diagnostic> {
        let lines = self.device_cards()?;
        let filtered: Vec<_>;
        let cards = if self.has_direct_devices() {
            filtered = lines
                .iter()
                .filter(|l| !l.starts_with(super::DIRECT))
                .cloned()
                .collect();
            &filtered[..]
        } else {
            lines
        };
        let parts = dc_solver::read_devices(cards).map_err(|why| Diagnostic {
            bytes: 0..0,
            message: why.to_string(),
        })?;
        if parts.len() != cards.len() {
            return Err(Diagnostic {
                bytes: 0..0,
                message: "Incomplete circuit.".into(),
            });
        }
        Ok(parts)
    }

    pub(super) fn local_models(&self) -> Result<BTreeMap<usize, &Model>, Diagnostic> {
        let models: BTreeMap<_, _> = self
            .models
            .iter()
            .map(|m| (m.name.text.to_ascii_uppercase(), m))
            .collect();
        let mut bound = BTreeMap::new();
        for (index, device) in self.elements.iter().enumerate() {
            if let Some(reference) = device.runtime_model() {
                let model = models
                    .get(&reference.text.to_ascii_uppercase())
                    .ok_or_else(|| Diagnostic {
                        bytes: reference.bytes.clone(),
                        message: "Unknown local model.".into(),
                    })?;
                bound.insert(index, *model);
            }
        }
        Ok(bound)
    }

    pub(super) fn bound_circuit<'a>(
        &'a self,
        parts: &'a [Part],
        bias: bool,
    ) -> Result<Circuit<'a>, Diagnostic> {
        let mut circuit =
            self.bound_circuit_at(parts, bias, self.analyses.temperatures.ambient())?;
        if let Some(limit) = self.analyses.numerical.iterations.bias {
            circuit = circuit.with_iteration_limit(limit);
        }
        Ok(circuit)
    }

    pub(super) fn bound_circuit_at<'a>(
        &'a self,
        parts: &'a [Part],
        bias: bool,
        ambient: f64,
    ) -> Result<Circuit<'a>, Diagnostic> {
        let models = self.local_models()?;
        let mut devices = Vec::with_capacity(self.elements.len());
        let mut basic = parts.iter();
        let mut bipolars = Vec::new();
        for (index, (device, card)) in self.elements.iter().zip(self.device_cards()?).enumerate() {
            let name = &device.reference;
            let invalid = || Diagnostic {
                bytes: name.bytes.clone(),
                message: format!(
                    "Cannot represent {} in a circuit with local models.",
                    name.text
                ),
            };
            let model = models.get(&index);
            let label = name.text.as_str();
            if !device.lines.is_empty() {
                for line in &device.lines {
                    line.load(&mut devices);
                }
                continue;
            }
            if let Some(switch) = &device.switch {
                devices.push(switch.device(None));
                continue;
            }
            if let Some(q) = &device.bipolar {
                let params = q.at(name, ambient)?;
                q.nominal.load(params.model, &mut devices);
                bipolars.push((&q.nominal, params));
                continue;
            }
            if label.starts_with(['J', 'j', 'M', 'm']) {
                // Compiled cards use the first spelling of each node throughout.
                let mut pins = card.split_whitespace().skip(1);
                let d = pins.next().ok_or_else(invalid)?;
                let g = pins.next().ok_or_else(invalid)?;
                let s = pins.next().ok_or_else(invalid)?;
                let transistor = if let Some(instance) = &device.mosfet {
                    let body = pins.next().ok_or_else(invalid)?;
                    instance.at(name, ambient)?.element(g, body)
                } else {
                    Element::Jfet(
                        g,
                        device
                            .jfet
                            .as_ref()
                            .ok_or_else(invalid)?
                            .at(name, ambient)?,
                    )
                };
                devices.push((label, d, s, transistor));
                continue;
            }
            let part = basic.next().ok_or_else(invalid)?;
            let element = match (part, model) {
                (Part::Diode { .. }, Some(m)) => Element::Diode(device.diode_at(m, ambient)?),
                (_, None) => {
                    linear::element(part, bias && self.couplings.is_empty()).ok_or_else(invalid)?
                }
                _ => return Err(invalid()),
            };
            let [from, to] = dc_solver::ends_of(part);
            devices.push((label, from, to, element));
        }
        let pivoting = self.pivoting()?;
        let mut circuit = crate::parallel::circuit(devices)
            .map(|c| c.with_pivoting(pivoting))
            .and_then(|c| c.with_tolerances(self.tolerances()))
            .and_then(|c| c.with_couplings(&self.couplings))
            .map_err(|e| self.solve_error(&e))?;
        for (q, params) in bipolars {
            circuit = q.bind(circuit, &params).map_err(|e| self.solve_error(&e))?;
        }
        Ok(circuit)
    }

    pub(super) fn model_bias(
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
