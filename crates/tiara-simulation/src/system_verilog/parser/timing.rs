use super::Parser;

#[derive(Clone, Copy)]
pub(super) struct Scale {
    pub(super) unit_ps: u64,
    pub(super) precision_ps: u64,
}

impl Default for Scale {
    fn default() -> Self {
        Self {
            unit_ps: 1_000,
            precision_ps: 1,
        }
    }
}

impl Scale {
    fn checked(self) -> Result<Self, String> {
        if self.precision_ps > self.unit_ps {
            return Err("Time precision must be at least as fine as the time unit.".into());
        }
        Ok(self)
    }
}

fn unit(word: &str) -> Result<u64, String> {
    match word {
        "ps" => Ok(1),
        "ns" => Ok(1_000),
        "us" => Ok(1_000_000),
        "ms" => Ok(1_000_000_000),
        "s" => Ok(1_000_000_000_000),
        _ => Err(format!(
            "Unsupported time unit '{word}'. Use ps, ns, us, ms or s."
        )),
    }
}

fn decimal(word: &str) -> Result<(&str, &str), String> {
    let count = word.bytes().take_while(u8::is_ascii_digit).count();
    if count == 0 {
        return Err(format!("Expected decimal time, found '{word}'."));
    }
    Ok(word.split_at(count))
}

impl Parser<'_, '_> {
    pub(super) fn timescale(&mut self) -> Result<Scale, String> {
        let unit_ps = self.interval()?;
        self.require("/")?;
        let precision_ps = self.interval()?;
        Scale {
            unit_ps,
            precision_ps,
        }
        .checked()
    }

    pub(super) fn time_declarations(&mut self) -> Result<Scale, String> {
        let mut scale = self.scale;
        let mut got_unit = false;
        let mut got_precision = false;
        while matches!(self.peek(), "timeunit" | "timeprecision") {
            if self.take("timeunit") {
                if got_unit {
                    return Err("Duplicate timeunit.".into());
                }
                scale.unit_ps = self.interval()?;
                got_unit = true;
                if !self.take("/") {
                    self.require(";")?;
                    continue;
                }
            } else {
                self.require("timeprecision")?;
            }
            if got_precision {
                return Err("Duplicate timeprecision.".into());
            }
            scale.precision_ps = self.interval()?;
            got_precision = true;
            self.require(";")?;
        }
        scale.checked()
    }

    fn interval(&mut self) -> Result<u64, String> {
        let (digits, suffix) = decimal(self.peek())?;
        let factor = match digits {
            "1" => 1,
            "10" => 10,
            "100" => 100,
            _ => {
                return Err(format!(
                    "Time scale factor '{digits}' must be 1, 10 or 100."
                ));
            }
        };
        self.words = &self.words[1..];
        let size = if suffix.is_empty() {
            let size = unit(self.peek())?;
            self.words = &self.words[1..];
            size
        } else {
            unit(suffix)?
        };
        Ok(factor * size)
    }

    /// Convert decimal source time directly to ticks. Truncating only beyond
    /// the first discarded digit gives exact half-up rounding at any scale.
    pub(super) fn delay(&mut self, continuous: bool) -> Result<u64, String> {
        let pos = self.pos();
        self.require("#")?;
        let grouped = self.take("(");
        let token = self.peek();
        let (digits, mut suffix) = decimal(token)?;
        self.words = &self.words[1..];
        let mut fraction = "";
        if let [".", next, ..] = self.words
            && suffix.is_empty()
        {
            if token.as_ptr().addr() + token.len() + 1 != next.as_ptr().addr() {
                return Err("Spaces in decimal delay.".into());
            }
            (fraction, suffix) = decimal(next)?;
            self.words = &self.words[2..];
        }
        let size = if suffix.is_empty() {
            self.scale.unit_ps
        } else {
            unit(suffix).inspect_err(|_| self.error_at = Some(pos))?
        };
        if grouped {
            self.require(")")?;
        }
        let Some(delay) = rounded_ps(digits, fraction, size, self.scale.precision_ps) else {
            self.error_at = Some(pos);
            return Err("Delay exceeds the picosecond time range.".into());
        };
        if delay == 0 && !continuous {
            self.error_at = Some(pos);
            return Err("Procedural #0 delays (including rounded delays) are unsupported.".into());
        }
        Ok(delay)
    }
}

fn rounded_ps(whole: &str, fraction: &str, unit_ps: u64, precision_ps: u64) -> Option<u64> {
    // All supported scales are powers of ten. Tenths of a ps retain every
    // relevant guard digit, including for large delays beyond f64 precision.
    let mut weight = u128::from(unit_ps) * 10;
    let mut tenths = u128::from(whole.parse::<u64>().ok()?) * weight;
    for digit in fraction.bytes() {
        weight /= 10;
        if weight == 0 {
            break;
        }
        tenths += u128::from(digit - b'0') * weight;
    }
    let quantum = u128::from(precision_ps) * 10;
    let ticks = (tenths + quantum / 2) / quantum;
    u64::try_from(ticks * u128::from(precision_ps)).ok()
}
