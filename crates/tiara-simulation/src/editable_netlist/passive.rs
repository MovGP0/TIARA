//! Reduce equal parallel branches to terminal quantities once, before
//! constructing any DC, AC, noise or transient circuit.
use super::{Diagnostic, Name, Symbols, Token, number, problem};
use tiara_format_spice::passive;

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

fn at_temperature(
    nominal: f64,
    options: &passive::Options<'_>,
    at: &Token<'_>,
) -> Result<(f64, f64), Diagnostic> {
    let scale = scalar(options.scale.as_ref(), 1.)?;
    if let Some(s) = &options.scale
        && scale <= 0.
    {
        return Err(Diagnostic::at(&s.value, "Passive SCALE must be positive."));
    }
    let tc1 = scalar(options.tc1.as_ref(), 0.)?;
    let tc2 = scalar(options.tc2.as_ref(), 0.)?;
    let rise = scalar(options.dtemp.as_ref(), 0.)?;
    // TEMP overrides DTEMP regardless of their order on the card.
    let celsius = scalar(options.temp.as_ref(), AMBIENT + rise)?;
    let delta = celsius - AMBIENT;
    let kelvin = celsius + 273.15;
    if !kelvin.is_finite() || kelvin <= 0. {
        let field = options.temp.as_ref().or(options.dtemp.as_ref());
        return Err(Diagnostic::at(
            field.map_or(at, |a| &a.value),
            "Passive temperature must be above absolute zero.",
        ));
    }
    let factor = tc2.mul_add(delta, tc1).mul_add(delta, 1.);
    let adjusted = nominal * scale * factor;
    if adjusted <= 0. || !adjusted.is_finite() {
        let field = options
            .tc2
            .as_ref()
            .or(options.tc1.as_ref())
            .or(options.scale.as_ref());
        return Err(Diagnostic::at(
            field.map_or(at, |a| &a.value),
            "Scaled passive value at this temperature must be finite and positive.",
        ));
    }
    Ok((adjusted, kelvin))
}

impl Symbols {
    pub(super) fn passive(
        &mut self,
        reference: &Name,
        kind: u8,
        args: &[Token<'_>],
        words: &mut Vec<String>,
    ) -> Result<(), Diagnostic> {
        let value = number(&args[0])?;
        if value <= 0. {
            return Err(Diagnostic::at(
                &args[0],
                "Expected a positive component value.",
            ));
        }
        let options = passive::options(&args[1..]).map_err(problem)?;
        let (value, kelvin) = at_temperature(value, &options, &args[0])?;
        if kind == b'R' && (options.temp.is_some() || options.dtemp.is_some()) {
            self.resistor_temperatures
                .insert(reference.text.clone(), kelvin);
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
                name: reference.text.clone(),
                henries: effective,
                multiplier,
            });
        }
        Ok(())
    }
}
