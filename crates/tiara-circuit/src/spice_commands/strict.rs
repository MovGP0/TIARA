//! Strict validation of executable cards. Editor table placeholders are
//! handled separately by the command entry UI.
use super::{Directives, ac, dc, noise, transient};
use std::num::NonZeroU32;
use std::ops::Range;
use tiara_format_spice::source::{Record, Source, Token};

#[derive(Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub bytes: Range<usize>,
    pub message: String,
}

impl Diagnostic {
    #[must_use]
    pub fn at(token: &Token<'_>, message: impl Into<String>) -> Self {
        Self {
            bytes: token.bytes.clone(),
            message: message.into(),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Location {
    pub keyword: String,
    pub bytes: Range<usize>,
    pub arguments: Vec<Range<usize>>,
}

#[derive(Debug, Default)]
pub struct Analyses {
    pub temperatures: Temperatures,
    pub numerical: NumericalOptions,
    /// Original PIVTOL key for an absolute pivot rejection at run time.
    pub pivot_key: Option<Range<usize>>,
    pub operating_point: bool,
    /// Optional SPICE sweep on the noise card, independent of the TINA .AC sweep.
    pub noise_sweep: Option<ac::Arguments>,
    pub requests: Directives,
    pub locations: Vec<Location>,
}

/// Independent SPICE defaults, in degrees Celsius. A sweep changes the
/// ambient value only. A model may specify its own reference temperature.
#[derive(Debug, Default, Clone, Copy)]
pub struct Temperatures {
    ambient: Option<f64>,
    nominal: Option<f64>,
}

impl Temperatures {
    #[must_use]
    pub fn ambient(self) -> f64 {
        self.ambient.unwrap_or(27.)
    }

    #[must_use]
    pub fn nominal(self) -> f64 {
        self.nominal.unwrap_or(27.)
    }
}

/// Numerical controls are local to the deck. An absent value preserves the
/// solver default, including when a sweep rebuilds the model declarations.
#[derive(Debug, Default, Clone, Copy)]
pub struct NumericalOptions {
    /// GMIN in siemens, with zero explicitly disabling the junction shunt.
    pub junction_shunt: Option<f64>,
    /// ABSTOL in amperes.
    pub absolute_current: Option<f64>,
    /// VNTOL in volts.
    pub absolute_voltage: Option<f64>,
    /// RELTOL as a fraction of the comparison scale.
    pub relative: Option<f64>,
    /// PIVREL, minimum fraction of the active column maximum.
    pub pivot_relative: Option<f64>,
    /// PIVTOL in the units of the original matrix coefficient.
    pub pivot_absolute: Option<f64>,
    pub iterations: IterationLimits,
    pub transient: TransientTolerances,
}

/// Optional local error controls, independent of the Newton stopping criteria.
#[derive(Debug, Default, PartialEq, Clone, Copy)]
pub struct TransientTolerances {
    /// CHGTOL, in coulombs.
    pub charge: Option<f64>,
    /// TRTOL, a dimensionless multiplier.
    pub truncation: Option<f64>,
}

impl TransientTolerances {
    #[must_use]
    pub const fn configured(self) -> bool {
        self.charge.is_some() || self.truncation.is_some()
    }
}

/// Newton trials per solve. The three analysis contexts are independent.
#[derive(Debug, Default, PartialEq, Eq, Clone, Copy)]
pub struct IterationLimits {
    pub bias: Option<NonZeroU32>,
    pub sweep: Option<NonZeroU32>,
    pub step: Option<NonZeroU32>,
}

fn read_limit(
    key: &str,
    slot: &mut Option<NonZeroU32>,
    name: &Token<'_>,
    value: Option<&Token<'_>>,
) -> Result<(), Diagnostic> {
    if slot.is_some() {
        return Err(Diagnostic::at(name, format!("Duplicate .OPTIONS {key}.")));
    }
    let invalid = || {
        Diagnostic::at(
            value.unwrap_or(name),
            format!(".OPTIONS {key} must be an integer from 1 to 10000."),
        )
    };
    let count = value
        .and_then(|v| super::parse_number(v.text).ok())
        .filter(|n| (1.0..=10_000.).contains(n) && n.fract() == 0.)
        .ok_or_else(invalid)?;
    // Integral and in the Netlist Editor's bounds above, including scaled values.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let limit = NonZeroU32::new(count as u32);
    *slot = limit;
    Ok(())
}

impl Analyses {
    fn read_options(&mut self, record: &Record<'_>) -> Result<(), Diagnostic> {
        let entries = tiara_format_spice::options::parse(record).map_err(|why| Diagnostic {
            bytes: why.bytes,
            message: format!(".OPTIONS: {}", why.message),
        })?;
        for entry in entries {
            let name = &entry.name;
            let key = name.text.to_ascii_uppercase();
            let limits = &mut self.numerical.iterations;
            let limit = match key.as_str() {
                "ITL1" => Some(&mut limits.bias),
                "ITL2" => Some(&mut limits.sweep),
                "ITL4" => Some(&mut limits.step),
                _ => None,
            };
            if let Some(slot) = limit {
                read_limit(&key, slot, name, entry.value.as_ref())?;
                continue;
            }
            let slot = match key.as_str() {
                "TEMP" => &mut self.temperatures.ambient,
                "TNOM" => &mut self.temperatures.nominal,
                "GMIN" => &mut self.numerical.junction_shunt,
                "ABSTOL" => &mut self.numerical.absolute_current,
                "VNTOL" => &mut self.numerical.absolute_voltage,
                "RELTOL" => &mut self.numerical.relative,
                "PIVREL" => &mut self.numerical.pivot_relative,
                "PIVTOL" => &mut self.numerical.pivot_absolute,
                "CHGTOL" => &mut self.numerical.transient.charge,
                "TRTOL" => &mut self.numerical.transient.truncation,
                _ => {
                    return Err(Diagnostic::at(
                        name,
                        format!("Unsupported .OPTIONS setting {key}."),
                    ));
                }
            };
            if slot.is_some() {
                return Err(Diagnostic::at(name, format!("Duplicate .OPTIONS {key}.")));
            }
            let value = entry.value.ok_or_else(|| {
                Diagnostic::at(name, format!(".OPTIONS {key} needs a numeric value."))
            })?;
            let number = super::parse_number(value.text)
                .map_err(|e| Diagnostic::at(&value, format!(".OPTIONS {key}: {e}")))?;
            let invalid = match key.as_str() {
                "TEMP" | "TNOM" if number <= -273.15 => Some("must be above absolute zero"),
                "GMIN" if number < 0. => Some("must be nonnegative (S)"),
                "ABSTOL" if number <= 0. => Some("must be positive (A)"),
                "PIVREL" if number <= 0. || number > 1. => {
                    Some("must be greater than zero and at most one")
                }
                "PIVTOL" | "TRTOL" if number <= 0. => Some("must be positive"),
                "CHGTOL" if number <= 0. => Some("must be positive (C)"),
                "VNTOL" if number <= 0. => Some("must be positive (V)"),
                "RELTOL" if number <= 0. || number >= 1. => {
                    Some("must be greater than zero and less than one")
                }
                _ => None,
            };
            if let Some(reason) = invalid {
                return Err(Diagnostic::at(&value, format!(".OPTIONS {key} {reason}.")));
            }
            *slot = Some(number);
            if key == "PIVTOL" {
                self.pivot_key = Some(name.bytes.clone());
            }
        }
        Ok(())
    }
}

fn invalid_argument<'a>(name: &str, record: &'a Record<'_>) -> Option<&'a Token<'a>> {
    let fields = &record.fields;
    match name {
        ".AC" => {
            let mode = fields.first()?;
            if !["LIN", "DEC"]
                .iter()
                .any(|s| mode.text.eq_ignore_ascii_case(s))
            {
                return Some(mode);
            }
            let count = fields.get(1)?;
            if super::positive_count(count.text).is_err() {
                return Some(count);
            }
            fields
                .iter()
                .skip(2)
                .find(|t| super::parse_number(t.text).is_err())
                .or_else(|| fields.get(4))
        }
        ".TRAN" => fields.iter().enumerate().find_map(|(i, t)| {
            let flag = i + 1 == fields.len()
                && (t.text.eq_ignore_ascii_case("UIC") || t.text.eq_ignore_ascii_case("SKIPBP"));
            (!flag && (i >= 4 || super::parse_number(t.text).is_err())).then_some(t)
        }),
        ".DC" => fields.iter().skip(1).find(|t| {
            t.text
                .starts_with(|c: char| c.is_ascii_digit() || matches!(c, '+' | '-' | '.'))
                && super::parse_number(t.text).is_err()
        }),
        _ => None,
    }
}

fn noise_request(
    args: &str,
    record: &Record<'_>,
) -> Result<(noise::Arguments, Option<ac::Arguments>), Diagnostic> {
    use crate::spice_netlist::Sweep;
    let input = args
        .split_once(')')
        .map_or("", |(_, tail)| tail.trim_start());
    let suffix = input
        .split_once(char::is_whitespace)
        .map_or("", |(_, tail)| tail);
    let probe = noise::parse(&args[..args.len() - suffix.len()])
        .map_err(|why| Diagnostic::at(&record.head, why))?;
    if suffix.is_empty() {
        return Ok((probe, None));
    }
    let fields = suffix.split_ascii_whitespace().collect::<Vec<_>>();
    let token = |i: usize| {
        record
            .fields
            .get(record.fields.len() - fields.len() + i)
            .unwrap_or(&record.head)
    };
    let [mode, count, start, end] = fields.as_slice() else {
        return Err(Diagnostic::at(
            token(0),
            ".NOISE requires LIN, DEC or OCT followed by count, start and stop.",
        ));
    };
    let sweep = match mode.to_ascii_uppercase().as_str() {
        "LIN" => Sweep::Linear,
        "DEC" => Sweep::Decade,
        "OCT" => Sweep::Octave,
        _ => {
            return Err(Diagnostic::at(
                token(0),
                "Unknown .NOISE sweep. Use LIN, DEC or OCT.",
            ));
        }
    };
    let points = super::positive_count(count).map_err(|why| Diagnostic::at(token(1), why))?;
    let start_hz = super::parse_number(start).map_err(|why| Diagnostic::at(token(2), why))?;
    let end_hz = super::parse_number(end).map_err(|why| Diagnostic::at(token(3), why))?;
    if start_hz <= 0.
        || end_hz < start_hz
        || (sweep == Sweep::Linear && points > 1 && end_hz <= start_hz)
    {
        return Err(Diagnostic::at(
            token(if start_hz <= 0. { 2 } else { 3 }),
            "Invalid .NOISE frequency range.",
        ));
    }
    Ok((
        probe,
        Some(ac::Arguments {
            sweep,
            points,
            start_hz,
            end_hz,
        }),
    ))
}

/// Capture all top-level analysis requests and their source positions.
/// Model definitions and component cards are validated by the circuit mapper.
///
/// # Errors
/// Refuse unknown controls, repeated analyses, invalid arguments and missing
/// or misplaced terminators before publishing any requests.
pub fn parse(source: &Source<'_>) -> Result<Analyses, Diagnostic> {
    let mut result = Analyses::default();
    let mut ended = false;
    for record in &source.records {
        let head = &record.head;
        if ended {
            return Err(Diagnostic::at(head, "Unexpected card after .END."));
        }
        if !head.text.starts_with('.') || head.text.eq_ignore_ascii_case(".MODEL") {
            continue;
        }
        let name = head.text.to_ascii_uppercase();
        if matches!(name.as_str(), ".END" | ".OP")
            && let Some(extra) = record.fields.first()
        {
            return Err(Diagnostic::at(extra, format!("{name} takes no arguments.")));
        }
        if name == ".OPTIONS" {
            result.read_options(record)?;
            continue;
        }
        if name == ".END" {
            ended = true;
            continue;
        }
        if result
            .locations
            .iter()
            .any(|l| l.keyword.eq_ignore_ascii_case(&name))
        {
            return Err(Diagnostic::at(head, format!("Duplicate {name} directive.")));
        }
        let args = record
            .fields
            .iter()
            .map(|t| t.text)
            .collect::<Vec<_>>()
            .join(" ");
        match name.as_str() {
            ".OP" => {
                result.operating_point = true;
                Ok(())
            }
            ".AC" => ac::parse(&args).map(|a| result.requests.ac = Some(a)),
            ".DC" => dc::parse(&args).map(|a| result.requests.dc = Some(a)),
            ".TRAN" => transient::parse(&args).map(|a| result.requests.transient = Some(a)),
            ".NOISE" => {
                let (probe, sweep) = noise_request(&args, record)?;
                result.requests.noise = Some(probe);
                result.noise_sweep = sweep;
                Ok(())
            }
            _ => {
                return Err(Diagnostic::at(
                    head,
                    format!("Unsupported directive {name}."),
                ));
            }
        }
        .map_err(|why| Diagnostic::at(invalid_argument(&name, record).unwrap_or(head), why))?;
        result.locations.push(Location {
            keyword: head.text.into(),
            bytes: record.bytes(),
            arguments: record.fields.iter().map(|t| t.bytes.clone()).collect(),
        });
    }
    if !ended {
        let end = source
            .records
            .last()
            .map_or(source.title.bytes.end, |r| r.bytes().end);
        return Err(Diagnostic {
            bytes: end..end,
            message: "Missing .END.".into(),
        });
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiara_format_spice::source::scan;

    #[test]
    fn typed_requests_preserve_exact_spelling_and_locations() {
        let text = "λ test\r\nVref a 0 1\n.oP\n.aC LIN 3 1k 1Meg\n.DC Vref LIST 0 1 4\n.TRAN 5n ; step\n+ 20u UIC\n.noise V(a, 0) Vref\n.end";
        let result = parse(&scan(text).unwrap()).unwrap();
        assert_eq!(result.locations.len(), 5);
        assert!(result.operating_point);
        assert_eq!(result.requests.ac.unwrap().points, 3);
        assert!(result.requests.transient.unwrap().startup_requested);
        assert_eq!(result.requests.noise.unwrap().source, "Vref");
        assert_eq!(result.locations[1].keyword, ".aC");
        assert_eq!(&text[result.locations[3].arguments[1].clone()], "20u");
        assert_eq!(
            &text[result.locations[3].bytes.clone()],
            ".TRAN 5n ; step\n+ 20u UIC"
        );
    }

    #[test]
    fn incomplete_duplicate_and_unavailable_cards_prevent_publication() {
        for (text, where_) in [
            ("T\n.tran\n.end", ".tran"),
            ("T\n.tran 1n\n+ 1e3k2\n.end", "1e3k2"),
            ("T\n.op\n.Op\n.end", ".Op"),
            ("T\n.AC lin bad 3 6\n.end", "bad"),
            ("T\n.dc V1 LIST 0 1k2k\n.end", "1k2k"),
            ("T\n.op 5\n.end", "5"),
            ("T\n.include other.cir\n.end", ".include"),
            ("T\n.end\nR1 a 0 2", "R1"),
            ("T\n.control\n.endc\n.end", ".control"),
            ("T\n.end stuff", "stuff"),
            ("T\n.op", ""),
        ] {
            let err = parse(&scan(text).unwrap()).unwrap_err();
            assert_eq!(&text[err.bytes], where_, "{text}");
        }
    }
}
