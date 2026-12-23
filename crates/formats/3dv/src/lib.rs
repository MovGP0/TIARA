//! `TINA 3D view` import and export boundary (TIARA-8a4.36.62).
//! Version 1 stores counted metadata and size-delimited sections. Unknown
//! sections and property types retain their bytes. Model paths are data only.
//! Property triples retain the value and both bounds in file order.
#![forbid(unsafe_code)]

use std::io::{self, Read, Write};
use tiara_format_ports::{Export, Format, Import};

pub const FORMAT: Format = Format {
    id: "3dv",
    name: "TINA 3D view",
    extensions: &["3dv"],
};

fn fixed<const N: usize>(data: &mut &[u8]) -> io::Result<[u8; N]> {
    let mut bytes = [0; N];
    data.read_exact(&mut bytes)?;
    Ok(bytes)
}

fn word(data: &mut &[u8]) -> io::Result<u32> {
    Ok(u32::from_le_bytes(fixed(data)?))
}

fn block<'a>(data: &mut &'a [u8]) -> io::Result<&'a [u8]> {
    let len = word(data)? as usize;
    data.split_off(..len)
        .ok_or_else(|| io::Error::other("Truncated record"))
}

fn count(out: &mut Vec<u8>, n: usize) -> io::Result<()> {
    out.extend(u32::try_from(n).map_err(io::Error::other)?.to_le_bytes());
    Ok(())
}

fn sized(out: &mut Vec<u8>, data: &[u8]) -> io::Result<()> {
    count(out, data.len())?;
    out.extend(data);
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
pub struct View {
    pub metadata: Vec<Vec<u8>>,
    pub sections: Vec<Section>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    pub name: Vec<u8>,
    pub content: Content,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Content {
    Properties(Vec<Property>),
    Objects(Vec<Object>),
    Raw(Vec<u8>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Object {
    pub class: Vec<u8>,
    pub identifier: Vec<u8>,
    pub model: Vec<u8>,
    pub body: Body,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Body {
    Properties(Vec<Property>),
    /// Some component records count one omitted section in the header.
    Nested {
        sections: Vec<Section>,
        omitted: bool,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Property {
    pub name: Vec<u8>,
    pub value: Value,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Integer([i32; 3]),
    Double([f64; 3]),
    Text(Vec<u8>),
    Unknown { kind: Vec<u8>, data: Vec<u8> },
}

fn consumed(bytes: &[u8]) -> io::Result<()> {
    if bytes.is_empty() {
        Ok(())
    } else {
        Err(io::Error::other("Trailing 3DV data"))
    }
}

fn properties(mut data: &[u8]) -> io::Result<Vec<Property>> {
    let mut items = Vec::new();
    for _ in 0..word(&mut data)? {
        let mut item = block(&mut data)?;
        let kind = block(&mut item)?;
        let name = block(&mut item)?.to_vec();
        let value = match kind {
            b"INT" => {
                let mut v = [0; 3];
                for n in &mut v {
                    *n = i32::from_le_bytes(fixed(&mut item)?);
                }
                Value::Integer(v)
            }
            b"DBL" => {
                let mut v = [0.; 3];
                for n in &mut v {
                    *n = f64::from_le_bytes(fixed(&mut item)?);
                }
                Value::Double(v)
            }
            b"STR" => Value::Text(block(&mut item)?.to_vec()),
            _ => Value::Unknown {
                kind: kind.to_vec(),
                data: std::mem::take(&mut item).to_vec(),
            },
        };
        consumed(item)?;
        items.push(Property { name, value });
    }
    consumed(data)?;
    Ok(items)
}

#[derive(Clone, Copy)]
enum Kind {
    Properties,
    Objects(bool),
    Raw,
}

const fn classify(name: &[u8]) -> Kind {
    match name {
        b"[Main]" | b"[FilledPins]" => Kind::Properties,
        b"[CircElems]" | b"[Wires]" => Kind::Objects(true),
        b"[Environment]" | b"[3DAttributes]" | b"[Pins]" => Kind::Objects(false),
        _ => Kind::Raw,
    }
}

fn sections(mut data: &[u8], depth: u8) -> io::Result<(Vec<Section>, bool)> {
    if depth > 8 {
        return Err(io::Error::other("Excessive 3DV nesting"));
    }
    let mut result = Vec::new();
    let n = word(&mut data)?;
    for i in 0..n {
        if depth != 0 && data.is_empty() && i > 0 && n - i == 1 {
            return Ok((result, true));
        }
        let name = block(&mut data)?.to_vec();
        let mut bytes = block(&mut data)?;
        let content = match classify(&name) {
            Kind::Properties => Content::Properties(properties(bytes)?),
            Kind::Objects(nested) => {
                let mut objects = Vec::new();
                for _ in 0..word(&mut bytes)? {
                    let class = block(&mut bytes)?.to_vec();
                    let identifier = block(&mut bytes)?.to_vec();
                    let model = block(&mut bytes)?.to_vec();
                    let payload = block(&mut bytes)?;
                    let body = if nested {
                        let (sections, omitted) = sections(payload, depth + 1)?;
                        Body::Nested { sections, omitted }
                    } else {
                        Body::Properties(properties(payload)?)
                    };
                    objects.push(Object {
                        class,
                        identifier,
                        model,
                        body,
                    });
                }
                consumed(bytes)?;
                Content::Objects(objects)
            }
            Kind::Raw => Content::Raw(bytes.to_vec()),
        };
        result.push(Section { name, content });
    }
    consumed(data)?;
    Ok((result, false))
}

fn write_properties(items: &[Property]) -> io::Result<Vec<u8>> {
    let mut out = Vec::new();
    count(&mut out, items.len())?;
    for item in items {
        let mut p = Vec::new();
        let kind: &[u8] = match &item.value {
            Value::Integer(_) => b"INT",
            Value::Double(_) => b"DBL",
            Value::Text(_) => b"STR",
            Value::Unknown { kind, .. } => {
                if matches!(kind.as_slice(), b"INT" | b"DBL" | b"STR") {
                    return Err(io::Error::other("Reserved 3DV property type"));
                }
                kind
            }
        };
        sized(&mut p, kind)?;
        sized(&mut p, &item.name)?;
        match &item.value {
            Value::Integer(v) => {
                for n in v {
                    p.extend(n.to_le_bytes());
                }
            }
            Value::Double(v) => {
                for n in v {
                    p.extend(n.to_le_bytes());
                }
            }
            Value::Text(v) => sized(&mut p, v)?,
            Value::Unknown { data, .. } => p.extend(data),
        }
        sized(&mut out, &p)?;
    }
    Ok(out)
}

fn write_sections(items: &[Section], omitted: bool, depth: u8) -> io::Result<Vec<u8>> {
    if depth > 8 || omitted && items.is_empty() {
        return Err(io::Error::other("Invalid 3DV section list"));
    }
    let mut out = Vec::new();
    count(&mut out, items.len() + usize::from(omitted))?;
    for item in items {
        sized(&mut out, &item.name)?;
        match (classify(&item.name), &item.content) {
            (Kind::Properties, Content::Properties(p)) => sized(&mut out, &write_properties(p)?)?,
            (Kind::Objects(nested), Content::Objects(objects)) => {
                let mut bytes = Vec::new();
                count(&mut bytes, objects.len())?;
                for o in objects {
                    sized(&mut bytes, &o.class)?;
                    sized(&mut bytes, &o.identifier)?;
                    sized(&mut bytes, &o.model)?;
                    let data = match (nested, &o.body) {
                        (true, Body::Nested { sections, omitted }) => {
                            write_sections(sections, *omitted, depth + 1)?
                        }
                        (false, Body::Properties(p)) => write_properties(p)?,
                        _ => return Err(io::Error::other("Unexpected 3DV object type")),
                    };
                    sized(&mut bytes, &data)?;
                }
                sized(&mut out, &bytes)?;
            }
            (Kind::Raw, Content::Raw(bytes)) => sized(&mut out, bytes)?,
            _ => return Err(io::Error::other("Unexpected 3DV section type")),
        }
    }
    Ok(out)
}
pub struct ThreeDv;
impl Import<View> for ThreeDv {
    type Error = io::Error;
    fn import(&self, mut data: &[u8]) -> io::Result<View> {
        if word(&mut data)? != 1 {
            return Err(io::Error::other("Unsupported 3DV version"));
        }
        let mut metadata = Vec::new();
        for _ in 0..word(&mut data)? {
            metadata.push(block(&mut data)?.to_vec());
        }
        let (sections, _) = sections(data, 0)?;
        Ok(View { metadata, sections })
    }
}

impl Export<View> for ThreeDv {
    type Error = io::Error;
    fn export(&self, view: &View, out: &mut dyn Write) -> io::Result<()> {
        let mut data = 1u32.to_le_bytes().to_vec();
        count(&mut data, view.metadata.len())?;
        for entry in &view.metadata {
            sized(&mut data, entry)?;
        }
        data.extend(write_sections(&view.sections, false, 0)?);
        out.write_all(&data)
    }
}
