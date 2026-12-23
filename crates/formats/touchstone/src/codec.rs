use std::io::{self, Write};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Version {
    One,
    Two,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrequencyUnit {
    Hz,
    KHz,
    MHz,
    GHz,
}

impl FrequencyUnit {
    pub(crate) const fn multiplier(self) -> f64 {
        match self {
            Self::Hz => 1.0,
            Self::KHz => 1e3,
            Self::MHz => 1e6,
            Self::GHz => 1e9,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Representation {
    RI,
    MA,
    DB,
}

/// Pairs in file order, with angles in degrees for MA and DB.
#[derive(Debug, Clone, PartialEq)]
pub struct Sample {
    pub frequency: f64,
    pub pairs: Vec<[f64; 2]>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Document {
    pub version: Version,
    pub ports: usize,
    pub unit: FrequencyUnit,
    pub representation: Representation,
    pub resistance: f64,
    pub references: Option<Vec<f64>>,
    /// For two ports only, true means S12 precedes S21.
    pub row_major_two_port: bool,
    pub samples: Vec<Sample>,
    pub comments: Vec<String>,
}

fn width(ports: usize) -> io::Result<usize> {
    ports
        .checked_mul(ports)
        .filter(|n| *n > 0)
        .ok_or_else(|| io::Error::other("invalid Touchstone port count"))
}

fn number(text: &str) -> io::Result<f64> {
    text.parse::<f64>()
        .ok()
        .filter(|n| n.is_finite())
        .ok_or_else(|| io::Error::other(format!("invalid Touchstone number {text:?}")))
}

fn resistance(value: f64) -> bool {
    value.is_finite() && value > 0.0
}

impl Document {
    pub(crate) fn validate(&self) -> io::Result<()> {
        let count = width(self.ports)?;
        if self.samples.is_empty() || self.comments.iter().any(|c| c.contains(['\r', '\n', '\0'])) {
            return Err(io::Error::other(
                "empty network or invalid Touchstone comment",
            ));
        }
        if !resistance(self.resistance)
            || self.references.as_ref().is_some_and(|values| {
                self.version == Version::One
                    || values.len() != self.ports
                    || values.iter().any(|v| !resistance(*v))
            })
        {
            return Err(io::Error::other("invalid port reference resistances"));
        }
        if self.row_major_two_port && (self.ports != 2 || self.version == Version::One) {
            return Err(io::Error::other(
                "12_21 requires a two-port Touchstone 2.0 file",
            ));
        }
        let mut previous = None;
        for sample in &self.samples {
            if !sample.frequency.is_finite()
                || sample.frequency < 0.0
                || previous.is_some_and(|p| sample.frequency <= p)
            {
                return Err(io::Error::other(
                    "Touchstone frequencies must be finite, nonnegative and increasing",
                ));
            }
            previous = Some(sample.frequency);
            if sample.pairs.len() != count
                || sample.pairs.iter().any(|[a, b]| {
                    !a.is_finite()
                        || !b.is_finite()
                        || (self.representation == Representation::MA && *a < 0.0)
                })
            {
                return Err(io::Error::other("invalid or incomplete Touchstone matrix"));
            }
        }
        Ok(())
    }
}

fn options(line: &str, ports: usize, version: Version) -> io::Result<Document> {
    let mut unit = None;
    let mut representation = None;
    let mut reference = None;
    let mut scattering = false;
    let mut tokens = line
        .strip_prefix('#')
        .ok_or_else(|| io::Error::other("expected Touchstone option line"))?
        .split_ascii_whitespace();
    while let Some(token) = tokens.next() {
        match token.to_ascii_uppercase().as_str() {
            "HZ" if unit.is_none() => unit = Some(FrequencyUnit::Hz),
            "KHZ" if unit.is_none() => unit = Some(FrequencyUnit::KHz),
            "MHZ" if unit.is_none() => unit = Some(FrequencyUnit::MHz),
            "GHZ" if unit.is_none() => unit = Some(FrequencyUnit::GHz),
            "S" if !scattering => scattering = true,
            "RI" if representation.is_none() => representation = Some(Representation::RI),
            "MA" if representation.is_none() => representation = Some(Representation::MA),
            "DB" if representation.is_none() => representation = Some(Representation::DB),
            "R" if reference.is_none() => {
                reference = Some(number(tokens.next().unwrap_or_default())?);
            }
            _ => {
                return Err(io::Error::other(format!(
                    "unsupported or repeated Touchstone option {token}"
                )));
            }
        }
    }
    Ok(Document {
        version,
        ports,
        unit: unit.unwrap_or(FrequencyUnit::GHz),
        representation: representation.unwrap_or(Representation::MA),
        resistance: reference.unwrap_or(50.0),
        references: None,
        row_major_two_port: false,
        samples: Vec::new(),
        comments: Vec::new(),
    })
}

fn metadata(lines: &mut impl Iterator<Item = String>, doc: &mut Document) -> io::Result<usize> {
    let mut frequencies = None;
    let mut has_order = false;
    let mut has_format = false;
    let first = lines.next().unwrap_or_default().to_ascii_lowercase();
    let ports = first
        .strip_prefix("[number of ports]")
        .and_then(|v| v.trim().parse::<usize>().ok());
    if ports != Some(doc.ports) {
        return Err(io::Error::other(
            "missing or inconsistent Touchstone port count",
        ));
    }
    while let Some(line) = lines.next() {
        let line = line.to_ascii_lowercase();
        let (key, value) = line
            .split_once(']')
            .ok_or_else(|| io::Error::other("expected Touchstone keyword"))?;
        let value = value.trim();
        match key {
            "[two-port data order" if doc.ports == 2 && !has_order => {
                has_order = true;
                doc.row_major_two_port = match value {
                    "12_21" => true,
                    "21_12" => false,
                    _ => return Err(io::Error::other("invalid two-port order")),
                };
            }
            "[number of frequencies" if frequencies.is_none() => {
                frequencies = Some(value.parse().map_err(io::Error::other)?);
            }
            "[matrix format" if !has_format && value == "full" => has_format = true,
            "[reference" if doc.references.is_none() => {
                let mut references = value
                    .split_ascii_whitespace()
                    .map(number)
                    .collect::<io::Result<Vec<_>>>()?;
                while references.len() < doc.ports {
                    let row = lines
                        .next()
                        .ok_or_else(|| io::Error::other("missing port reference"))?;
                    for token in row.split_ascii_whitespace() {
                        references.push(number(token)?);
                    }
                }
                doc.references = Some(references);
            }
            "[network data" if value.is_empty() && (doc.ports != 2 || has_order) => {
                return frequencies.ok_or_else(|| io::Error::other("missing frequency count"));
            }
            _ => {
                return Err(io::Error::other(format!(
                    "unsupported or misplaced Touchstone keyword {line}"
                )));
            }
        }
    }
    Err(io::Error::other("missing [Network Data]"))
}

/// Decode a complete network without normalizing units or port order.
/// # Errors
/// Rejects unsupported sections, malformed rows and inconsistent dimensions.
pub fn decode(bytes: &[u8], ports: usize) -> io::Result<Document> {
    let count = width(ports)?;
    let mut comments = Vec::new();
    let text = std::str::from_utf8(bytes).map_err(io::Error::other)?;
    let mut lines = text.lines().filter_map(|line| {
        let data = if let Some((data, comment)) = line.split_once('!') {
            comments.push(comment.to_owned());
            data
        } else {
            line
        };
        let data = data.trim();
        (!data.is_empty()).then(|| data.to_owned())
    });
    let first = lines
        .next()
        .ok_or_else(|| io::Error::other("empty Touchstone file"))?;
    let mut doc = if first
        .to_ascii_lowercase()
        .strip_prefix("[version]")
        .is_some_and(|value| value.trim() == "2.0")
    {
        options(&lines.next().unwrap_or_default(), ports, Version::Two)?
    } else {
        options(&first, ports, Version::One)?
    };
    let expected = if doc.version == Version::Two {
        Some(metadata(&mut lines, &mut doc)?)
    } else {
        None
    };
    let row_size = count
        .checked_mul(2)
        .and_then(|n| n.checked_add(1))
        .ok_or_else(|| io::Error::other("Touchstone matrix too large"))?;
    let mut current = Vec::new();
    let mut ended = false;
    for line in lines {
        if ended {
            return Err(io::Error::other("data after [End]"));
        }
        if doc.version == Version::Two && line.eq_ignore_ascii_case("[End]") {
            ended = true;
            continue;
        }
        let mut tokens = line.split_ascii_whitespace().peekable();
        while let Some(token) = tokens.next() {
            current.push(number(token)?);
            if current.len() == row_size {
                if doc.version == Version::One && tokens.peek().is_some() {
                    return Err(io::Error::other("extra network data on row"));
                }
                let (pairs, _) = current[1..].as_chunks::<2>();
                doc.samples.push(Sample {
                    frequency: current[0],
                    pairs: pairs.to_vec(),
                });
                current.clear();
            }
        }
        if doc.version == Version::One && !current.is_empty() && current.len().is_multiple_of(2) {
            return Err(io::Error::other("incomplete Touchstone pair"));
        }
    }
    if !current.is_empty() || expected.is_some_and(|n| !ended || n != doc.samples.len()) {
        return Err(io::Error::other(
            "incomplete Touchstone network or incorrect frequency count",
        ));
    }
    doc.comments = comments;
    doc.validate()?;
    Ok(doc)
}

/// Serialize full matrices, moving comments to the header.
/// # Errors
/// Validates the document before writing. Reports I/O failures.
pub fn encode(doc: &Document, mut writer: impl Write) -> io::Result<()> {
    doc.validate()?;
    for comment in &doc.comments {
        writeln!(writer, "!{comment}")?;
    }
    if doc.version == Version::Two {
        writeln!(writer, "[Version] 2.0")?;
    }
    let unit = match doc.unit {
        FrequencyUnit::Hz => "Hz",
        FrequencyUnit::KHz => "kHz",
        FrequencyUnit::MHz => "MHz",
        FrequencyUnit::GHz => "GHz",
    };
    let representation = match doc.representation {
        Representation::RI => "RI",
        Representation::MA => "MA",
        Representation::DB => "DB",
    };
    writeln!(writer, "# {unit} S {representation} R {}", doc.resistance)?;
    if doc.version == Version::Two {
        writeln!(writer, "[Number of Ports] {}", doc.ports)?;
        if doc.ports == 2 {
            writeln!(
                writer,
                "[Two-Port Data Order] {}",
                if doc.row_major_two_port {
                    "12_21"
                } else {
                    "21_12"
                }
            )?;
        }
        writeln!(writer, "[Number of Frequencies] {}", doc.samples.len())?;
        if let Some(references) = &doc.references {
            write!(writer, "[Reference]")?;
            for value in references {
                write!(writer, " {value}")?;
            }
            writeln!(writer)?;
        }
        writeln!(writer, "[Network Data]")?;
    }
    for sample in &doc.samples {
        write!(writer, "{}", sample.frequency)?;
        for (index, [a, b]) in sample.pairs.iter().enumerate() {
            if doc.ports > 2
                && index > 0
                && (index.is_multiple_of(doc.ports) || (index % doc.ports).is_multiple_of(4))
            {
                writeln!(writer)?;
            }
            write!(writer, " {a} {b}")?;
        }
        writeln!(writer)?;
    }
    if doc.version == Version::Two {
        writeln!(writer, "[End]")?;
    }
    Ok(())
}
