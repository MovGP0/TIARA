//! Resolve local switch declarations and forward-referenced voltage sensors.
use super::{Diagnostic, Element, Model, Name, Record, Symbols, problem};
use crate::dc_solver::BoundSwitch;
use tiara_spice::{MIN_RESISTANCE, SwitchModel};

impl Model {
    pub(super) fn switch_model(&self) -> Result<SwitchModel, Diagnostic> {
        let mut model = SwitchModel::default();
        let kind = self.device_kind();
        for p in &self.parameters {
            let key = p.name.text.to_ascii_uppercase();
            let value = p.value;
            match (kind, key.as_str()) {
                (_, "RON") => model.on_resistance = value,
                (_, "ROFF") => model.off_resistance = value,
                (b'S', "VT") | (b'W', "IT") => model.threshold = value,
                (b'S', "VH") | (b'W', "IH") => model.hysteresis = value,
                _ => {
                    return Err(Diagnostic {
                        bytes: p.name.bytes.clone(),
                        message: format!("Unsupported {} parameter {key}.", self.family.text),
                    });
                }
            }
            if !model.valid() {
                let reason = match key.as_str() {
                    "RON" | "ROFF" => {
                        format!("Resistance must be at least {MIN_RESISTANCE:e} ohm.")
                    }
                    _ => "Expected finite switching thresholds and nonnegative hysteresis.".into(),
                };
                return Err(Diagnostic {
                    bytes: p.bytes.clone(),
                    message: format!("Invalid switch {key}. {reason}"),
                });
            }
        }
        Ok(model)
    }
}

impl Symbols {
    pub(super) fn switch_device(
        &mut self,
        record: &Record<'_>,
        models: &[Model],
        reference: Name,
    ) -> Result<(Element, String), Diagnostic> {
        let card = tiara_format_spice::switch::parse(record).map_err(problem)?;
        let (nodes, mut words) = self.terminals(&reference, card.terminals)?;
        let sensor = card
            .sensor
            .map(|token| {
                self.voltage_sources
                    .get(&token.text.to_ascii_uppercase())
                    .ok_or_else(|| {
                        Diagnostic::at(
                            token,
                            "Expected an independent voltage source for switch control.",
                        )
                    })
            })
            .transpose()?;
        let key = card.model.text.to_ascii_uppercase();
        let index = self
            .models
            .get(&key)
            .ok_or_else(|| Diagnostic::at(card.model, "Unknown local switch model."))?;
        let model = &models[*index];
        let (kind, family) = if sensor.is_some() {
            (b'W', "CSW")
        } else {
            (b'S', "SW")
        };
        if model.device_kind() != kind {
            return Err(Diagnostic::at(
                card.model,
                format!("Expected a {family} switch model."),
            ));
        }
        let switch = BoundSwitch::new(
            &words,
            sensor,
            model.switch_model()?,
            card.initially_on.unwrap_or(false),
        );
        if let Some((source, _)) = sensor {
            words.push(source.clone());
        }
        words.push(model.name.text.clone());
        if let Some(on) = card.initially_on {
            words.push(if on { "ON" } else { "OFF" }.into());
        }
        let arguments = record.fields[nodes.len()..]
            .iter()
            .map(|t| t.bytes.clone())
            .collect();
        Ok((
            Element {
                reference,
                nodes,
                model: Some(Name::read(card.model)?),
                mosfet: None,
                diode: super::diode::Instance::default(),
                jfet: None,
                bipolar: None,
                switch: Some(Box::new(switch)),
                lines: Vec::new(),
                arguments,
                bytes: record.bytes(),
            },
            words.join(" "),
        ))
    }
}
