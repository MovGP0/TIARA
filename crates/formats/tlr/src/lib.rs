//! `TINA tolerance and catalogue record` import and export boundary (TIARA-8a4.36.15).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "tlr",
    name: "TINA tolerance and catalogue record",
    extensions: &[],
};

use std::io::{self, Write};
use tiara_format_ports::{Export, Import};

/// Tolerance following a nominal scalar. Retain the single-precision bits
/// even for a missing or invalid percentage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tolerance {
    pub percent_bits: u32,
    pub distribution: Distribution,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Distribution {
    Uniform,
    Gaussian,
    General([u8; 19]),
}

/// Widths of the seven packed fields bound by `FUN_013f6290`, offsets
/// 0x710, 0x714, 0x718, 0x719, 0x71d, 0x721, 0x722 in the editor.
pub const GENERAL_WIDTHS: [usize; 7] = [4, 4, 1, 4, 4, 1, 1];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Truncated,
    Distribution,
    Invalid,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Truncated => "Incomplete TLR property",
            Self::Distribution => "Unsupported TLR distribution",
            Self::Invalid => "Invalid TLR property",
        })
    }
}
impl std::error::Error for Error {}

fn take<'a>(input: &mut &'a [u8], n: usize) -> Result<&'a [u8], Error> {
    input.split_off(..n).ok_or(Error::Truncated)
}
fn fixed<const N: usize>(input: &mut &[u8]) -> Result<[u8; N], Error> {
    take(input, N)?.try_into().map_err(|_| Error::Truncated)
}
fn byte(input: &mut &[u8]) -> Result<u8, Error> {
    Ok(fixed::<1>(input)?[0])
}
fn flag(input: &mut &[u8]) -> Result<bool, Error> {
    match byte(input)? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(Error::Invalid),
    }
}

impl Tolerance {
    /// # Errors
    /// Unknown distributions have no reliable length. Return the suffix
    /// untouched for the component-specific property reader.
    pub fn read_prefix(mut input: &[u8]) -> Result<(Self, &[u8]), Error> {
        let percent_bits = u32::from_le_bytes(fixed(&mut input)?);
        let distribution = match byte(&mut input)? {
            0 => Distribution::Uniform,
            1 => Distribution::Gaussian,
            2 => Distribution::General(fixed(&mut input)?),
            _ => return Err(Error::Distribution),
        };
        Ok((
            Self {
                percent_bits,
                distribution,
            },
            input,
        ))
    }

    #[must_use]
    pub fn encode(self) -> Vec<u8> {
        let mut bytes = self.percent_bits.to_le_bytes().to_vec();
        match self.distribution {
            Distribution::Uniform => bytes.push(0),
            Distribution::Gaussian => bytes.push(1),
            Distribution::General(data) => {
                bytes.push(2);
                bytes.extend(data);
            }
        }
        bytes
    }
}

/// Native catalogue property. Character bytes use the originating code page.
/// The two option bytes surround a counted, model-specific parameter block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Catalog {
    pub type_name: Vec<u8>,
    pub model_name: Vec<u8>,
    pub manufacturer: Option<Manufacturer>,
    pub parameters: Option<Vec<u8>>,
    pub option: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manufacturer {
    pub lines: Vec<MemoLine>,
    pub filter: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemoLine {
    pub text: Vec<u8>,
    pub index: u32,
}

fn short(input: &mut &[u8]) -> Result<Vec<u8>, Error> {
    let n = usize::from(byte(input)?);
    let text = take(input, n)?.strip_suffix(&[0]).ok_or(Error::Invalid)?;
    if text.contains(&0) {
        return Err(Error::Invalid);
    }
    Ok(text.to_vec())
}

fn write_short(out: &mut Vec<u8>, bytes: &[u8]) -> Result<(), Error> {
    if bytes.len() > 254 || bytes.contains(&0) {
        return Err(Error::Invalid);
    }
    out.push(u8::try_from(bytes.len() + 1).map_err(|_| Error::Invalid)?);
    out.extend(bytes);
    out.push(0);
    Ok(())
}

impl Catalog {
    /// Parse one property in a modern TSC component body, starting at its
    /// type string. The suffix belongs to the enclosing component.
    /// # Errors
    /// Rejects invalid flags, malformed short strings and incomplete blocks.
    pub fn read_prefix(mut input: &[u8]) -> Result<(Self, &[u8]), Error> {
        let type_name = short(&mut input)?;
        let model_name = short(&mut input)?;
        if type_name.len() > 20 || model_name.len() > 16 {
            return Err(Error::Invalid);
        }
        let manufacturer = if flag(&mut input)? {
            let count = u32::from_le_bytes(fixed(&mut input)?);
            let mut lines = vec![];
            for _ in 0..count {
                lines.push(MemoLine {
                    text: short(&mut input)?,
                    index: u32::from_le_bytes(fixed(&mut input)?),
                });
            }
            Some(Manufacturer {
                lines,
                filter: short(&mut input)?,
            })
        } else {
            None
        };
        let parameters = if flag(&mut input)? {
            let n = usize::from(u16::from_le_bytes(fixed(&mut input)?));
            Some(take(&mut input, n)?.to_vec())
        } else {
            None
        };
        let option = flag(&mut input)?;
        Ok((
            Self {
                type_name,
                model_name,
                manufacturer,
                parameters,
                option,
            },
            input,
        ))
    }

    /// # Errors
    /// Rejects strings and counts outside the verified native field widths.
    pub fn encode(&self) -> Result<Vec<u8>, Error> {
        if self.type_name.len() > 20 || self.model_name.len() > 16 {
            return Err(Error::Invalid);
        }
        let mut out = vec![];
        write_short(&mut out, &self.type_name)?;
        write_short(&mut out, &self.model_name)?;
        out.push(u8::from(self.manufacturer.is_some()));
        if let Some(m) = &self.manufacturer {
            out.extend(
                u32::try_from(m.lines.len())
                    .map_err(|_| Error::Invalid)?
                    .to_le_bytes(),
            );
            for line in &m.lines {
                write_short(&mut out, &line.text)?;
                out.extend(line.index.to_le_bytes());
            }
            write_short(&mut out, &m.filter)?;
        }
        out.push(u8::from(self.parameters.is_some()));
        if let Some(p) = &self.parameters {
            out.extend(
                u16::try_from(p.len())
                    .map_err(|_| Error::Invalid)?
                    .to_le_bytes(),
            );
            out.extend(p);
        }
        out.push(u8::from(self.option));
        Ok(out)
    }
}

pub struct Tlr;
impl Import<Tolerance> for Tlr {
    type Error = Error;
    fn import(&self, bytes: &[u8]) -> Result<Tolerance, Error> {
        let (record, tail) = Tolerance::read_prefix(bytes)?;
        if !tail.is_empty() {
            return Err(Error::Invalid);
        }
        Ok(record)
    }
}
impl Export<Tolerance> for Tlr {
    type Error = io::Error;
    fn export(&self, record: &Tolerance, out: &mut dyn Write) -> io::Result<()> {
        out.write_all(&record.encode())
    }
}
impl Import<Catalog> for Tlr {
    type Error = Error;
    fn import(&self, bytes: &[u8]) -> Result<Catalog, Error> {
        let (record, tail) = Catalog::read_prefix(bytes)?;
        if !tail.is_empty() {
            return Err(Error::Invalid);
        }
        Ok(record)
    }
}
impl Export<Catalog> for Tlr {
    type Error = io::Error;
    fn export(&self, record: &Catalog, out: &mut dyn Write) -> io::Result<()> {
        out.write_all(&record.encode().map_err(io::Error::other)?)
    }
}
