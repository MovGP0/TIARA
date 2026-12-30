//! TFC graph relationships and edits. The original drawing and operation
//! records remain authoritative for data that the editor does not represent.
use std::collections::{HashMap, HashSet};
use std::io;

use tiara_flowchart::{Block, Connection, Drawing, Expression, Graph, Operation, TimeUnit};
use tiara_format_ports::{ExportMapper, ImportMapper};
use tiara_formats::windows_1252::{ansi_byte, ansi_char};

use crate::{Flowchart, Node, NodeData, Operation as Record, Shape};

fn decode(bytes: &[u8]) -> String {
    bytes.iter().copied().map(ansi_char).collect()
}

fn encode(text: &str) -> io::Result<Vec<u8>> {
    text.chars()
        .map(|ch| {
            ansi_byte(ch).ok_or_else(|| {
                io::Error::other(format!("TFC cannot represent {ch:?} in Windows-1252."))
            })
        })
        .collect()
}

fn drawing(node: &Node) -> Drawing {
    let mut paths = Vec::new();
    let mut captions = Vec::new();
    for shape in &node.shapes {
        match shape {
            // Anchors can be identical across blocks. Connector local points
            // can be opaque. Only world vertices are diagram coordinates.
            Shape::Path { world, .. } => paths.push(world.iter().map(|p| [p.x, p.y]).collect()),
            Shape::Text { caption, .. } => captions.push(decode(caption)),
        }
    }
    Drawing { paths, captions }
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
            },
        ) if modifier.is_some() == (kind >= 3) => Operation::Expression {
            kind: match kind {
                1 => Expression::TestBit,
                2 => Expression::Compare,
                3 => Expression::Assign,
                _ => Expression::Arithmetic,
            },
            argument: *argument,
            left: decode(left),
            right: decode(right),
            flag: *flag,
            mode: *mode,
            modifier: *modifier,
        },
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
            left: decode(left),
            right: decode(right),
            argument: *argument,
            mode: *mode,
            mask: *mask,
        },
        (8 | 9, Record::Terminal(entry)) if entry.is_some() == (version == 108) => {
            let (mode, name) = entry
                .as_ref()
                .map_or_else(|| (0, String::new()), |(mode, name)| (*mode, decode(name)));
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
        ) if version == 108 => Operation::Interrupt {
            name: decode(name),
            parameter: *parameter,
        },
        _ => return Err(io::Error::other("Incompatible TFC block operation.")),
    })
}

pub struct GraphMapper;

impl ImportMapper<Flowchart, Graph> for GraphMapper {
    type Error = io::Error;

    fn to_model(&self, chart: &Flowchart) -> io::Result<Graph> {
        if !matches!(chart.version, 104 | 108) {
            return Err(io::Error::other("Unsupported TFC graph version."));
        }
        let mut ids = HashSet::new();
        let mut outputs = HashMap::new();
        let mut blocks = Vec::new();
        let mut connections = Vec::new();
        for node in &chart.nodes {
            if !ids.insert(node.id) {
                return Err(io::Error::other(format!("Duplicate TFC node {}.", node.id)));
            }
            match &node.data {
                NodeData::Block {
                    label,
                    user_label,
                    operation: op,
                } => {
                    outputs.insert(node.id, &node.links[0]);
                    blocks.push(Block {
                        id: node.id,
                        label: decode(label),
                        user_label: decode(user_label),
                        operation: operation(node.kind, op, chart.version)?,
                        drawing: drawing(node),
                    });
                }
                NodeData::Connector { fields, extension } => {
                    let [_, _, branch, owner, source, _, destination, input] = *fields;
                    // Some files omit back-references in block.links[1].
                    // The connector and the source's ordered outputs agree.
                    if node.kind != 10
                        || extension.is_some() != (chart.version == 108)
                        || owner != source
                        || !node.links[0].is_empty()
                        || !matches!(node.links[1].as_slice(), [[a, _], [b, _]] if (*a, *b) == (source, destination))
                    {
                        return Err(io::Error::other(format!(
                            "Inconsistent TFC connector {}.",
                            node.id
                        )));
                    }
                    connections.push(Connection {
                        id: node.id,
                        source,
                        branch,
                        destination,
                        input,
                        drawing: drawing(node),
                    });
                }
            }
        }
        let mut seen = HashSet::new();
        for c in &connections {
            if !outputs.contains_key(&c.destination)
                || outputs
                    .get(&c.source)
                    .and_then(|v| v.get(c.branch as usize))
                    != Some(&[c.destination, c.input])
                || !seen.insert((c.source, c.branch))
            {
                return Err(io::Error::other(format!(
                    "Invalid TFC branch on connector {}.",
                    c.id
                )));
            }
        }
        if seen.len() != outputs.values().map(|v| v.len()).sum::<usize>() {
            return Err(io::Error::other(
                "Missing TFC connector for a block output.",
            ));
        }
        Ok(Graph {
            blocks,
            connections,
        })
    }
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
                *user_label = encode(&new.user_label)?;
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
                    *caption = encode(&old.drawing.captions[0])?;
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
