//! TFC graph relationships and edits. The original drawing and operation
//! records remain authoritative for data that the editor does not represent.
use std::collections::{HashMap, HashSet};
use std::io;

use tiara_flowchart::{Block, Connection, Drawing, Expression, Graph, Operation, TimeUnit};
use tiara_format_ports::{ExportMapper, ImportMapper};
use tiara_formats::windows_1252::{ansi_byte, ansi_char};

use crate::{Flowchart, Node, NodeData, Operation as Record, Shape};

fn decode(bytes: &[u8], version: u32) -> io::Result<String> {
    if version == 111 {
        return String::from_utf8(bytes.to_vec()).map_err(io::Error::other);
    }
    Ok(bytes.iter().copied().map(ansi_char).collect())
}

pub fn encode_label(text: &str, version: u32) -> io::Result<Vec<u8>> {
    if version == 111 {
        return Ok(text.as_bytes().to_vec());
    }
    encode(text)
}

pub fn encode(text: &str) -> io::Result<Vec<u8>> {
    text.chars()
        .map(|ch| {
            ansi_byte(ch).ok_or_else(|| {
                io::Error::other(format!("TFC cannot represent {ch:?} in Windows-1252."))
            })
        })
        .collect()
}

fn drawing(node: &Node, version: u32) -> io::Result<Drawing> {
    let mut paths = Vec::new();
    let mut captions = Vec::new();
    for shape in &node.shapes {
        match shape {
            // Anchors can be identical across blocks. Connector local points
            // can be opaque. Only world vertices are diagram coordinates.
            Shape::Path { world, .. } => paths.push(world.iter().map(|p| [p.x, p.y]).collect()),
            Shape::Text { caption, .. } => captions.push(decode(caption, version)?),
        }
    }
    Ok(Drawing { paths, captions })
}

fn operation(kind: u8, record: &Record, version: u32) -> io::Result<Operation> {
    Ok(match (kind, record) {
        (
            1..=4,
            Record::Expression {
                argument,
                mode,
                modifier,
                left,
                right,
                flag,
                bit_option,
            },
        ) if modifier.is_some() == (kind >= 3)
            && bit_option.is_some() == (kind == 1 && version == 110) =>
        {
            Operation::Expression {
                kind: match kind {
                    1 => Expression::TestBit,
                    2 => Expression::Compare,
                    3 => Expression::Assign,
                    _ => Expression::Arithmetic,
                },
                argument: *argument,
                left: decode(left, version)?,
                right: decode(right, version)?,
                flag: *flag,
                bit_option: *bit_option,
                mode: *mode,
                modifier: *modifier,
            }
        }
        (5, Record::Delay { duration, options }) => Operation::Delay {
            duration: *duration,
            unit: match options {
                [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0] => TimeUnit::Milliseconds,
                [0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0] => TimeUnit::Microseconds,
                _ => TimeUnit::Unknown,
            },
        },
        (
            6 | 7,
            Record::Port {
                argument,
                mode,
                left,
                right,
                mask,
            },
        ) => Operation::Port {
            output: kind == 7,
            left: decode(left, version)?,
            right: decode(right, version)?,
            argument: *argument,
            mode: *mode,
            mask: *mask,
        },
        (8 | 9, Record::Terminal(entry)) if entry.is_some() == (version >= 108) => {
            let (mode, name) = entry
                .as_ref()
                .map(|(mode, name)| decode(name, version).map(|name| (*mode, name)))
                .transpose()?
                .unwrap_or_default();
            if kind == 8 {
                Operation::Start { mode, name }
            } else {
                Operation::Stop { mode, name }
            }
        }
        (
            11,
            Record::Interrupt {
                name, parameter, ..
            },
        ) if version >= 108 => Operation::Interrupt {
            name: decode(name, version)?,
            parameter: *parameter,
        },
        (12, Record::Code { lines, .. }) if version == 110 => Operation::Code {
            lines: lines
                .iter()
                .map(|line| decode(line, version))
                .collect::<io::Result<_>>()?,
        },
        _ => return Err(io::Error::other("Incompatible TFC block operation.")),
    })
}

pub struct GraphMapper;

impl ImportMapper<Flowchart, Graph> for GraphMapper {
    type Error = io::Error;

    fn to_model(&self, chart: &Flowchart) -> io::Result<Graph> {
        if !crate::streams::supported(chart.version) {
            return Err(io::Error::other("Unsupported TFC graph version."));
        }
        let mut ids = HashSet::new();
        let mut outputs = HashMap::new();
        let mut records = HashMap::new();
        let mut blocks = Vec::new();
        let mut connections = Vec::new();
        for node in &chart.nodes {
            crate::check_kind(chart.version, node.kind)?;
            crate::check_family(chart.version, node.family)?;
            if !ids.insert(node.id) {
                return Err(io::Error::other(format!("Duplicate TFC node {}.", node.id)));
            }
            match &node.data {
                NodeData::Block {
                    label,
                    user_label,
                    operation: op,
                } => {
                    records.insert(node.id, node);
                    let pins = node.links[0].as_slice();
                    let len = if chart.version >= 110 {
                        pins.len().min(output_count(node))
                    } else {
                        pins.len()
                    };
                    outputs.insert(node.id, &pins[..len]);
                    blocks.push(Block {
                        id: node.id,
                        label: decode(label, chart.version)?,
                        user_label: decode(user_label, chart.version)?,
                        operation: operation(node.kind, op, chart.version)?,
                        drawing: drawing(node, chart.version)?,
                    });
                }
                NodeData::Connector { fields, extension } => {
                    // Revision 110 can keep the previous owner ID after a block is replaced.
                    // The connector endpoints and the live source branch must agree.
                    let [_, _, branch, owner, source, _, destination, input] = *fields;
                    // Some files omit back-references in block.links[1].
                    // The connector and the source's ordered outputs agree.
                    if node.kind != 10
                        || extension.is_some() != (chart.version >= 106)
                        || (chart.version != 110 && owner != source)
                        || !node.links[0].is_empty()
                        || !matches!(node.links[1].as_slice(), [[a, _], [b, _]] if (*a, *b) == (source, destination))
                    {
                        return Err(io::Error::other(format!(
                            "Inconsistent TFC connector {}.",
                            node.id
                        )));
                    }
                    connections.push(Connection {
                        id: Some(node.id),
                        source,
                        branch,
                        destination,
                        input,
                        drawing: drawing(node, chart.version)?,
                    });
                }
            }
        }
        if chart.version >= 110 {
            direct_connections(&records, &mut connections, chart)?;
        }
        check_outputs(&connections, &outputs)?;
        Ok(Graph {
            blocks,
            connections,
        })
    }
}

fn check_outputs(
    connections: &[Connection],
    outputs: &HashMap<u32, &[[u32; 2]]>,
) -> io::Result<()> {
    let mut seen = HashSet::new();
    for c in connections {
        if !outputs.contains_key(&c.destination)
            || outputs
                .get(&c.source)
                .and_then(|v| v.get(c.branch as usize))
                != Some(&[c.destination, c.input])
            || !seen.insert((c.source, c.branch))
        {
            return Err(io::Error::other(format!(
                "Invalid TFC branch {} on block {}.",
                c.branch, c.source
            )));
        }
    }
    if seen.len() != outputs.values().map(|v| v.len()).sum::<usize>() {
        return Err(io::Error::other(
            "Missing TFC connector for a block output.",
        ));
    }
    Ok(())
}

// The first slots are logical outputs. A touching predecessor can occupy
// an extra input slot, followed by unused pins with the all-ones sentinel.
// A wire ending at the join can share the same physical endpoint on both
// blocks. Keep its polyline but follow the branch's logical destination.
const fn output_count(node: &Node) -> usize {
    match node.kind {
        1 | 2 => 2,
        9 => 0,
        _ => 1,
    }
}

fn direct_connections(
    blocks: &HashMap<u32, &Node>,
    wires: &mut Vec<Connection>,
    chart: &Flowchart,
) -> io::Result<()> {
    let invalid = || io::Error::other("TFC direct connection is not reciprocal.");
    let mut joins = HashMap::new();
    let mut direct = Vec::new();
    for target in chart.nodes.iter().filter(|n| n.kind != 10) {
        let slot = output_count(target);
        let mut extra = target.links[0].iter().skip(slot);
        let Some(&[source, branch]) = extra.next() else {
            continue;
        };
        if extra.any(|p| *p != [u32::MAX, 0]) {
            return Err(invalid());
        }
        if source == u32::MAX && branch == 0 {
            continue;
        }
        let from = *blocks.get(&source).ok_or_else(invalid)?;
        if target.kind == 8
            || output_count(from) != 1
            || branch != 0
            || from.links[0].first() != Some(&[target.id, 0])
        {
            return Err(invalid());
        }
        let peer = from.links[1].first().ok_or_else(invalid)?;
        let back = target.links[1].get(slot).ok_or_else(invalid)?;
        let index = u32::try_from(slot).map_err(io::Error::other)?;
        let ordinary = *peer == [target.id, index] && *back == [source, 0];
        if !ordinary
            && (peer != back
                || peer[1] != 1
                || joins.insert(peer[0], (source, target.id)).is_some())
        {
            return Err(invalid());
        }
        direct.push(Connection {
            id: None,
            source,
            branch: 0,
            destination: target.id,
            input: 0,
            drawing: Drawing {
                paths: vec![],
                captions: vec![],
            },
        });
    }
    for wire in wires.iter_mut() {
        if let Some((physical, logical)) = wire.id.and_then(|id| joins.remove(&id)) {
            if wire.destination != physical || wire.input != 0 {
                return Err(invalid());
            }
            wire.destination = logical;
            wire.input = 1;
        }
    }
    if !joins.is_empty() {
        return Err(invalid());
    }
    wires.extend(direct);
    Ok(())
}

/// Apply supported edits to the exact source records. Never synthesize
/// missing style bytes or silently drop a change to an unsupported field.
pub struct EditMapper<'a>(pub &'a Flowchart);

impl ExportMapper<Graph, Flowchart> for EditMapper<'_> {
    type Error = io::Error;

    fn to_record(&self, graph: &Graph) -> io::Result<Flowchart> {
        let mut original = GraphMapper.to_model(self.0)?;
        let mut edited = self.0.clone();
        let records = edited.nodes.iter_mut().filter(|n| n.kind != 10);
        for ((old, new), node) in original.blocks.iter_mut().zip(&graph.blocks).zip(records) {
            let NodeData::Block {
                user_label,
                operation,
                ..
            } = &mut node.data
            else {
                return Err(io::Error::other("TFC expected a block."));
            };
            if old.user_label != new.user_label {
                if new.user_label.contains('\0') {
                    return Err(io::Error::other("TFC labels cannot contain NUL."));
                }
                *user_label = encode_label(&new.user_label, self.0.version)?;
                old.user_label.clone_from(&new.user_label);
            }
            if let (
                Record::Delay { duration, .. },
                Operation::Delay {
                    duration: value, ..
                },
            ) = (operation, &new.operation)
                && *duration != *value
            {
                old.set_delay(*value).map_err(io::Error::other)?;
                *duration = *value;
                if let Some(Shape::Text { caption, .. }) = node
                    .shapes
                    .iter_mut()
                    .find(|s| matches!(s, Shape::Text { .. }))
                {
                    *caption = encode_label(&old.drawing.captions[0], self.0.version)?;
                }
            }
        }
        if &original != graph {
            return Err(io::Error::other(
                "Unsupported TFC edit. Only user labels and standard delay values can be changed.",
            ));
        }
        Ok(edited)
    }
}
