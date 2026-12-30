//! Keep connector records and the ordered branch tables in agreement.
//! Explicit wires may coexist with pin-to-pin contacts. On a structural
//! edit, turn affected contacts into wires before moving their endpoints.
use std::collections::{HashMap, HashSet};
use std::io;

use tiara_flowchart::{Connection, Drawing, Graph};

use super::{Change, allocate, block, drawing, record};
use crate::{Flowchart, Node, NodeData, Point};

pub(super) fn wire(id: u32, from: &Node, branch: u32, to: &Node, input: u32, version: u32) -> Node {
    Node {
        id,
        family: from.family,
        kind: 10,
        shapes: drawing::route(from, branch, to),
        anchors: [Point { x: 0, y: 0 }, Point { x: 0, y: 0 }],
        flags: [0; 5],
        attributes: [0; 3],
        marker: 0,
        links: [vec![], vec![[from.id, branch], [to.id, 0]]],
        data: NodeData::Connector {
            fields: [0, 0, branch, from.id, from.id, 0, to.id, input],
            extension: (version >= 106).then_some(1),
        },
    }
}

fn connect(
    chart: &mut Flowchart,
    graph: &mut Graph,
    source: u32,
    branch: u32,
    destination: u32,
) -> io::Result<()> {
    let kind = record(chart, source)?.kind;
    if kind == 9 {
        return Err(io::Error::other("Stop has no output."));
    }
    if branch > u32::from(matches!(kind, 1 | 2)) {
        return Err(io::Error::other("Unknown flowchart output branch."));
    }
    if record(chart, destination)?.kind == 8 {
        return Err(io::Error::other("Start has no input."));
    }
    let input = u32::from(
        graph
            .connections
            .iter()
            .any(|e| e.destination == destination && e.input == 0),
    );
    if let Some(edge) = graph
        .connections
        .iter_mut()
        .find(|e| e.source == source && e.branch == branch)
    {
        if edge.destination != destination {
            edge.destination = destination;
            edge.input = input;
        }
    } else {
        graph.connections.push(Connection {
            id: None,
            source,
            branch,
            destination,
            input,
            drawing: Drawing {
                paths: vec![],
                captions: vec![],
            },
        });
    }
    Ok(())
}

pub(super) fn apply(chart: &mut Flowchart, graph: &mut Graph, change: &Change) -> io::Result<()> {
    let mut affected = HashSet::new();
    let mut moved = None;
    let mut removed = HashSet::new();
    match *change {
        Change::Move { id, .. } => {
            affected.insert(id);
            moved = Some(id);
        }
        Change::Connect {
            source,
            branch,
            destination,
        } => {
            if let Some(w) = graph
                .connections
                .iter()
                .find(|w| w.source == source && w.branch == branch)
            {
                if w.destination == destination {
                    return Ok(());
                }
                affected.insert(w.destination);
            }
            connect(chart, graph, source, branch, destination)?;
            affected.extend([source, destination]);
        }
        Change::Disconnect { source, branch } => {
            let index = graph
                .connections
                .iter()
                .position(|w| w.source == source && w.branch == branch)
                .ok_or_else(|| io::Error::other("No wire on the selected output."))?;
            let old = graph.connections.remove(index);
            removed.extend(old.id);
            affected.extend([source, old.destination]);
        }
        Change::Delete { id } => {
            block(graph, id)?;
            removed.insert(id);
            graph.connections.retain(|w| {
                if w.source == id || w.destination == id {
                    affected.extend([w.source, w.destination]);
                    removed.extend(w.id);
                    false
                } else {
                    true
                }
            });
            affected.remove(&id);
        }
        _ => return Err(io::Error::other("Unknown flowchart connection change.")),
    }
    chart.nodes.retain(|n| !removed.contains(&n.id));
    if moved.is_none()
        || graph.connections.iter().any(|e| {
            e.id.is_none() && (affected.contains(&e.source) || affected.contains(&e.destination))
        })
    {
        materialize(&graph.connections, &mut affected);
    } else {
        affected.clear();
    }
    reconcile(chart, &mut graph.connections, &affected, moved)
}

/// A contact can form a chain. All its members must stop referring to
/// adjacent blocks as direct peers when any one member moves.
fn materialize(edges: &[Connection], affected: &mut HashSet<u32>) {
    let mut neighbours: HashMap<u32, Vec<u32>> = HashMap::new();
    for e in edges.iter().filter(|e| e.id.is_none()) {
        neighbours.entry(e.source).or_default().push(e.destination);
        neighbours.entry(e.destination).or_default().push(e.source);
    }
    let mut todo: Vec<_> = affected.iter().copied().collect();
    while let Some(block) = todo.pop() {
        if let Some(peers) = neighbours.remove(&block) {
            todo.extend(peers.into_iter().filter(|&p| affected.insert(p)));
        }
    }
}

fn reconcile(
    chart: &mut Flowchart,
    edges: &mut [Connection],
    affected: &HashSet<u32>,
    moved: Option<u32>,
) -> io::Result<()> {
    let index: HashMap<_, _> = chart
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.id, i))
        .collect();
    let locate = |id| {
        index
            .get(&id)
            .copied()
            .ok_or_else(|| io::Error::other("Missing TFC connection endpoint."))
    };
    for e in edges.iter_mut() {
        if let Some(id) = e.id {
            let at = locate(id)?;
            let previous = &chart.nodes[at];
            let NodeData::Connector { fields, .. } = &previous.data else {
                return Err(io::Error::other("Missing TFC connector."));
            };
            let retarget = affected.contains(&e.destination)
                && (fields[6] != e.destination || fields[7] != e.input);
            if retarget || moved == Some(e.source) || moved == Some(e.destination) {
                let route = drawing::route(
                    &chart.nodes[locate(e.source)?],
                    e.branch,
                    &chart.nodes[locate(e.destination)?],
                );
                let edge = &mut chart.nodes[at];
                if retarget && let NodeData::Connector { fields, .. } = &mut edge.data {
                    fields[6] = e.destination;
                    fields[7] = e.input;
                    edge.links[1][1][0] = e.destination;
                }
                drawing::reroute(edge, route)?;
            }
        } else if affected.contains(&e.source) {
            let id = allocate(chart)?;
            chart.nodes.push(wire(
                id,
                &chart.nodes[locate(e.source)?],
                e.branch,
                &chart.nodes[locate(e.destination)?],
                e.input,
                chart.version,
            ));
            e.id = Some(id);
        }
    }
    let mut by_source: HashMap<u32, Vec<&Connection>> = HashMap::new();
    let mut by_target: HashMap<u32, Vec<&Connection>> = HashMap::new();
    for e in edges.iter() {
        by_source.entry(e.source).or_default().push(e);
        by_target.entry(e.destination).or_default().push(e);
    }
    for &id in affected {
        let block = &mut chart.nodes[locate(id)?];
        let mut outgoing = by_source.remove(&id).unwrap_or_default();
        outgoing.sort_by_key(|e| e.branch);
        let incoming = by_target.remove(&id).unwrap_or_default();
        block.links = [vec![], vec![]];
        for e in outgoing {
            if e.branch as usize != block.links[0].len() {
                return Err(io::Error::other(
                    "Connect Yes before No. Disconnect No before removing Yes.",
                ));
            }
            block.links[0].push([e.destination, e.input]);
            if let Some(connector) = e.id {
                block.links[1].push([connector, 0]);
            }
        }
        for e in incoming {
            if let Some(connector) = e.id {
                block.links[1].push([connector, 1]);
            }
        }
    }
    Ok(())
}
