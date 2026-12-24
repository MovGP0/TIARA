//! Reduce equal parallel branches to terminal quantities once, before
//! constructing any DC, AC, noise or transient circuit.
use super::{Diagnostic, Name, Symbols, Token, number, problem};
use tiara_format_spice::passive;

pub(super) struct Winding {
    pub name: String,
    pub henries: f64,
    pub multiplier: f64,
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
