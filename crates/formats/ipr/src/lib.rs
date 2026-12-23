//! `TINA interpreter program` import and export boundary (TIARA-8a4.36.64).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "ipr",
    name: "TINA interpreter program",
    extensions: &["ipr"],
};

use std::io::{Error, ErrorKind, Result};
use std::str::FromStr;

const BEGIN: &str = "@ Configuration begin";
const END: &str = ".@ Configuration end";

#[derive(Debug, Clone, PartialEq)]
pub struct Configuration {
    pub notation: u8,
    pub angle: u8,
    pub complex: u8,
    pub imaginary: u8,
    pub precision: i32,
    pub differentiation_step: f64,
    pub integration_subdivisions: i32,
    pub internal_step: f64,
    pub internal_count: i32,
    pub drawing_type: u8,
    pub parameter_unit: String,
    pub result_unit: String,
    pub parameter_name: String,
    pub result_name: String,
    pub curve_label: String,
    pub left_limit: f64,
    pub right_limit: f64,
    pub subdivisions: i32,
}

fn invalid() -> Error {
    Error::new(
        ErrorKind::InvalidData,
        "Invalid IPR configuration or program text",
    )
}
fn number<T: FromStr>(s: &str) -> Result<T> {
    s.trim().parse().map_err(|_| invalid())
}
fn real(s: &str) -> Result<f64> {
    let n = number::<f64>(s)?;
    if n.is_finite() { Ok(n) } else { Err(invalid()) }
}

impl Configuration {
    fn parse(source: &str) -> Result<Self> {
        let fields: Vec<_> = source.lines().collect();
        if fields.len() != 23
            || fields[0] != BEGIN
            || fields[1] != "; numerical format"
            || fields[7] != "; math"
            || fields[12] != "; drawing"
            || fields[22] != END
        {
            return Err(invalid());
        }
        Ok(Self {
            notation: number(fields[2])?,
            angle: number(fields[3])?,
            complex: number(fields[4])?,
            imaginary: number(fields[5])?,
            precision: number(fields[6])?,
            differentiation_step: real(fields[8])?,
            integration_subdivisions: number(fields[9])?,
            internal_step: real(fields[10])?,
            internal_count: number(fields[11])?,
            drawing_type: number(fields[13])?,
            parameter_unit: fields[14].into(),
            result_unit: fields[15].into(),
            parameter_name: fields[16].into(),
            result_name: fields[17].into(),
            curve_label: fields[18].into(),
            left_limit: real(fields[19])?,
            right_limit: real(fields[20])?,
            subdivisions: number(fields[21])?,
        })
    }
    fn lines(&self) -> String {
        [
            BEGIN,
            "; numerical format",
            &self.notation.to_string(),
            &self.angle.to_string(),
            &self.complex.to_string(),
            &self.imaginary.to_string(),
            &self.precision.to_string(),
            "; math",
            &self.differentiation_step.to_string(),
            &self.integration_subdivisions.to_string(),
            &self.internal_step.to_string(),
            &self.internal_count.to_string(),
            "; drawing",
            &self.drawing_type.to_string(),
            &self.parameter_unit,
            &self.result_unit,
            &self.parameter_name,
            &self.result_name,
            &self.curve_label,
            &self.left_limit.to_string(),
            &self.right_limit.to_string(),
            &self.subdivisions.to_string(),
            END,
            "",
        ]
        .join("\r\n")
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Program {
    /// Includes any newline before the configuration marker.
    pub source: String,
    pub configuration: Option<Configuration>,
    pub bom: bool,
    original_block: Option<String>,
}

impl Program {
    #[must_use]
    pub fn new(source: String, configuration: Option<Configuration>) -> Self {
        Self {
            source,
            configuration,
            ..Self::default()
        }
    }

    /// # Errors
    /// Requires UTF-8 program text with a complete optional configuration block.
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let text = std::str::from_utf8(bytes).map_err(|_| invalid())?;
        let bom = text.starts_with('\u{feff}');
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        if text.contains('\0') {
            return Err(invalid());
        }
        let mut offset = 0;
        for line in text.split_inclusive('\n') {
            match line.trim_end_matches(['\r', '\n']) {
                BEGIN => {
                    let block = &text[offset..];
                    return Ok(Self {
                        source: text[..offset].to_owned(),
                        configuration: Some(Configuration::parse(block)?),
                        bom,
                        original_block: Some(block.into()),
                    });
                }
                END => return Err(invalid()),
                _ => offset += line.len(),
            }
        }
        Ok(Self {
            source: text.into(),
            bom,
            ..Self::default()
        })
    }

    /// # Errors
    /// Rejects ambiguous markers, injected lines and non-finite numeric values.
    pub fn encode(&self) -> Result<Vec<u8>> {
        let mut text = String::new();
        if self.bom {
            text.push('\u{feff}');
        }
        text.push_str(&self.source);
        if let Some(cfg) = &self.configuration {
            if !self.source.is_empty() && !text.ends_with('\n') {
                text.push_str("\r\n");
            }
            if let Some(block) = &self.original_block
                && Configuration::parse(block)?.eq(cfg)
            {
                text.push_str(block);
            } else {
                let block = cfg.lines();
                if block.replace("\r\n", "").contains('\r') {
                    return Err(invalid());
                }
                text.push_str(&block);
            }
        }
        let decoded = Self::parse(text.as_bytes())?;
        if decoded.configuration != self.configuration || decoded.bom != self.bom {
            return Err(invalid());
        }
        Ok(text.into_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retains_raw_numbers_until_edited() -> Result<()> {
        let s=b"\xef\xbb\xbfX=1\n@ Configuration begin\n; numerical format\n0\n1\n0\n1\n4\n; math\n 1E-0002\n10\n2e-5\n5\n; drawing\n0\ns\nV\nt\nU\n\n0\n1\n50\n.@ Configuration end\n";
        let mut program = Program::parse(s)?;
        assert_eq!(program.encode()?, s);
        assert_eq!(program.source, "X=1\n");
        let cfg = program.configuration.as_mut().ok_or_else(invalid)?;
        cfg.subdivisions = 120;
        assert_eq!(
            Program::parse(&program.encode()?)?.configuration,
            program.configuration
        );
        program
            .configuration
            .as_mut()
            .ok_or_else(invalid)?
            .result_name = "A\nB".into();
        assert!(program.encode().is_err());
        Ok(())
    }
    #[test]
    fn rejects_incomplete_blocks_and_binary() {
        for s in ["a\0b", "@ Configuration begin\n", "x\n.@ Configuration end"] {
            assert!(Program::parse(s.as_bytes()).is_err());
        }
    }
}
