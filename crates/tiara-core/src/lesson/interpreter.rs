//! Convert an isolated interpreter run to the same input as the manual
//! measurement form. Only the session knows the teacher's expected result.
use super::session::Answer;
use crate::interpreter::{Bindings, run_assessment};

#[derive(Debug, Clone, serde::Serialize)]
pub struct Output {
    pub answer: Answer,
    pub submit: bool,
}

/// Execute a DC or AC task with only its own circuit bindings. Result and
/// Result2 return a draft. Submit and Submit2 request immediate submission.
/// # Errors
/// Returns a diagnostic for invalid programs, units or task mismatches.
/// The caller must leave the student's attempt untouched in these cases.
pub fn evaluate_bound(source: &str, ac: bool, bindings: &Bindings) -> Result<Output, String> {
    let result = run_assessment(source, bindings)
        .map_err(|why| format!("Line {}, column {}. {}", why.line, why.column, why.message))?;
    let (value, unit) = measurement(result.value, &result.unit)?;
    let answer = match (ac, result.phase) {
        (false, None) => Answer::Dc { value, unit },
        (true, Some((angle, angle_unit))) => {
            if value < 0.0 {
                return Err("The AC peak amplitude cannot be negative.".into());
            }
            let phase = match angle_unit.as_str() {
                "deg" | "°" => angle,
                "rad" => angle.to_degrees(),
                _ => return Err("Give the phase in [deg], [°] or [rad].".into()),
            };
            if !phase.is_finite() {
                return Err("The phase must be finite in degrees.".into());
            }
            Answer::Ac { value, unit, phase }
        }
        (true, None) => {
            return Err("Use Result2 or Submit2 with peak amplitude and phase for AC.".into());
        }
        (false, Some(_)) => return Err("Use Result or Submit with one value for DC.".into()),
    };
    Ok(Output {
        answer,
        submit: result.submit,
    })
}

fn measurement(value: f64, text: &str) -> Result<(f64, String), String> {
    let (prefix, unit) = super::UNITS
        .iter()
        .find_map(|&unit| text.strip_suffix(unit).map(|prefix| (prefix, unit)))
        .or_else(|| text.strip_suffix('Ω').map(|prefix| (prefix, "Ohm")))
        .ok_or_else(|| {
            format!(
                "Unknown unit [{text}]. Units are case sensitive. Use V, A, Ohm, W, Hz, F or H."
            )
        })?;
    let scale = match prefix {
        "" => 1.0,
        "Q" => 1e30,
        "R" => 1e27,
        "Y" => 1e24,
        "Z" => 1e21,
        "E" => 1e18,
        "P" => 1e15,
        "T" => 1e12,
        "G" => 1e9,
        "M" => 1e6,
        "k" => 1e3,
        "h" => 1e2,
        "da" => 1e1,
        "d" => 1e-1,
        "c" => 1e-2,
        "m" => 1e-3,
        "u" | "µ" | "μ" => 1e-6,
        "n" => 1e-9,
        "p" => 1e-12,
        "f" => 1e-15,
        "a" => 1e-18,
        "z" => 1e-21,
        "y" => 1e-24,
        "r" => 1e-27,
        "q" => 1e-30,
        _ => {
            return Err(format!(
                "Unknown SI prefix in [{text}]. Check the unit and its case."
            ));
        }
    };
    let scaled = value * scale;
    if !scaled.is_finite() || (value != 0.0 && scaled == 0.0) {
        return Err("The measurement is out of range after unit conversion.".into());
    }
    Ok((scaled, unit.to_owned()))
}

#[cfg(test)]
mod tests;
