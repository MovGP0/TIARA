// The native reader FUN_00eb9e20 reads pad identifiers between the owning TFootPrint
// and the next footprint or end marker. The installed V1.0 files repeat
// the identifier and layer name on every member of the pad stack.
// Indexes refer to the unmodified Library.records, including artwork.
use crate::{Entry, Library, Record, invalid, wire};
use std::io;

#[derive(Clone, Debug, PartialEq)]
pub struct FootprintRecord {
    pub index: usize,
    pub entry: Entry,
    pub description: String,
    pub origin_mil: [f32; 2],
    pub pads: Vec<PadRecord>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PadRecord {
    Through(TPad),
    Surface(TSmdPad),
}

#[derive(Clone, Debug, PartialEq)]
pub struct TPad(pub PadStack);
#[derive(Clone, Debug, PartialEq)]
pub struct TSmdPad(pub PadStack);

#[derive(Clone, Debug, PartialEq)]
pub struct PadStack {
    pub index: usize,
    pub number: String,
    pub flag: u8,
    pub layers: Vec<PadLayer>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PadLayer {
    pub index: usize,
    pub name: String,
    pub shape: LayerShape,
    pub hole_radius_mil: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum LayerShape {
    FilledCircle {
        center: [f32; 2],
        radius: f32,
    },
    FilledRect {
        first: [f32; 2],
        second: [f32; 2],
        style: u8,
    },
}

impl PadRecord {
    #[must_use]
    pub const fn stack(&self) -> &PadStack {
        match self {
            Self::Through(TPad(stack)) | Self::Surface(TSmdPad(stack)) => stack,
        }
    }
}

fn scalar(data: &mut &[u8]) -> io::Result<f32> {
    let v = f32::from_le_bytes(wire::fixed(data)?);
    if !v.is_finite() {
        return Err(invalid("Non-finite FPL coordinate"));
    }
    Ok(v)
}

fn point(data: &mut &[u8]) -> io::Result<[f32; 2]> {
    Ok([scalar(data)?, scalar(data)?])
}

fn wide(record: &Record) -> io::Result<bool> {
    match record.subtype {
        1 => Ok(false),
        2 => Ok(true),
        _ => Err(invalid("Unsupported FPL pad record subtype")),
    }
}

impl FootprintRecord {
    fn parse(index: usize, record: &Record) -> io::Result<Self> {
        // Only the V1.0 wide header layout has been observed. Catalogue
        // access remains available for other header layouts.
        if record.subtype != 2 {
            return Err(invalid("Unsupported FPL footprint geometry header"));
        }
        let (entry, mut data) = Entry::parse(record, true)?;
        let description = wire::text(&mut data, true)?;
        wire::fixed::<5>(&mut data)?;
        wire::text(&mut data, true)?;
        if data.len() != 36 {
            return Err(invalid("Unexpected FPL footprint placement fields"));
        }
        let origin_mil = point(&mut data)?;
        Ok(Self {
            index,
            entry,
            description,
            origin_mil,
            pads: vec![],
        })
    }
}

impl PadLayer {
    fn parse(index: usize, record: &Record, number: &str, expected: &str) -> io::Result<Self> {
        let mut data = record.data.as_slice();
        let wide = wide(record)?;
        if wire::text(&mut data, wide)? != number || wire::text(&mut data, wide)? != expected {
            return Err(invalid("FPL layer does not belong to this pad"));
        }
        let first = point(&mut data)?;
        let (shape, hole_radius_mil) = match record.tag.as_slice() {
            b"TSLFilledCircle" => {
                let radius = scalar(&mut data)?;
                (
                    LayerShape::FilledCircle {
                        center: first,
                        radius,
                    },
                    scalar(&mut data)?,
                )
            }
            b"TSLFilledRect" => {
                let second = point(&mut data)?;
                let hole = scalar(&mut data)?;
                let [style] = wire::fixed(&mut data)?;
                (
                    LayerShape::FilledRect {
                        first,
                        second,
                        style,
                    },
                    hole,
                )
            }
            _ => return Err(invalid("Unsupported FPL pad layer shape")),
        };
        if !data.is_empty() || hole_radius_mil < 0.0 {
            return Err(invalid("Invalid FPL pad layer payload"));
        }
        Ok(Self {
            index,
            name: expected.to_owned(),
            shape,
            hole_radius_mil,
        })
    }
}

type Records<'a> = std::iter::Enumerate<std::slice::Iter<'a, Record>>;

fn pad(index: usize, record: &Record, iter: &mut Records<'_>) -> io::Result<PadRecord> {
    let mut data = record.data.as_slice();
    let wide = wide(record)?;
    let number = wire::text(&mut data, wide)?;
    let [flag] = wire::fixed(&mut data)?;
    let list = wire::text(&mut data, wide)?;
    if number.chars().any(char::is_control) || list.is_empty() || !data.is_empty() {
        return Err(invalid("Invalid FPL pad header"));
    }
    let mut layers = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for name in list.lines() {
        if name.is_empty() || name.chars().any(char::is_control) || !seen.insert(name) {
            return Err(invalid("Invalid or duplicate FPL pad layer name"));
        }
        let (i, child) = iter
            .next()
            .ok_or_else(|| invalid("Truncated FPL pad stack"))?;
        layers.push(PadLayer::parse(i, child, &number, name)?);
    }
    let stack = PadStack {
        index,
        number,
        flag,
        layers,
    };
    Ok(if record.tag == b"TPad" {
        PadRecord::Through(TPad(stack))
    } else {
        PadRecord::Surface(TSmdPad(stack))
    })
}

impl Library {
    /// Decode physical pad records without rewriting the original record stream.
    ///
    /// # Errors
    /// Rejects unowned or truncated stacks, mismatched layer names and
    /// unknown geometry layouts. Catalogue-only access is independent.
    pub fn footprints(&self) -> io::Result<Vec<FootprintRecord>> {
        self.validate()?;
        if self.library.tag != b"TFootPrintLibrary" || self.library.subtype != 2 {
            return Err(invalid("Unsupported FPL library geometry layout"));
        }
        let mut result = Vec::new();
        let mut records = self.records.iter().enumerate();
        while let Some((index, record)) = records.next() {
            match record.tag.as_slice() {
                b"TFootPrint" => result.push(FootprintRecord::parse(index, record)?),
                b"TPad" | b"TSmdPad" => {
                    let owner = result.last_mut().ok_or_else(|| invalid("Orphan FPL pad"))?;
                    owner.pads.push(pad(index, record, &mut records)?);
                }
                b"[END_OF_FILE]" => {
                    if record.subtype != 0 || !record.data.is_empty() || records.next().is_some() {
                        return Err(invalid("Invalid FPL end marker or trailing records"));
                    }
                    return Ok(result);
                }
                _ => {}
            }
        }
        Err(invalid("Missing FPL end marker"))
    }
}
