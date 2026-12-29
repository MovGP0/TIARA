use super::Parser;

impl Parser<'_, '_> {
    pub(super) fn timescale(&mut self) -> Result<(), String> {
        self.unit_ps = self.scale()?;
        self.require("/")?;
        self.precision_ps = self.scale()?;
        if self.precision_ps > self.unit_ps {
            return Err("Verilog time precision exceeds the unit.".into());
        }
        Ok(())
    }

    fn scale(&mut self) -> Result<u64, String> {
        let word = self.peek();
        let digits = word.trim_end_matches(|c: char| c.is_ascii_alphabetic());
        let factor = match digits {
            "1" => 1,
            "10" => 10,
            "100" => 100,
            _ => return Err("Use 1, 10 or 100 as a Verilog timescale factor.".into()),
        };
        self.words = &self.words[1..];
        let unit = if digits.len() == word.len() {
            let unit = self.peek();
            self.words = self.words.get(1..).unwrap_or_default();
            unit
        } else {
            &word[digits.len()..]
        };
        let multiplier = match unit {
            "s" => 1_000_000_000_000,
            "ms" => 1_000_000_000,
            "us" => 1_000_000,
            "ns" => 1000,
            "ps" => 1,
            _ => return Err("Use s, ms, us, ns or ps for the Verilog timescale.".into()),
        };
        Ok(factor * multiplier)
    }

    pub(super) fn delay(&mut self) -> Result<u64, String> {
        if !self.take("#") {
            return Ok(0);
        }
        let grouped = self.take("(");
        let literal = &self.source[self.offset()..];
        let whole = self.peek();
        let base = whole
            .parse::<u64>()
            .map_err(|_| "Use a non-negative decimal delay.")?
            .checked_mul(self.unit_ps)
            .ok_or("Verilog delay exceeds the supported range.")?;
        self.words = &self.words[1..];
        let mut ticks = base;
        if self.take(".") {
            let fraction = self.peek();
            if fraction.is_empty()
                || !fraction.bytes().all(|b| b.is_ascii_digit())
                || !literal[whole.len()..].starts_with(&format!(".{fraction}"))
            {
                return Err("Use a decimal delay such as #0.5.".into());
            }
            // Both the unit and precision are powers of ten. Adding each
            // digit in integer picoseconds avoids rounding or truncating edges.
            let mut weight = self.unit_ps;
            for digit in fraction.trim_end_matches('0').bytes() {
                weight /= 10;
                if weight < self.precision_ps {
                    return Err("Verilog delay exceeds the timescale precision.".into());
                }
                ticks = ticks
                    .checked_add(u64::from(digit - b'0') * weight)
                    .ok_or("Verilog delay exceeds the supported range.")?;
            }
            self.words = &self.words[1..];
        }
        if ticks >= 1 << 53 {
            return Err("Verilog delay exceeds the supported range.".into());
        }
        if grouped {
            self.require(")")?;
        }
        Ok(ticks)
    }
}
