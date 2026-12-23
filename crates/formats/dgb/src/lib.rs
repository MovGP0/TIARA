//! `Digital signal generator samples` import and export boundary (TIARA-8a4.36.10).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "dgb",
    name: "Digital signal generator samples",
    extensions: &["dgb"],
};

use std::io::{self, Write};
use tiara_format_ports::{Export, ExportMapper, Import, ImportMapper};
use tiara_formats::numeric_format::parse_engineering_number;
use tiara_signals::GeneratorSamples;

const HEADER: &str = "@ Digital Signal Generator file";
const END: &str = ".@ end of file";
pub const DATA_MARKER: &str = ".# Data";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    HexList,
    BinaryRows,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Samples {
    pub period: f64,
    pub words: Vec<u16>,
    pub encoding: Encoding,
}

impl Samples {
    fn validate(&self) -> io::Result<()> {
        if !self.period.is_finite() || self.period <= 0.0 {
            return Err(io::Error::other("DGB period must be positive and finite"));
        }
        if self.words.is_empty() || u32::try_from(self.words.len()).is_err() {
            return Err(io::Error::other("invalid DGB sample count"));
        }
        Ok(())
    }
}

fn marker(lines: &mut impl Iterator<Item = String>, expected: &str) -> io::Result<()> {
    if lines.next().as_deref() != Some(expected) {
        return Err(io::Error::other(format!(
            "expected {expected:?} in DGB file"
        )));
    }
    Ok(())
}

/// Read a native hexadecimal list or a legacy binary table.
/// # Errors
/// Checks word widths, sample count, metadata and framing.
pub fn decode(bytes: &[u8]) -> io::Result<Samples> {
    let mut lines = bytes
        .split(|&b| b == b'\n')
        .map(|line| {
            std::str::from_utf8(line)
                .map_or_else(
                    |_| line.iter().copied().map(char::from).collect::<String>(),
                    str::to_owned,
                )
                .trim()
                .to_owned()
        })
        .filter(|s| !s.is_empty())
        .peekable();
    marker(&mut lines, HEADER)?;
    marker(&mut lines, ".# Period")?;
    let period =
        parse_engineering_number(&lines.next().unwrap_or_default()).map_err(io::Error::other)?;
    marker(&mut lines, ".# Length")?;
    let length = lines
        .next()
        .unwrap_or_default()
        .parse::<u32>()
        .map_err(io::Error::other)?;
    marker(&mut lines, DATA_MARKER)?;
    let encoding = if lines
        .peek()
        .is_some_and(|s| s.contains(',') || s.len() <= 4)
    {
        Encoding::HexList
    } else {
        Encoding::BinaryRows
    };
    let mut words = Vec::new();
    loop {
        let line = lines
            .next()
            .ok_or_else(|| io::Error::other("missing DGB end marker"))?;
        if line == END {
            break;
        }
        match encoding {
            Encoding::BinaryRows => {
                if line.len() != 16 || !line.bytes().all(|b| matches!(b, b'0' | b'1')) {
                    return Err(io::Error::other("expected a 16-bit binary DGB row"));
                }
                words.push(u16::from_str_radix(&line, 2).map_err(io::Error::other)?);
            }
            Encoding::HexList => {
                for token in line.split_terminator(',').map(str::trim) {
                    if !(1..=4).contains(&token.len())
                        || !token.bytes().all(|b| b.is_ascii_hexdigit())
                    {
                        return Err(io::Error::other("invalid hexadecimal DGB sample"));
                    }
                    words.push(u16::from_str_radix(token, 16).map_err(io::Error::other)?);
                }
            }
        }
        if words.len() > length as usize {
            return Err(io::Error::other("extra DGB samples"));
        }
    }
    if lines.next().is_some() || u32::try_from(words.len()) != Ok(length) {
        return Err(io::Error::other(
            "DGB sample count or trailing data mismatch",
        ));
    }
    let record = Samples {
        period,
        words,
        encoding,
    };
    record.validate()?;
    Ok(record)
}

/// # Errors
/// Rejects invalid metadata and propagates output errors.
pub fn encode(mut writer: impl Write, record: &Samples) -> io::Result<()> {
    record.validate()?;
    writeln!(
        writer,
        "{HEADER}\n\n.# Period\n{}\n.# Length\n{}\n\n{DATA_MARKER}",
        record.period,
        record.words.len()
    )?;
    for word in &record.words {
        match record.encoding {
            Encoding::HexList => write!(writer, "{word:02X},")?,
            Encoding::BinaryRows => writeln!(writer, "{word:016b}")?,
        }
    }
    writeln!(writer, "\n{END}")
}

#[derive(Debug, Clone, Copy)]
pub struct Dgb;

impl ImportMapper<Samples, GeneratorSamples> for Dgb {
    type Error = io::Error;
    fn to_model(&self, record: &Samples) -> io::Result<GeneratorSamples> {
        record.validate()?;
        let words = record
            .words
            .iter()
            .map(|word| {
                (0..16).fold(0_u32, |bits, i| {
                    bits | (u32::from((word >> i) & 1) << (2 * i))
                })
            })
            .collect();
        Ok(GeneratorSamples {
            period: record.period,
            words,
        })
    }
}

impl ExportMapper<GeneratorSamples, Samples> for Dgb {
    type Error = io::Error;
    fn to_record(&self, model: &GeneratorSamples) -> io::Result<Samples> {
        let mut words = Vec::with_capacity(model.words.len());
        for (index, &word) in model.words.iter().enumerate() {
            if word & 0xaaaa_aaaa != 0 {
                return Err(io::Error::other(format!(
                    "DGB sample {index} contains a non-binary channel"
                )));
            }
            words.push(collapse_sample_word(word));
        }
        let record = Samples {
            period: model.period,
            words,
            encoding: Encoding::HexList,
        };
        record.validate()?;
        Ok(record)
    }
}

impl Import<GeneratorSamples> for Dgb {
    type Error = io::Error;
    fn import(&self, bytes: &[u8]) -> io::Result<GeneratorSamples> {
        self.to_model(&decode(bytes)?)
    }
}

impl Export<GeneratorSamples> for Dgb {
    type Error = io::Error;
    fn export(&self, model: &GeneratorSamples, output: &mut dyn Write) -> io::Result<()> {
        encode(output, &self.to_record(model)?)
    }
}

/// Legacy device export treats all nonzero logic states as high.
#[must_use]
pub const fn collapse_sample_word(mut word: u32) -> u16 {
    let mut output = 0_u16;
    let mut channel = 0;
    while channel < 16 {
        if word & 3 != 0 {
            output |= 1 << channel;
        }
        word >>= 2;
        channel += 1;
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    const HEADER_TEXT: &str =
        "@ Digital Signal Generator file\n.# Period\n200u\n.# Length\n2\n.# Data\n";
    #[test]
    fn both_encodings_preserve_bit_order_and_count() -> io::Result<()> {
        for data in ["8001,02,", "1000000000000001\n0000000000000010"] {
            let text = format!("{HEADER_TEXT}{data}\n{END}");
            let record = decode(text.as_bytes())?;
            let mut model = Dgb.to_model(&record)?;
            assert_eq!(model.words, [0x4000_0001, 4]);
            let mut bytes = Vec::new();
            encode(&mut bytes, &record)?;
            assert_eq!(decode(&bytes)?, record);
            bytes.clear();
            Dgb.export(&model, &mut bytes)?;
            assert!(String::from_utf8_lossy(&bytes).contains("8001,02,"));
            assert_eq!(Dgb.import(&bytes)?, model);
            model.words[0] = 3;
            assert!(Dgb.to_record(&model).is_err());
        }
        Ok(())
    }
    #[test]
    fn invalid_sample_tables_fail() {
        for data in [
            "00,",
            "00,00,00,",
            "00,,00",
            "10000,01",
            "00,ZZ",
            "00,01,\n00",
            "0000000000000002\n0000000000000000",
        ] {
            assert!(
                Dgb.import(format!("{HEADER_TEXT}{data}\n{END}").as_bytes())
                    .is_err()
            );
        }
    }
}
