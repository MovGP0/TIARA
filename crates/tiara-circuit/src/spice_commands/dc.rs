//! Sweep forms from `FUN_00edce00` and its nested helper `FUN_00edc9a0`.

// Model type keywords accepted by the shared sweep-target reader FUN_00edb780.
const MODEL_TYPES: &[&str] = &[
    "GASFET", "NMF", "PMF", "CAP", "C", "IND", "RES", "R", "D", "NPN", "PNP", "LPNP", "NJF", "PJF",
    "NMOS", "PMOS", "VSWITCH", "ISWITCH", "SW", "CSW", "CORE", "UGATE", "UTGATE", "UEFF", "UGFF",
    "UIO", "DINPUT", "DOUTPUT", "TRN", "LTRA", "TXL",
];

/// The values at which to sample a DC sweep.
#[derive(Debug, Clone, PartialEq)]
pub enum Sampling {
    /// The entered increment. TINA-format export uses a positive magnitude
    /// even when the range descends.
    Linear {
        start: f64,
        end: f64,
        increment: f64,
    },
    /// The point count supplied for a logarithmic sweep.
    Decade { start: f64, end: f64, points: u32 },
    /// Explicit values in directive order.
    List(Vec<f64>),
}

/// The circuit quantity varied by the sweep.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Named(String),
    Temperature,
    GlobalParameter(String),
    ModelParameter {
        model_type: String,
        model: String,
        parameter: String,
    },
}

/// One sweep. Endpoint or list order defines the sampling order.
#[derive(Debug, Clone, PartialEq)]
pub struct Sweep {
    pub target: Target,
    pub sampling: Sampling,
}

/// One main sweep and an optional nested sweep, in directive order.
#[derive(Debug, Clone, PartialEq)]
pub struct Arguments {
    pub main: Sweep,
    pub nested: Option<Sweep>,
}

/// Parses the LIN, DEC and LIST forms of a `.dc` directive.
///
/// # Errors
/// Reports an incomplete sweep, unsupported mode, invalid identifier or range.
pub fn parse(source: &str) -> Result<Arguments, String> {
    let mut tokens = tokens(super::before_comment(source)).peekable();
    let main = sweep(&mut tokens).map_err(|error| format!(".dc main sweep {error}"))?;
    if let Sampling::List(values) = &main.sampling
        && let Some(value) = list_reversal(values)
    {
        return Err(format!(
            ".dc main sweep list changes direction at value {value}"
        ));
    }
    let nested = if tokens.peek().is_some() {
        Some(sweep(&mut tokens).map_err(|error| format!(".dc nested sweep {error}"))?)
    } else {
        None
    };
    if let Some(extra) = tokens.next() {
        return Err(format!(
            ".dc unexpected argument {extra:?} after the nested sweep"
        ));
    }
    Ok(Arguments { main, nested })
}

/// One-based position of the first value that reverses a main sweep list.
#[must_use]
pub fn list_reversal(values: &[f64]) -> Option<usize> {
    let [first, second, ..] = values else {
        return None;
    };
    // FUN_014e43c0 treats equality as increasing. The nested appender
    // allows arbitrary order instead.
    let increasing = first <= second;
    values
        .windows(2)
        .skip(1)
        .position(|pair| (pair[0] <= pair[1]) != increasing)
        .map(|index| index + 3)
}

fn tokens(mut source: &str) -> impl Iterator<Item = &str> + Clone {
    std::iter::from_fn(move || {
        source = source.trim_ascii_start();
        if source.is_empty() {
            return None;
        }
        let end = if source.starts_with(['(', ')']) {
            1
        } else {
            source
                .find(|character: char| {
                    character.is_ascii_whitespace() || matches!(character, '(' | ')')
                })
                .unwrap_or(source.len())
        };
        let (token, remaining) = source.split_at(end);
        source = remaining;
        Some(token)
    })
}

fn sweep<'a>(tokens: &mut (impl Iterator<Item = &'a str> + Clone)) -> Result<Sweep, String> {
    let first = tokens
        .next()
        .ok_or("requires a source name or sweep target")?;
    let decade = first.eq_ignore_ascii_case("DEC");
    let source = if decade || first.eq_ignore_ascii_case("LIN") {
        tokens
            .next()
            .ok_or("requires a source name or sweep target")?
    } else {
        first
    };
    if source.eq_ignore_ascii_case("LIST") {
        return Err("requires LIST after the sweep target".into());
    }
    if ["OCT", "LIN", "DEC"]
        .iter()
        .any(|keyword| source.eq_ignore_ascii_case(keyword))
    {
        return Err(format!("syntax for {source:?} is unavailable"));
    }
    let target = target(source, tokens)?;

    let first_value = tokens.next();
    if first_value.is_some_and(|word| word.eq_ignore_ascii_case("LIST")) {
        let values = tokens
            .enumerate()
            .map(|(index, token)| {
                super::parse_number(token)
                    .map_err(|error| format!("list value {}: {error}", index + 1))
            })
            .collect::<Result<Vec<_>, _>>()?;
        if values.is_empty() {
            return Err("requires at least one LIST value".into());
        }
        return Ok(Sweep {
            target,
            sampling: Sampling::List(values),
        });
    }

    let start = number(first_value, "start value")?;
    let end = number(tokens.next(), "end value")?;
    let sampling = if decade {
        let token = tokens.next().ok_or("is missing its point count")?;
        let points =
            super::positive_count(token).map_err(|error| format!("point count: {error}"))?;
        if start <= 0.0 || end <= start {
            return Err("requires 0 < start value < end value for DEC".into());
        }
        Sampling::Decade { start, end, points }
    } else {
        let increment = number(tokens.next(), "increment")?;
        if start
            .partial_cmp(&end)
            .is_some_and(std::cmp::Ordering::is_eq)
        {
            return Err("start and end must differ".into());
        }
        if increment == 0.0 || (start < end && increment < 0.0) {
            return Err("increment must be nonzero and agree with the sweep direction".into());
        }
        Sampling::Linear {
            start,
            end,
            increment,
        }
    };
    Ok(Sweep { target, sampling })
}

fn target<'a>(
    source: &str,
    tokens: &mut (impl Iterator<Item = &'a str> + Clone),
) -> Result<Target, String> {
    if source.eq_ignore_ascii_case("TEMP") {
        return Ok(Target::Temperature);
    }
    if source.eq_ignore_ascii_case("PARAM") {
        return name(tokens.next(), "global parameter name").map(Target::GlobalParameter);
    }
    // R and RES are legal resistor names. Preserve the model form
    // R LIST(parameter) when the model happens to be named LIST.
    if source.eq_ignore_ascii_case("R") || source.eq_ignore_ascii_case("RES") {
        let mut ahead = tokens.clone();
        if let Some(first) = ahead.next()
            && (super::parse_number(first).is_ok()
                || (first.eq_ignore_ascii_case("LIST") && ahead.next() != Some("(")))
        {
            return Ok(Target::Named(source.to_owned()));
        }
    }
    if MODEL_TYPES
        .iter()
        .any(|kind| source.eq_ignore_ascii_case(kind))
    {
        let model = name(tokens.next(), "model name")?;
        if tokens.next() != Some("(") {
            return Err("requires '(' before the model parameter".into());
        }
        let parameter = name(tokens.next(), "model parameter name")?;
        if tokens.next() != Some(")") {
            return Err("requires ')' after the model parameter".into());
        }
        return Ok(Target::ModelParameter {
            model_type: source.to_owned(),
            model,
            parameter,
        });
    }
    name(Some(source), "source name").map(Target::Named)
}

fn name(token: Option<&str>, field: &str) -> Result<String, String> {
    let token = token.ok_or_else(|| format!("is missing its {field}"))?;
    if super::identifier(token)
        && token.starts_with(|character: char| character.is_ascii_alphabetic())
    {
        Ok(token.to_owned())
    } else {
        Err(format!("{field} {token:?} is invalid"))
    }
}

fn number(token: Option<&str>, name: &str) -> Result<f64, String> {
    let token = token.ok_or_else(|| format!("is missing its {name}"))?;
    super::parse_number(token).map_err(|error| format!("{name}: {error}"))
}
