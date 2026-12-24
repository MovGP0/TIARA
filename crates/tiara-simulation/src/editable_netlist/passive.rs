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

// Value-only cards and models without TNOM use the same fixed reference.
const REFERENCE: f64 = 27.;

fn scalar(option: Option<&passive::Assignment<'_>>, default: f64) -> Result<f64, Diagnostic> {
    option.map_or(Ok(default), |a| number(&a.value))
}

/// Original coefficients and nominal value. Always start a trial at the
/// nominal value so nested sweeps never compound temperature changes.
#[derive(Debug)]
pub(super) struct Passive {
    kind: u8,
    nominal: f64,
    scale: f64,
    multiplier: f64,
    temp: Option<f64>,
    rise: f64,
    tnom: f64,
    tc1: f64,
    tc2: f64,
    tce: Option<f64>,
}

impl Passive {
    fn temperature(&self, ambient: f64) -> f64 {
        self.temp.unwrap_or(ambient + self.rise)
    }

    fn adjusted(&self, nominal: f64, celsius: f64) -> f64 {
        let delta = celsius - self.tnom;
        let factor = self.tce.map_or_else(
            || self.tc2.mul_add(delta, self.tc1).mul_add(delta, 1.),
            |exponent| 1.01_f64.powf(exponent * delta),
        );
        nominal * self.scale * factor
    }

    fn parallel(&self, value: f64) -> f64 {
        if self.kind == b'C' {
            value * self.multiplier
        } else {
            value / self.multiplier
        }
    }

    pub(super) fn dc_value(
        &self,
        value: Option<f64>,
        ambient: Option<f64>,
    ) -> Result<Option<f64>, &'static str> {
        let celsius = self.temperature(ambient.unwrap_or(REFERENCE));
        if !celsius.is_finite() || celsius <= -273.15 {
            return Err("temperature must be above absolute zero");
        }
        let effective = self.parallel(self.adjusted(value.unwrap_or(self.nominal), celsius));
        if !effective.is_finite() || effective <= 0. {
            return Err("effective value must be finite and positive");
        }
        if self.kind != b'R' {
            // At DC a capacitor is open and a winding is a short. Their
            // values must still be physically valid at this temperature.
            return Ok(None);
        }
        if !effective.recip().is_finite() {
            return Err("conductance exceeds the numeric range");
        }
        Ok(Some(effective))
    }
}

fn at_temperature(
    kind: u8,
    nominal: f64,
    model: &Parameters,
    options: &passive::Options<'_>,
    at: &Token<'_>,
) -> Result<(Passive, f64, f64), Diagnostic> {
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
    let temp = options
        .temp
        .as_ref()
        .map(|a| number(&a.value))
        .transpose()?;
    let tce = options
        .tce
        .as_ref()
        .map(|a| number(&a.value))
        .transpose()?
        .or(model.tce);
    let params = Passive {
        kind,
        nominal,
        scale,
        multiplier: 1.,
        temp,
        rise,
        tnom: model.tnom.unwrap_or(REFERENCE),
        tc1,
        tc2,
        tce,
    };
    let celsius = params.temperature(REFERENCE);
    let kelvin = celsius + 273.15;
    if !kelvin.is_finite() || kelvin <= 0. {
        let field = options.temp.as_ref().or(options.dtemp.as_ref());
        return Err(Diagnostic::at(
            field.map_or(at, |a| &a.value),
            "Passive temperature must be above absolute zero.",
        ));
    }
    let adjusted = params.adjusted(nominal, celsius);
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
    Ok((params, adjusted, kelvin))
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
        let (mut params, value, kelvin) = at_temperature(kind, value, model, &options, &args[0])?;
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
            params.multiplier = m;
            let scaled = params.parallel(value);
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
        self.passive_values.insert(head.text.to_owned(), params);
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
