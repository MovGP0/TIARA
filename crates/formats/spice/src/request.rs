use super::{Card, invalid};
use std::fmt::{self, Write as _};
use std::io;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scale {
    Decade,
    Octave,
    Linear,
}

impl Scale {
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Decade => "DEC",
            Self::Octave => "OCT",
            Self::Linear => "LIN",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Startup {
    Uic,
    SkipBp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DcRange {
    pub source: String,
    pub from: String,
    pub to: String,
    pub step: String,
}

impl fmt::Display for DcRange {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            out,
            "{} {} {} {}",
            self.source, self.from, self.to, self.step
        )
    }
}

/// Preserve numeric tokens (including engineering suffixes) without assigning
/// solver defaults. Transient times are in seconds, AC bounds in hertz.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Analysis {
    OperatingPoint,
    Ac {
        scale: Scale,
        points: u32,
        from: String,
        to: String,
    },
    Dc {
        linear_keyword: bool,
        main: DcRange,
        nested: Option<DcRange>,
    },
    Transient {
        step: String,
        stop: String,
        start: Option<String>,
        max_step: Option<String>,
        startup: Option<Startup>,
    },
}

impl Analysis {
    /// Interpret a standard top-level analysis. Unrelated cards remain opaque.
    /// # Errors
    /// Reports invalid arity, sweep mode or point count for a known analysis.
    pub fn parse(card: Card<'_>) -> io::Result<Option<Self>> {
        let Card::Directive { keyword, arguments } = card else {
            return Ok(None);
        };
        let keyword = keyword.to_ascii_uppercase();
        if !matches!(keyword.as_str(), ".OP" | ".AC" | ".DC" | ".TRAN") {
            return Ok(None);
        }
        let source = arguments
            .split_once(';')
            .map_or(arguments, |(value, _)| value);
        let tokens: Vec<_> = source
            .split_ascii_whitespace()
            .take_while(|word| !word.starts_with('$'))
            .collect();
        let bad = || invalid(format!("Invalid {keyword} arguments: {arguments}"));
        let analysis = match (keyword.as_str(), tokens.as_slice()) {
            (".OP", []) => Self::OperatingPoint,
            (".AC", [mode, points, from, to]) => {
                let scale = match mode.to_ascii_uppercase().as_str() {
                    "DEC" => Scale::Decade,
                    "LIN" => Scale::Linear,
                    "OCT" => Scale::Octave,
                    _ => return Err(bad()),
                };
                let points = points
                    .parse::<u32>()
                    .ok()
                    .filter(|n| *n > 0)
                    .ok_or_else(bad)?;
                Self::Ac {
                    scale,
                    points,
                    from: (*from).into(),
                    to: (*to).into(),
                }
            }
            (".DC", fields) => {
                let linear_keyword = fields
                    .first()
                    .is_some_and(|field| field.eq_ignore_ascii_case("LIN"));
                let values = &fields[usize::from(linear_keyword)..];
                if !matches!(values.len(), 4 | 8) {
                    return Err(bad());
                }
                let range = |fields: &[&str]| DcRange {
                    source: fields[0].into(),
                    from: fields[1].into(),
                    to: fields[2].into(),
                    step: fields[3].into(),
                };
                Self::Dc {
                    linear_keyword,
                    main: range(values),
                    nested: (values.len() == 8).then(|| range(&values[4..])),
                }
            }
            (".TRAN", fields) => {
                let startup = match fields
                    .last()
                    .map(|value| value.to_ascii_uppercase())
                    .as_deref()
                {
                    Some("UIC") => Some(Startup::Uic),
                    Some("SKIPBP") => Some(Startup::SkipBp),
                    _ => None,
                };
                let values = &fields[..fields.len() - usize::from(startup.is_some())];
                if !(2..=4).contains(&values.len()) {
                    return Err(bad());
                }
                Self::Transient {
                    step: values[0].into(),
                    stop: values[1].into(),
                    start: values.get(2).map(|s| (*s).into()),
                    max_step: values.get(3).map(|s| (*s).into()),
                    startup,
                }
            }
            _ => return Err(bad()),
        };
        Ok(Some(analysis))
    }
}

impl fmt::Display for Analysis {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OperatingPoint => out.write_str(".OP"),
            Self::Ac {
                scale,
                points,
                from,
                to,
            } => write!(out, ".AC {} {points} {from} {to}", scale.word()),
            Self::Dc {
                linear_keyword,
                main,
                nested,
            } => {
                out.write_str(if *linear_keyword { ".DC LIN " } else { ".DC " })?;
                write!(out, "{main}")?;
                if let Some(range) = nested {
                    write!(out, " {range}")?;
                }
                Ok(())
            }
            Self::Transient {
                step,
                stop,
                start,
                max_step,
                startup,
            } => {
                write!(out, ".TRAN {step} {stop}")?;
                if let Some(start) = start {
                    write!(out, " {start}")?;
                } else if max_step.is_some() {
                    out.write_str(" 0")?;
                }
                if let Some(max_step) = max_step {
                    write!(out, " {max_step}")?;
                }
                if let Some(kind) = startup {
                    out.write_char(' ')?;
                    out.write_str(match kind {
                        Startup::Uic => "UIC",
                        Startup::SkipBp => "SKIPBP",
                    })?;
                }
                Ok(())
            }
        }
    }
}
