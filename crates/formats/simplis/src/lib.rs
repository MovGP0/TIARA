//! `SIMPLIS deck` export boundary (TIARA-8a4.36.28).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "simplis",
    name: "SIMPLIS deck",
    extensions: &["cir"],
};

use tiara_format_spice::Dialect;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Simplis;

impl Dialect for Simplis {
    const SUFFIX: &'static str = " (Simplis format)";
    fn heading(title: &str) -> Vec<String> {
        let title = format!("{title}{}", Self::SUFFIX);
        let mut lines = Vec::new();
        let mut line = String::from("* ");
        for character in title.chars() {
            if line.len() + character.len_utf8() > 160 {
                lines.push(line);
                line = "* ".into();
            }
            line.push(character);
        }
        lines.push(line);
        lines
    }

    const OUTPUT_PREFIXES: &'static [&'static str] = &[".OPTIONS PSP_START=", ".PRINT ALL"];

    fn read_heading(title: &str, body: &[tiara_format_spice::Line]) -> (String, usize) {
        let Some(first) = title.strip_prefix("* ") else {
            return (title.into(), 0);
        };
        let mut joined = first.to_owned();
        let mut used = 0;
        loop {
            if let Some(value) = joined.strip_suffix(Self::SUFFIX) {
                return (value.into(), used);
            }
            let Some(extra) = body.get(used).and_then(|line| line.text.strip_prefix("* ")) else {
                return (title.into(), 0);
            };
            joined.push_str(extra);
            used += 1;
        }
    }

    fn validate_line(text: &str) -> std::io::Result<()> {
        if text.len() > 160
            || (!text.trim_start().starts_with('*')
                && text.split_whitespace().any(|word| word.len() > 80))
        {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "SIMPLIS line or field exceeds the supported width.",
            ));
        }
        Ok(())
    }
}

/// Ordered, lossless physical records with this simulator's output rules.
pub type Deck = tiara_format_spice::Deck<Simplis>;

mod format;
pub use format::{number, statement};

/// A verified two-terminal stock device before numeric formatting.
pub struct Card<'a> {
    pub name: &'a str,
    pub from: &'a str,
    pub to: &'a str,
    pub value: f64,
}

impl Card<'_> {
    #[must_use]
    pub fn kind(&self) -> u8 {
        self.name
            .as_bytes()
            .first()
            .map_or(0, u8::to_ascii_uppercase)
    }

    /// # Errors
    /// Requires an explicit initial value on capacitors and inductors.
    pub fn render(&self, initial: Option<f64>) -> Result<String, String> {
        if [self.name, self.from, self.to]
            .iter()
            .any(|s| s.is_empty() || s.contains(char::is_whitespace))
        {
            return Err("Invalid SIMPLIS device or node name.".into());
        }
        let value = number(self.value)?;
        let text = match self.kind() {
            b'V' => format!("{} {} {} DC {value}", self.name, self.from, self.to),
            b'C' | b'L' => format!(
                "{} {} {} {value} IC={}",
                self.name,
                self.from,
                self.to,
                number(initial.ok_or("SIMPLIS device has no initial conditions.")?)?
            ),
            _ => format!("{} {} {} {value}", self.name, self.from, self.to),
        };
        statement(&text)
    }
}

/// Saved-window parameters, in seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transient {
    pub interval: f64,
    pub finish: f64,
    pub save_from: f64,
}

impl Transient {
    /// # Errors
    /// Rejects unrepresentable sample counts and partial output intervals.
    pub fn render(self) -> Result<String, String> {
        let Self {
            interval,
            finish,
            save_from,
        } = self;
        if interval <= 0.0 || save_from < 0.0 || finish <= save_from {
            return Err("SIMPLIS requires a positive interval and stop time greater than non-negative save time.".into());
        }
        let intervals = (finish - save_from) / interval;
        let count = intervals.round();
        if !intervals.is_finite() || !(1.0..=100_000_000.0).contains(&count) {
            return Err("SIMPLIS requires 2 to 100000001 output points.".into());
        }
        if (intervals - count).abs() > 64.0 * f64::EPSILON * count.abs().max(1.0) {
            return Err(
                "SIMPLIS output interval must divide the saved time window exactly.".into(),
            );
        }
        let save_from = number(save_from)?;
        let finish = number(finish)?;
        let statements = [
            format!(".TRAN {finish} {save_from}"),
            format!(
                ".OPTIONS PSP_START={save_from} PSP_END={finish} PSP_NPT={:.0}",
                count + 1.0
            ),
            ".PRINT ALL".into(),
        ]
        .iter()
        .map(|line| statement(line))
        .collect::<Result<Vec<_>, _>>()?;
        Ok(statements.join("\n"))
    }
}
