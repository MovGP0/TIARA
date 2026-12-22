//! Typed inputs to the transient branch of `FUN_00edce00` at `0x00EDCE00`.
//!
//! The text entry point accepts whitespace-separated SPICE literals and
//! the optional startup keyword. The positional decoder can also use a
//! numeric callback supplied by the caller.

/// Validated arguments for a temporary transient request. No document,
/// retained analysis settings or solver state is changed by decoding.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Arguments {
    /// Zero is valid. It must not be replaced with a fixed sample count.
    pub print_step: f64,
    pub final_time: f64,
    /// Defaults to zero when the optional positional argument is absent.
    pub no_print_until: f64,
    /// `None` means inherit the caller's existing ceiling/default, as the
    /// recovered parser and `FUN_014e45d0` at `0x014E45D0` do. It is not zero.
    pub step_ceiling: Option<f64>,
    /// `FUN_016babb0` at `0x016BABB0` and `FUN_016ba860` at `0x016BA860`
    /// return one presence flag for either keyword. They do not return the
    /// keyword's position in the alternatives. The analysis consumer must
    /// interpret that flag; it is not a retained settings enum ordinal.
    pub startup_requested: bool,
}

/// Parses the value field of a `.tran` directive. A semicolon starts an inline comment.
///
/// # Errors
/// Reports an invalid numeric token, argument count, startup keyword, or time range.
pub fn parse(source: &str) -> Result<Arguments, String> {
    let tokens = super::before_comment(source)
        .split_ascii_whitespace()
        .collect::<Vec<_>>();
    decode(&tokens, super::parse_number)
}

/// Decode the recovered positional inputs: print step, final time, optional
/// no-print time, optional step ceiling, and optional `UIC` or `SKIPBP`.
///
/// Numeric tokens are passed intact to the supplied decoder. The native
/// parser's numeric helper is `FUN_016a4200` at `0x016A4200`; the TIARA
/// expression evaluator is not a substitute for that grammar.
///
/// # Errors
/// Refuses missing or extra arguments, numeric decoding failures, nonfinite
/// values, negative print/no-print times, final time at or before the no-print
/// time, and a supplied nonpositive step ceiling. No partial result is returned.
pub fn decode(
    tokens: &[&str],
    number: impl Fn(&str) -> Result<f64, String>,
) -> Result<Arguments, String> {
    let (values, startup_requested) = match tokens.split_last() {
        Some((last, rest))
            if last.eq_ignore_ascii_case("UIC") || last.eq_ignore_ascii_case("SKIPBP") =>
        {
            (rest, true)
        }
        _ => (tokens, false),
    };
    if !(2..=4).contains(&values.len()) {
        return Err(
            ".tran requires two to four numeric arguments and an optional startup keyword"
                .to_owned(),
        );
    }

    let read = |index: usize, name: &str| -> Result<f64, String> {
        number(values[index])
            .map_err(|error| format!(".tran {name}: {error}"))
            .and_then(|value| {
                if value.is_finite() {
                    Ok(value)
                } else {
                    Err(format!(".tran {name} must be finite"))
                }
            })
    };
    let print_step = read(0, "print step")?;
    let final_time = read(1, "final time")?;
    let no_print_until = if values.len() >= 3 {
        read(2, "no-print time")?
    } else {
        0.0
    };
    let step_ceiling = if values.len() == 4 {
        Some(read(3, "step ceiling")?)
    } else {
        None
    };

    if print_step < 0.0 {
        return Err(".tran print step must be zero or positive".to_owned());
    }
    if no_print_until < 0.0 || final_time <= no_print_until {
        return Err(".tran requires 0 <= no-print time < final time".to_owned());
    }
    if step_ceiling.is_some_and(|ceiling| ceiling <= 0.0) {
        return Err(".tran step ceiling must be positive when supplied".to_owned());
    }

    Ok(Arguments {
        print_step,
        final_time,
        no_print_until,
        step_ceiling,
        startup_requested,
    })
}

#[cfg(test)]
mod tests;
