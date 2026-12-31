//! Transactional edits to a single native chart. Raw records remain the
//! source of truth for drawing details, interrupt data and inactive operands.
use std::io;

use tiara_flowchart::{Block, Graph};
use tiara_format_ports::ImportMapper;

use crate::{Flowchart, GraphMapper, Node, NodeData, mapper::encode_label};

mod blocks;
mod drawing;
mod links;

pub use blocks::{BlockSpec, block_spec};
pub use drawing::center;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Change {
    Add {
        x: i32,
        y: i32,
        block: BlockSpec,
    },
    Update {
        id: u32,
        block: BlockSpec,
    },
    Label {
        id: u32,
        text: String,
    },
    Move {
        id: u32,
        x: i32,
        y: i32,
    },
    Delete {
        id: u32,
    },
    Connect {
        source: u32,
        branch: u32,
        destination: u32,
    },
    Disconnect {
        source: u32,
        branch: u32,
    },
}

/// A complete revision 110 chart. The default 10 ms delay gives the
/// editor a useful first operation that can be changed or replaced.
#[must_use]
pub fn new_chart() -> Flowchart {
    let mut start = blocks::terminal(true, 110).node(0, [160, 60], Some(1));
    let mut wait = blocks::delay(10, false).node(1, [160, 180], Some(1));
    let mut stop = blocks::terminal(false, 110).node(2, [160, 300], Some(1));
    start.links = [vec![[1, 0]], vec![[3, 0]]];
    wait.links = [vec![[2, 0]], vec![[4, 0], [3, 1]]];
    stop.links[1].push([4, 1]);
    let first = links::wire(3, &start, 0, &wait, 0, 110);
    let last = links::wire(4, &wait, 0, &stop, 0, 110);
    Flowchart {
        version: 110,
        counter: 5,
        nodes: vec![start, wait, stop, first, last],
    }
}

fn block(graph: &Graph, id: u32) -> io::Result<&Block> {
    graph
        .blocks
        .iter()
        .find(|b| b.id == id)
        .ok_or_else(|| io::Error::other(format!("No flowchart block {id}.")))
}

fn record(chart: &mut Flowchart, id: u32) -> io::Result<&mut Node> {
    chart
        .nodes
        .iter_mut()
        .find(|n| n.id == id && n.kind != 10)
        .ok_or_else(|| io::Error::other(format!("No flowchart block {id}.")))
}

fn allocate(chart: &mut Flowchart) -> io::Result<u32> {
    let id = chart.counter;
    chart.counter = id
        .checked_add(1)
        .ok_or_else(|| io::Error::other("No free TFC node IDs."))?;
    Ok(id)
}

fn add(chart: &mut Flowchart, at: [i32; 2], spec: &BlockSpec) -> io::Result<()> {
    drawing::check_position(at)?;
    let family = if chart.version == 110 {
        Some(chart.nodes.first().and_then(|n| n.family).unwrap_or(1))
    } else {
        None
    };
    let body = blocks::body(spec, chart.version)?;
    let mut id = allocate(chart)?;
    // Older charts can number labels independently from record IDs.
    let used: std::collections::HashSet<_> = chart
        .nodes
        .iter()
        .filter_map(|n| {
            if let NodeData::Block { label, .. } = &n.data {
                Some(label.as_slice())
            } else {
                None
            }
        })
        .collect();
    while used.contains(blocks::label(id).as_slice()) {
        id = id
            .checked_add(1)
            .ok_or_else(|| io::Error::other("No free TFC labels."))?;
    }
    chart.counter = id
        .checked_add(1)
        .ok_or_else(|| io::Error::other("No free TFC node IDs."))?;
    chart.nodes.push(body.node(id, at, family));
    Ok(())
}

/// Apply one change. A failure leaves the original chart untouched.
///
/// # Errors
/// Rejects invalid block references, coordinates, branches, unsupported
/// revisions and edits that cannot be represented in the existing chart.
pub fn edit(chart: &Flowchart, change: &Change) -> io::Result<Flowchart> {
    let mut graph = GraphMapper.to_model(chart)?;
    let mut next = chart.clone();
    if matches!(
        change,
        Change::Add { .. }
            | Change::Connect { .. }
            | Change::Move { .. }
            | Change::Delete { .. }
            | Change::Disconnect { .. }
    ) {
        if chart.version == 111 {
            return Err(io::Error::other(
                "TFC 111 supports property and label edits only. Moving or rewiring would require unverified connector records.",
            ));
        }
        let minimum = chart
            .nodes
            .iter()
            .map(|n| n.id.saturating_add(1))
            .max()
            .unwrap_or_default();
        next.counter = next.counter.max(minimum);
    }
    match change {
        Change::Add { x, y, block } => add(&mut next, [*x, *y], block)?,
        Change::Update { id, block: spec } => {
            let prior = block(&graph, *id)?;
            blocks::update(record(&mut next, *id)?, prior, spec, chart.version)?;
        }
        Change::Label { id, text } => {
            if text.chars().any(char::is_control) {
                return Err(io::Error::other(
                    "A flowchart label cannot contain control characters.",
                ));
            }
            if let NodeData::Block { user_label, .. } = &mut record(&mut next, *id)?.data {
                *user_label = encode_label(text, chart.version)?;
            }
        }
        Change::Move { id, x, y } => {
            let from = center(block(&graph, *id)?);
            if from == [*x, *y] {
                return Ok(chart.clone());
            }
            drawing::translate(record(&mut next, *id)?, from, [*x, *y])?;
            links::apply(&mut next, &mut graph, change)?;
        }
        Change::Connect { .. } | Change::Disconnect { .. } | Change::Delete { .. } => {
            links::apply(&mut next, &mut graph, change)?;
        }
    }
    GraphMapper.to_model(&next)?;
    Ok(next)
}
