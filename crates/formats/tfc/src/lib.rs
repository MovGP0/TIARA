//! `TINA flowchart` import and export boundary (TIARA-8a4.36.63).
//! Revisions 104, 106, 108 and 110 store counted shapes, node links and variant-specific
//! operations. Byte strings and opaque drawing attributes retain their original
//! encoding. Unknown discriminators fail because nodes lack a size prefix.
#![forbid(unsafe_code)]

use std::io::{self, Read, Write};
use tiara_format_ports::{Export, Format, Import};

mod editor;
mod mapper;
pub use editor::{BlockSpec, Change, block_spec, center, edit, new_chart};
mod streams;
pub use mapper::{EditMapper, GraphMapper};
pub use streams::TfcStreams;

pub const FORMAT: Format = Format {
    id: "tfc",
    name: "TINA flowchart",
    extensions: &["tfc"],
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Flowchart {
    pub version: u32,
    pub counter: u32,
    pub nodes: Vec<Node>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub kind: u8,
    pub shapes: Vec<Shape>,
    pub anchors: [Point; 2],
    pub flags: [u8; 5],
    pub id: u32,
    pub attributes: [u8; 3],
    /// MCU family code carried by each node in revision 110.
    pub family: Option<u32>,
    pub links: [Vec<[u32; 2]>; 2],
    pub marker: u8,
    pub data: NodeData,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeData {
    Connector {
        fields: [u32; 8],
        extension: Option<u32>,
    },
    Block {
        label: Vec<u8>,
        user_label: Vec<u8>,
        operation: Operation,
    },
}
/// Discriminators are retained when several node kinds share a record layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Operation {
    Expression {
        argument: u32,
        mode: u8,
        modifier: Option<u8>,
        left: Vec<u8>,
        right: Vec<u8>,
        flag: u8,
        bit_option: Option<u8>,
    },
    Code {
        options: [u8; 15],
        lines: Vec<Vec<u8>>,
    },
    Port {
        argument: u32,
        mode: u8,
        left: Vec<u8>,
        right: Vec<u8>,
        mask: u32,
    },
    Delay {
        duration: u32,
        options: [u8; 11],
    },
    Terminal(Option<(u8, Vec<u8>)>),
    Interrupt {
        options: [u8; 16],
        name: Vec<u8>,
        parameter: u32,
        settings: Settings,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Settings {
    Short([u8; 5]),
    Long([u8; 36]),
    Device { tag: u8, data: Vec<u8> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shape {
    Path {
        kind: u8,
        flag: u8,
        local: Vec<Point>,
        world: Vec<Point>,
        style: [u8; 54],
        markers: Vec<[u8; 17]>,
        attributes: [u8; 19],
    },
    Text {
        style: [u8; 53],
        caption: Vec<u8>,
        expression: Vec<u8>,
        attributes: [u8; 25],
    },
}

fn byte(data: &mut &[u8]) -> io::Result<u8> {
    Ok(fixed::<1>(data)?[0])
}

fn point(data: &mut &[u8]) -> io::Result<Point> {
    Ok(Point {
        x: i32::from_le_bytes(fixed(data)?),
        y: i32::from_le_bytes(fixed(data)?),
    })
}

fn shape(data: &mut &[u8]) -> io::Result<Shape> {
    let kind = byte(data)?;
    match kind {
        0..=2 => {
            let flag = byte(data)?;
            let n = word(data)?;
            let m = word(data)?;
            let mut local = Vec::new();
            let mut world = Vec::new();
            for _ in 0..n {
                local.push(point(data)?);
            }
            for _ in 0..m {
                world.push(point(data)?);
            }
            let style = fixed(data)?;
            let mut markers = Vec::new();
            for _ in 0..word(data)? {
                markers.push(fixed(data)?);
            }
            Ok(Shape::Path {
                kind,
                flag,
                local,
                world,
                style,
                markers,
                attributes: fixed(data)?,
            })
        }
        3 => Ok(Shape::Text {
            style: fixed(data)?,
            caption: block(data)?.to_vec(),
            expression: block(data)?.to_vec(),
            attributes: fixed(data)?,
        }),
        _ => Err(io::Error::other("Unknown TFC shape")),
    }
}

// Interrupt settings have no length prefix. The same tag has different
// sizes on different MCU families. Only accept verified combinations.
fn settings_size(family: u32, tag: u8) -> io::Result<usize> {
    match (family, tag) {
        (1, 6 | 7) => Ok(92),
        (2, 1 | 6) => Ok(12),
        (2, 8 | 9) => Ok(136),
        (4, 1) => Ok(4),
        (4, 11 | 13) => Ok(100),
        (8, 1) => Ok(8),
        (8, 31) => Ok(120),
        _ => Err(io::Error::other(format!(
            "Unsupported TFC interrupt {tag} for family {family}."
        ))),
    }
}

fn operation(
    data: &mut &[u8],
    kind: u8,
    version: u32,
    family: Option<u32>,
) -> io::Result<Operation> {
    match kind {
        1..=4 => Ok(Operation::Expression {
            argument: word(data)?,
            mode: byte(data)?,
            modifier: (kind >= 3).then(|| byte(data)).transpose()?,
            left: block(data)?.to_vec(),
            right: block(data)?.to_vec(),
            flag: byte(data)?,
            bit_option: (version == 110 && kind == 1)
                .then(|| byte(data))
                .transpose()?,
        }),
        5 => Ok(Operation::Delay {
            duration: word(data)?,
            options: fixed(data)?,
        }),
        6 | 7 => Ok(Operation::Port {
            argument: word(data)?,
            mode: byte(data)?,
            left: block(data)?.to_vec(),
            right: block(data)?.to_vec(),
            mask: word(data)?,
        }),
        8 | 9 => Ok(Operation::Terminal(if version >= 108 {
            Some((byte(data)?, block(data)?.to_vec()))
        } else {
            None
        })),
        11 if version >= 108 => {
            let options = fixed(data)?;
            let tag = byte(data)?;
            let name = block(data)?.to_vec();
            let parameter = word(data)?;
            let settings = match (family, tag) {
                (Some(id), _) => Settings::Device {
                    tag,
                    data: data
                        .split_off(..settings_size(id, tag)?)
                        .ok_or_else(|| io::Error::other("Truncated TFC interrupt settings."))?
                        .to_vec(),
                },
                (None, 1) => Settings::Short(fixed(data)?),
                (None, 2) => Settings::Long(fixed(data)?),
                _ => return Err(io::Error::other("Unknown TFC interrupt")),
            };
            Ok(Operation::Interrupt {
                options,
                name,
                parameter,
                settings,
            })
        }
        12 if version == 110 => {
            let options = fixed(data)?;
            let mut lines = Vec::new();
            for _ in 0..word(data)? {
                lines.push(block(data)?.to_vec());
            }
            Ok(Operation::Code { options, lines })
        }
        _ => Err(io::Error::other("Unknown TFC node")),
    }
}

fn node(data: &mut &[u8], version: u32) -> io::Result<Node> {
    let kind = byte(data)?;
    let mut shapes = Vec::new();
    for _ in 0..word(data)? {
        shapes.push(shape(data)?);
    }
    let anchors = [point(data)?, point(data)?];
    if word(data)? != u32::from(kind) {
        return Err(io::Error::other("Inconsistent TFC node type"));
    }
    let flags = fixed(data)?;
    let id = word(data)?;
    let attributes = fixed(data)?;
    let family = (version == 110).then(|| word(data)).transpose()?;
    let mut links = [Vec::new(), Vec::new()];
    for group in &mut links {
        for _ in 0..word(data)? {
            group.push([word(data)?, word(data)?]);
        }
    }
    let marker = byte(data)?;
    let data = if kind == 10 {
        let mut fields = [0; 8];
        for n in &mut fields {
            *n = word(data)?;
        }
        NodeData::Connector {
            fields,
            extension: (version >= 106).then(|| word(data)).transpose()?,
        }
    } else {
        NodeData::Block {
            label: block(data)?.to_vec(),
            user_label: block(data)?.to_vec(),
            operation: operation(data, kind, version, family)?,
        }
    };
    Ok(Node {
        kind,
        shapes,
        anchors,
        flags,
        id,
        attributes,
        family,
        links,
        marker,
        data,
    })
}
pub struct Tfc;
impl Import<Flowchart> for Tfc {
    type Error = io::Error;
    fn import(&self, mut data: &[u8]) -> io::Result<Flowchart> {
        let chart = streams::read_chart(&mut data)?;
        if !data.is_empty() {
            return Err(io::Error::other("Trailing TFC data"));
        }
        Ok(chart)
    }
}

fn write_point(out: &mut Vec<u8>, p: &Point) {
    out.extend(p.x.to_le_bytes());
    out.extend(p.y.to_le_bytes());
}

fn write_shape(out: &mut Vec<u8>, item: &Shape) -> io::Result<()> {
    match item {
        Shape::Path {
            kind,
            flag,
            local,
            world,
            style,
            markers,
            attributes,
        } => {
            if *kind > 2 {
                return Err(io::Error::other("Invalid TFC path"));
            }
            out.extend([*kind, *flag]);
            count(out, local.len())?;
            count(out, world.len())?;
            for p in local.iter().chain(world) {
                write_point(out, p);
            }
            out.extend(style);
            count(out, markers.len())?;
            for m in markers {
                out.extend(m);
            }
            out.extend(attributes);
        }
        Shape::Text {
            style,
            caption,
            expression,
            attributes,
        } => {
            out.push(3);
            out.extend(style);
            sized(out, caption)?;
            sized(out, expression)?;
            out.extend(attributes);
        }
    }
    Ok(())
}

fn write_operation(
    out: &mut Vec<u8>,
    op: &Operation,
    kind: u8,
    version: u32,
    family: Option<u32>,
) -> io::Result<()> {
    match op {
        Operation::Expression {
            argument,
            mode,
            modifier,
            left,
            right,
            flag,
            bit_option,
        } if (1..=4).contains(&kind)
            && modifier.is_some() == (kind >= 3)
            && bit_option.is_some() == (kind == 1 && version == 110) =>
        {
            out.extend(argument.to_le_bytes());
            out.push(*mode);
            out.extend(modifier);
            sized(out, left)?;
            sized(out, right)?;
            out.push(*flag);
            out.extend(bit_option);
        }
        Operation::Code { options, lines } if kind == 12 && version == 110 => {
            out.extend(options);
            count(out, lines.len())?;
            for line in lines {
                sized(out, line)?;
            }
        }
        Operation::Port {
            argument,
            mode,
            left,
            right,
            mask,
        } if matches!(kind, 6 | 7) => {
            out.extend(argument.to_le_bytes());
            out.push(*mode);
            sized(out, left)?;
            sized(out, right)?;
            out.extend(mask.to_le_bytes());
        }
        Operation::Delay { duration, options } if kind == 5 => {
            out.extend(duration.to_le_bytes());
            out.extend(options);
        }
        Operation::Terminal(value)
            if matches!(kind, 8 | 9) && value.is_some() == (version >= 108) =>
        {
            if let Some((flag, name)) = value {
                out.push(*flag);
                sized(out, name)?;
            }
        }
        Operation::Interrupt {
            options,
            name,
            parameter,
            settings,
        } if kind == 11 && version >= 108 => {
            out.extend(options);
            let (tag, bytes): (u8, &[u8]) = match (family, settings) {
                (None, Settings::Short(b)) => (1, b),
                (None, Settings::Long(b)) => (2, b),
                (Some(id), Settings::Device { tag, data })
                    if settings_size(id, *tag)? == data.len() =>
                {
                    (*tag, data)
                }
                _ => return Err(io::Error::other("Invalid TFC interrupt settings.")),
            };
            out.push(tag);
            sized(out, name)?;
            out.extend(parameter.to_le_bytes());
            out.extend(bytes);
        }
        _ => {
            return Err(io::Error::other(
                "Invalid TFC operation for kind or version",
            ));
        }
    }
    Ok(())
}

fn write_node(out: &mut Vec<u8>, item: &Node, version: u32) -> io::Result<()> {
    out.push(item.kind);
    count(out, item.shapes.len())?;
    for s in &item.shapes {
        write_shape(out, s)?;
    }
    for p in &item.anchors {
        write_point(out, p);
    }
    out.extend(u32::from(item.kind).to_le_bytes());
    out.extend(item.flags);
    out.extend(item.id.to_le_bytes());
    out.extend(item.attributes);
    if item.family.is_some() != (version == 110) {
        return Err(io::Error::other("Invalid TFC node family for revision."));
    }
    if let Some(id) = item.family {
        out.extend(id.to_le_bytes());
    }
    for links in &item.links {
        count(out, links.len())?;
        for pair in links {
            for n in pair {
                out.extend(n.to_le_bytes());
            }
        }
    }
    out.push(item.marker);
    match &item.data {
        NodeData::Connector { fields, extension } => {
            if item.kind != 10 || extension.is_some() != (version >= 106) {
                return Err(io::Error::other("Invalid TFC connector"));
            }
            for n in fields {
                out.extend(n.to_le_bytes());
            }
            if let Some(n) = extension {
                out.extend(n.to_le_bytes());
            }
        }
        NodeData::Block {
            label,
            user_label,
            operation,
        } => {
            sized(out, label)?;
            sized(out, user_label)?;
            write_operation(out, operation, item.kind, version, item.family)?;
        }
    }
    Ok(())
}

impl Export<Flowchart> for Tfc {
    type Error = io::Error;
    fn export(&self, chart: &Flowchart, out: &mut dyn Write) -> io::Result<()> {
        if !streams::supported(chart.version) {
            return Err(io::Error::other("Unsupported TFC version"));
        }
        let mut bytes = chart.version.to_le_bytes().to_vec();
        bytes.extend(chart.counter.to_le_bytes());
        count(&mut bytes, chart.nodes.len())?;
        for n in &chart.nodes {
            write_node(&mut bytes, n, chart.version)?;
        }
        out.write_all(&bytes)
    }
}
