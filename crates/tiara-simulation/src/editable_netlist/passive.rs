//! Reduce equal parallel branches to terminal quantities once, before
//! constructing any DC, AC, noise or transient circuit.
use super::{Diagnostic, Name, Symbols, Token, number, problem};
use tiara_format_spice::passive;
mod geometry;
pub(super) use geometry::Parameters;

pub(super) struct Winding {
    pub name: String,
    pub henries: f64,
    pub multiplier: f64,
}

// Only local passive temperatures are evaluated here. The circuit ambient
// and nominal reference are both 27 °C for value-only R, C and L cards.
const AMBIENT: f64 = 27.;

fn scalar(option: Option<&passive::Assignment<'_>>, default: f64) -> Result<f64, Diagnostic> {
    option.map_or(Ok(default), |a| number(&a.value))
}

// Preserve the evaluation order of the static card. Inferring a ratio
// from the rounded effective value loses precision and can overflow.
#[derive(Debug)]
pub(super) struct Resistance {
    scale: f64,
    factor: f64,
    multiplier: f64,
}

impl Resistance {
    pub(super) fn effective(&self, nominal: f64) -> Option<f64> {
        let ohms = nominal * self.scale * self.factor / self.multiplier;
        (ohms > 0. && ohms.recip().is_finite() && ohms.is_finite()).then_some(ohms)
    }
}

fn at_temperature(
    nominal: f64,
    model: &Parameters,
    options: &passive::Options<'_>,
    at: &Token<'_>,
) -> Result<(f64, f64, f64, f64), Diagnostic> {
    let scale = scalar(options.scale.as_ref(), 1.)?;
    if let Some(s) = &options.scale
        && scale <= 0.
    {
        return Err(Diagnostic::at(&s.value, "Passive SCALE must be positive."));
    }
    let tc1 = scalar(options.tc1.as_ref(), model.tc1.unwrap_or_default())?;
    let tc2 = scalar(options.tc2.as_ref(), model.tc2.unwrap_or_default())?;
    let rise = scalar(options.dtemp.as_ref(), 0.)?;
    // TEMP overrides DTEMP regardless of their order on the card.
    let celsius = scalar(options.temp.as_ref(), AMBIENT + rise)?;
    let delta = celsius - model.tnom.unwrap_or(AMBIENT);
    let kelvin = celsius + 273.15;
    if !kelvin.is_finite() || kelvin <= 0. {
        let field = options.temp.as_ref().or(options.dtemp.as_ref());
        return Err(Diagnostic::at(
            field.map_or(at, |a| &a.value),
            "Passive temperature must be above absolute zero.",
        ));
    }
    let tce = options
        .tce
        .as_ref()
        .map(|a| number(&a.value))
        .transpose()?
        .or(model.tce);
    let factor = tce.map_or_else(
        || tc2.mul_add(delta, tc1).mul_add(delta, 1.),
        |exponent| 1.01_f64.powf(exponent * delta),
    );
    let adjusted = nominal * scale * factor;
    if adjusted <= 0. || !adjusted.is_finite() {
        let field = options
            .tce
            .as_ref()
            .or(options.tc2.as_ref())
            .or(options.tc1.as_ref())
            .or(options.scale.as_ref());
        return Err(Diagnostic::at(
            field.map_or(at, |a| &a.value),
            "Scaled passive value at this temperature must be finite and positive.",
        ));
    }
    Ok((adjusted, kelvin, scale, factor))
}

impl Symbols {
    pub(super) fn passive(
        &mut self,
        head: &Token<'_>,
        kind: u8,
        args: &[Token<'_>],
        models: &[super::Model],
        words: &mut Vec<String>,
    ) -> Result<Option<Name>, Diagnostic> {
        let card = passive::read(head, args).map_err(problem)?;
        let default = Parameters::default();
        let model = if let Some(token) = &card.model {
            let key = token.text.to_ascii_uppercase();
            let index = self
                .models
                .get(&key)
                .ok_or_else(|| Diagnostic::at(token, "Unknown local passive model."))?;
            if models[*index].device_kind() != kind {
                return Err(Diagnostic::at(
                    token,
                    format!("Expected a {} model.", char::from(kind)),
                ));
            }
            &self.passives[&key]
        } else {
            &default
        };
        let value = model.value(kind, &card, &args[0])?;
        if value <= 0. || !value.is_finite() {
            return Err(Diagnostic::at(
                &args[0],
                "Expected a positive component value.",
            ));
        }
        let options = card.options;
        let (value, kelvin, scale, factor) = at_temperature(value, model, &options, &args[0])?;
        if kind == b'R' && (options.temp.is_some() || options.dtemp.is_some()) {
            self.resistor_temperatures
                .insert(head.text.to_owned(), kelvin);
        }
        let (effective, multiplier) = if let Some(option) = options.multiplier {
            let m = number(&option.value)?;
            if m <= 0. {
                return Err(Diagnostic::at(
                    &option.value,
                    "Passive multiplier M must be positive.",
                ));
            }
            let scaled = if kind == b'C' { value * m } else { value / m };
            if !scaled.is_finite() || scaled == 0. {
                return Err(Diagnostic::at(
                    &option.value,
                    "M puts the effective component value outside the numeric range.",
                ));
            }
            (scaled, m)
        } else {
            (value, 1.)
        };
        if kind == b'R' {
            self.resistors.insert(
                head.text.to_owned(),
                Resistance {
                    scale,
                    factor,
                    multiplier,
                },
            );
        }
        words.push(format!("{effective:e}"));
        if let Some(ic) = options.initial {
            if kind == b'R' {
                return Err(Diagnostic {
                    bytes: ic.key.bytes.start..ic.value.bytes.end,
                    message: "A resistor cannot have an initial condition.".into(),
                });
            }
            // Capacitor voltage is common. Inductor IC is the total current
            // entering the first terminal, including all parallel copies.
            words.push(format!("IC={:e}", number(&ic.value)?));
        }
        if kind == b'L' {
            self.windings.push(Winding {
                name: head.text.to_owned(),
                henries: effective,
                multiplier,
            });
        }
        card.model.as_ref().map(Name::read).transpose()
    }
}
