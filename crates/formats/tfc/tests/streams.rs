use std::io;

use tiara_flowchart::Operation as Step;
use tiara_format_ports::{Export, ExportMapper, Import, ImportMapper};
use tiara_format_tfc::{
    EditMapper, Flowchart, GraphMapper, Node, NodeData, Operation, Point, Settings, Tfc, TfcStreams,
};

fn block(id: u32, kind: u8, operation: Operation, peers: &[[u32; 2]]) -> Node {
    Node {
        id,
        kind,
        shapes: Vec::new(),
        anchors: [Point { x: 0, y: 0 }, Point { x: 0, y: 0 }],
        flags: [0; 5],
        attributes: [0; 3],
        family: Some(2),
        links: [peers.iter().map(|p| [p[0], 0]).collect(), peers.to_vec()],
        marker: 0,
        data: NodeData::Block {
            label: format!("n{id}").into_bytes(),
            user_label: vec![],
            operation,
        },
    }
}

fn direct() -> Flowchart {
    Flowchart {
        version: 110,
        counter: 9,
        nodes: vec![
            block(0, 8, Operation::Terminal(Some((0, vec![]))), &[[3, 1]]),
            block(
                3,
                11,
                Operation::Interrupt {
                    options: [5; 16],
                    name: b"timer".to_vec(),
                    parameter: 1,
                    settings: Settings::Device {
                        tag: 6,
                        data: vec![0x31; 12],
                    },
                },
                &[[6, 1], [0, 0]],
            ),
            block(
                6,
                12,
                Operation::Code {
                    options: [9; 15],
                    lines: vec![b"NOP".to_vec(), vec![], vec![0x80]],
                },
                &[[7, 0], [3, 0]],
            ),
            block(7, 9, Operation::Terminal(Some((0, vec![]))), &[[6, 0]]),
        ],
    }
}

#[test]
fn direct_pin_pairs_emit_one_edge_per_output_and_retain_code() -> io::Result<()> {
    let source = direct();
    let mut bytes = vec![];
    Tfc.export(&source, &mut bytes)?;
    let parsed = Tfc.import(&bytes)?;
    assert_eq!(parsed, source);
    let graph = GraphMapper.to_model(&parsed)?;
    let edges: Vec<_> = graph
        .connections
        .iter()
        .map(|c| (c.id, c.source, c.destination))
        .collect();
    assert_eq!(edges, [(None, 0, 3), (None, 3, 6), (None, 6, 7)]);
    assert_eq!(
        graph.blocks[2].operation,
        Step::Code {
            lines: vec!["NOP".into(), String::new(), "€".into()]
        }
    );
    assert_eq!(EditMapper(&parsed).to_record(&graph)?, source);
    Ok(())
}

#[test]
fn a_payload_has_explicit_bounds_and_single_chart_import_remains_strict() -> io::Result<()> {
    let charts = [direct(), direct()];
    let mut container = vec![42, 43];
    TfcStreams.export(&charts, &mut container)?;
    let end = container.len();
    container.extend([44, 45]);
    let data = &container[2..end];
    assert!(Tfc.import(data).is_err());
    assert!(TfcStreams.import(&container[2..]).is_err());
    assert!(TfcStreams.import(&data[..data.len() - 1]).is_err());
    assert!(TfcStreams.import(&[]).is_err());
    let saved = TfcStreams.import(data)?;
    assert_eq!(saved, charts);
    let mut out = container[..2].to_vec();
    TfcStreams.export(&saved, &mut out)?;
    out.extend(&container[end..]);
    assert_eq!(out, container);
    Ok(())
}

#[test]
fn an_unknown_device_layout_never_writes_a_partial_payload() {
    let mut bad = direct();
    bad.nodes[1].family = Some(1); // Tag 6 has 92 bytes here, not 12.
    let mut out = vec![13];
    assert!(
        TfcStreams
            .export(&[direct(), bad.clone()], &mut out)
            .is_err()
    );
    bad.nodes[1].family = Some(99);
    assert!(Tfc.export(&bad, &mut out).is_err());
    bad.version = 109;
    assert!(Tfc.export(&bad, &mut out).is_err());
    assert_eq!(out, [13]);
}

#[test]
fn direct_pin_pairs_must_be_reciprocal() {
    let mut invalid = direct();
    invalid.nodes[1].links[0][1][0] = 7;
    invalid.nodes[1].links[1][1][0] = 7;
    assert!(GraphMapper.to_model(&invalid).is_err());
    let mut invalid = direct();
    invalid.nodes[2].links[1].clear();
    assert!(GraphMapper.to_model(&invalid).is_err());
    let mut invalid = direct();
    invalid.nodes[0].links[1][0][1] = 0;
    assert!(GraphMapper.to_model(&invalid).is_err());
}

#[test]
fn revision_106_has_extended_connectors_but_short_terminals() -> io::Result<()> {
    let mut start = block(0, 8, Operation::Terminal(None), &[]);
    start.family = None;
    start.links = [vec![[1, 0]], vec![[2, 0]]];
    let mut stop = block(1, 9, Operation::Terminal(None), &[]);
    stop.family = None;
    stop.links[1].push([2, 1]);
    let mut edge = start.clone();
    edge.kind = 10;
    edge.id = 2;
    edge.links = [vec![], vec![[0, 0], [1, 0]]];
    edge.data = NodeData::Connector {
        fields: [0, 0, 0, 0, 0, 0, 1, 0],
        extension: Some(15),
    };
    let mut source = Flowchart {
        version: 106,
        counter: 3,
        nodes: vec![start, stop, edge],
    };
    let mut bytes = vec![];
    Tfc.export(&source, &mut bytes)?;
    let parsed = Tfc.import(&bytes)?;
    assert_eq!(parsed, source);
    assert_eq!(GraphMapper.to_model(&parsed)?.connections[0].id, Some(2));
    source.version = 104;
    assert!(Tfc.export(&source, &mut vec![]).is_err());
    source.version = 108;
    assert!(Tfc.export(&source, &mut vec![]).is_err());
    Ok(())
}

#[test]
fn a_wire_can_join_two_touching_blocks_at_their_shared_pin() -> io::Result<()> {
    let mut source = direct();
    // The branch ends physically at the output of block 0, which already
    // touches block 3. Its logical target is the second input of block 3.
    source.nodes[0].links[1][0] = [11, 1];
    source.nodes[1].links[1][1] = [11, 1];
    let mut from = block(9, 8, Operation::Terminal(Some((0, vec![]))), &[]);
    from.links = [vec![[3, 1]], vec![[11, 0]]];
    let mut wire = from.clone();
    wire.id = 11;
    wire.kind = 10;
    wire.links = [vec![], vec![[9, 0], [0, 0]]];
    wire.data = NodeData::Connector {
        fields: [0, 0, 0, 70, 9, 0, 0, 0],
        extension: Some(1),
    };
    source.nodes.extend([from, wire]);
    let graph = GraphMapper.to_model(&source)?;
    assert_eq!(graph.connections.len(), 4);
    let joined = &graph.connections[0];
    assert_eq!(
        (joined.id, joined.source, joined.destination, joined.input),
        (Some(11), 9, 3, 1)
    );
    assert_eq!(EditMapper(&source).to_record(&graph)?, source);
    source.nodes[4].links[0][0] = [7, 1];
    assert!(GraphMapper.to_model(&source).is_err());
    Ok(())
}
