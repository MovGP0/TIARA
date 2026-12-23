//! `TINA PCB layout` import and export boundary (TIARA-8a4.36.54).
//! Short project name, followed by ordered little-endian tag records.
//! Tags below 15000 use 32-bit sizes. Higher tags use byte sizes.
//! Only verified row groups are expanded. Other payloads remain verbatim.
#![forbid(unsafe_code)]

use std::io::{self, Read, Write};
use tiara_format_ports::{Export, Format, Import};

pub const FORMAT: Format = Format {
    id: "tpc",
    name: "TINA PCB layout",
    extensions: &["tpc"],
};

pub const OUTLINES: u16 = 5002;
pub const VERTICES: u16 = 5006;
pub const LEFT: u16 = 20_008;
pub const TOP: u16 = 20_009;
pub const RIGHT: u16 = 20_010;
pub const BOTTOM: u16 = 20_011;
pub const X: u16 = 20_012;
pub const Y: u16 = 20_013;

#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub document_name: Vec<u8>,
    pub fields: Vec<Field>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub tag: u16,
    pub value: Value,
}
/// Ordered lists allow repeated tags. Strings retain their original code page.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Group(Vec<Field>),
    Rows(Vec<Vec<Field>>),
    Text(Vec<u8>),
    Number(f64),
    Byte(u8),
    Raw(Vec<u8>),
}

/// Read only the project index key, even for an unfamiliar layout revision.
/// # Errors
/// Returns an error if the short string is incomplete.
pub fn read_name(mut input: impl Read) -> io::Result<Vec<u8>> {
    let mut length = [0];
    input.read_exact(&mut length)?;
    let mut name = vec![0; usize::from(length[0])];
    input.read_exact(&mut name)?;
    Ok(name)
}

fn take<'a>(input: &mut &'a [u8], n: usize) -> io::Result<&'a [u8]> {
    input
        .split_off(..n)
        .ok_or_else(|| io::Error::other("Truncated TPC field"))
}

fn block<'a>(input: &mut &'a [u8]) -> io::Result<&'a [u8]> {
    let mut bytes = [0; 4];
    input.read_exact(&mut bytes)?;
    take(input, u32::from_le_bytes(bytes) as usize)
}

fn fields(mut data: &[u8], depth: u8) -> io::Result<Vec<Field>> {
    if depth > 8 {
        return Err(io::Error::other("Excessive TPC nesting"));
    }
    let mut result = Vec::new();
    while !data.is_empty() {
        let mut bytes = [0; 2];
        data.read_exact(&mut bytes)?;
        let tag = u16::from_le_bytes(bytes);
        let mut body = if tag < 15_000 {
            block(&mut data)?
        } else {
            let n = usize::from(take(&mut data, 1)?[0]);
            take(&mut data, n)?
        };
        let value = match tag {
            1 => Value::Group(fields(body, depth + 1)?),
            5000..=5006 | 5009 | 5010 | 5013 => {
                let mut rows = Vec::new();
                while !body.is_empty() {
                    rows.push(fields(block(&mut body)?, depth + 1)?);
                }
                Value::Rows(rows)
            }
            15_000..=19_999 => Value::Text(body.to_vec()),
            20_000..=24_999 if body.len() == 8 => {
                let mut bytes = [0; 8];
                body.read_exact(&mut bytes)?;
                Value::Number(f64::from_le_bytes(bytes))
            }
            30_000..=39_999 if body.len() == 1 => Value::Byte(body[0]),
            _ => Value::Raw(body.to_vec()),
        };
        result.push(Field { tag, value });
    }
    Ok(result)
}

fn sized(out: &mut Vec<u8>, body: &[u8]) -> io::Result<()> {
    out.extend(
        u32::try_from(body.len())
            .map_err(io::Error::other)?
            .to_le_bytes(),
    );
    out.extend(body);
    Ok(())
}

fn short(out: &mut Vec<u8>, body: &[u8]) -> io::Result<()> {
    out.push(u8::try_from(body.len()).map_err(io::Error::other)?);
    out.extend(body);
    Ok(())
}
const fn compatible(tag: u16, value: &Value) -> bool {
    match tag {
        1 => matches!(value, Value::Group(_)),
        5000..=5006 | 5009 | 5010 | 5013 => matches!(value, Value::Rows(_)),
        15_000..=19_999 => matches!(value, Value::Text(_)),
        20_000..=24_999 => {
            matches!(value, Value::Number(_)) || matches!(value,Value::Raw(b) if b.len()!=8)
        }
        30_000..=39_999 => {
            matches!(value, Value::Byte(_)) || matches!(value,Value::Raw(b) if b.len()!=1)
        }
        _ => matches!(value, Value::Raw(_)),
    }
}

fn validate(fields: &[Field]) -> io::Result<()> {
    if fields.first().map(|f| f.tag) != Some(15_013)
        || !matches!(
            fields.last(),
            Some(Field {
                tag: 20_043,
                value: Value::Number(_)
            })
        )
    {
        return Err(io::Error::other("Missing TPC header or trailer"));
    }
    Ok(())
}

fn encode(fields: &[Field], depth: u8) -> io::Result<Vec<u8>> {
    if depth > 8 {
        return Err(io::Error::other("Excessive TPC nesting"));
    }
    let mut out = Vec::new();
    for Field { tag, value } in fields {
        if !compatible(*tag, value) {
            return Err(io::Error::other("Incompatible TPC tag and value"));
        }
        out.extend(tag.to_le_bytes());
        match value {
            Value::Group(group) => sized(&mut out, &encode(group, depth + 1)?)?,
            Value::Rows(rows) => {
                let mut body = Vec::new();
                for row in rows {
                    sized(&mut body, &encode(row, depth + 1)?)?;
                }
                sized(&mut out, &body)?;
            }
            Value::Text(bytes) | Value::Raw(bytes) if *tag >= 15_000 => short(&mut out, bytes)?,
            Value::Text(bytes) | Value::Raw(bytes) => sized(&mut out, bytes)?,
            Value::Number(n) => short(&mut out, &n.to_le_bytes())?,
            Value::Byte(n) => short(&mut out, &[*n])?,
        }
    }
    Ok(out)
}

pub struct Tpc;
impl Import<Layout> for Tpc {
    type Error = io::Error;
    fn import(&self, mut bytes: &[u8]) -> io::Result<Layout> {
        let document_name = read_name(&mut bytes)?;
        let fields = fields(bytes, 0)?;
        validate(&fields)?;
        Ok(Layout {
            document_name,
            fields,
        })
    }
}

impl Export<Layout> for Tpc {
    type Error = io::Error;
    fn export(&self, model: &Layout, out: &mut dyn Write) -> io::Result<()> {
        let mut bytes = Vec::new();
        short(&mut bytes, &model.document_name)?;
        bytes.extend(encode(&model.fields, 0)?);
        validate(&model.fields)?;
        out.write_all(&bytes)
    }
}
