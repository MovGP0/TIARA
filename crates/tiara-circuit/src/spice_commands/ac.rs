//! Frequency sweep directive decoded by `FUN_00edce00` and `FUN_014e44c0`.

use crate::spice_netlist::Sweep;

/// Validated AC frequencies in hertz and the directive count.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Arguments {
    pub sweep: Sweep,
    /// Intervals across the full range. The native solver includes both bounds.
    /// `FUN_014e44c0` stores this count and `FUN_01393170` passes it to `FUN_017c58f0`.
    pub points: u32,
    pub start_hz: f64,
    pub end_hz: f64,
}

/// Parses the value field of a `.ac` directive.
///
/// # Errors
/// Refuses unsupported sweep modes, nonpositive counts and invalid bounds.
pub fn parse(source: &str) -> Result<Arguments, String> {
    let tokens = super::before_comment(source)
        .split_ascii_whitespace()
        .collect::<Vec<_>>();
    let [mode, points, start, end] = tokens.as_slice() else {
        return Err(
            ".ac requires a sweep type, point count, start frequency and end frequency".into(),
        );
    };
    let sweep = match mode.to_ascii_uppercase().as_str() {
        "LIN" => Sweep::Linear,
        "DEC" => Sweep::Decade,
        "OCT" => return Err(".ac OCT sweep is unsupported by TINA".into()),
        _ => return Err(format!(".ac sweep type {mode:?} must be LIN or DEC")),
    };
    let points =
        super::positive_count(points).map_err(|error| format!(".ac point count: {error}"))?;
    let start_hz =
        super::parse_number(start).map_err(|error| format!(".ac start frequency: {error}"))?;
    let end_hz = super::parse_number(end).map_err(|error| format!(".ac end frequency: {error}"))?;
    if start_hz <= 0.0 || end_hz <= start_hz {
        return Err(".ac requires 0 < start frequency < end frequency".into());
    }
    Ok(Arguments {
        sweep,
        points,
        start_hz,
        end_hz,
    })
}
