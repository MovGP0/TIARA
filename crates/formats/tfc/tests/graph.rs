use std::io;

use tiara_flowchart::{Operation as Step, TimeUnit};
use tiara_format_ports::{Export, ExportMapper, Import, ImportMapper};
use tiara_format_tfc::{
    EditMapper, Flowchart, GraphMapper, Node, NodeData, Operation, Point, Shape, Tfc,
};

const fn point(x: i32) -> Point {
    Point { x, y: 30 }
}

fn node(id: u32, kind: u8, data: NodeData) -> Node {
    Node {
        id,
        kind,
        data,
        shapes: vec![Shape::Path {
            kind: 2,
            flag: 1,
            local: vec![point(-100)],
            world: vec![point(10), point(80)],
            style: [31; 54],
            markers: vec![[11; 17]],
            attributes: [12; 19],
        }],
        anchors: [point(3), point(3)],
        flags: [1; 5],
        attributes: [2; 3],
        family: None,
        links: [vec![], vec![]],
        marker: 19,
    }
}

fn chart(version: u32) -> Flowchart {
    let modern = version == 108;
    let mut start = node(
        0,
        8,
        NodeData::Block {
            label: b"origin".to_vec(),
            user_label: vec![0x80, 0x81],
            operation: Operation::Terminal(modern.then(|| (1, b"irq".to_vec()))),
        },
    );
    start.links[0].push([7, 1]);
    let mut delay = node(
        7,
        5,
        NodeData::Block {
            label: b"pause".to_vec(),
            user_label: vec![],
            operation: Operation::Delay {
                duration: 23,
                options: [0; 11],
            },
        },
    );
    delay.shapes.push(Shape::Text {
        caption: b"Delay 23 ms".to_vec(),
        expression: b"wait".to_vec(),
        style: [37; 53],
        attributes: [18; 25],
    });
    // Deliberately omit block-side connector back-references.
    let mut edge = node(
        9,
        10,
        NodeData::Connector {
            fields: [0, 0, 0, 0, 0, 0, 7, 1],
            extension: modern.then_some(1),
        },
    );
    edge.links[1] = vec![[0, 0], [7, 0]];
    Flowchart {
        version,
        counter: 127,
        nodes: vec![start, edge, delay],
    }
}

fn bytes(record: &Flowchart) -> io::Result<Vec<u8>> {
    let mut result = vec![];
    Tfc.export(record, &mut result)?;
    Ok(result)
}

#[test]
fn both_revisions_keep_graph_identity_and_opaque_drawing_bytes() -> io::Result<()> {
    for version in [104, 108] {
        let input = bytes(&chart(version))?;
        let source = Tfc.import(&input)?;
        let graph = GraphMapper.to_model(&source)?;
        let edge = &graph.connections[0];
        assert_eq!(
            (
                edge.id,
                edge.source,
                edge.branch,
                edge.destination,
                edge.input
            ),
            (Some(9), 0, 0, 7, 1)
        );
        assert_eq!(edge.drawing.paths[0], [[10, 30], [80, 30]]);
        assert_eq!(graph.blocks[0].user_label, "€\u{81}");
        assert_eq!(
            graph.blocks[0].operation,
            Step::Start {
                mode: u8::from(version == 108),
                name: if version == 108 { "irq" } else { "" }.into(),
            }
        );
        assert_eq!(bytes(&EditMapper(&source).to_record(&graph)?)?, input);
        assert!(Tfc.import(&input[..input.len() - 1]).is_err());
    }
    Ok(())
}

#[test]
fn user_label_and_delay_edits_update_only_the_supported_fields() -> io::Result<()> {
    let source = chart(108);
    let mut graph = GraphMapper.to_model(&source)?;
    graph.blocks[0].user_label = "prüfung".into();
    graph.blocks[1].set_delay(67).map_err(io::Error::other)?;
    let saved = Tfc.import(&bytes(&EditMapper(&source).to_record(&graph)?)?)?;
    assert_eq!(GraphMapper.to_model(&saved)?, graph);
    let mut expected = source;
    if let NodeData::Block { user_label, .. } = &mut expected.nodes[0].data {
        *user_label = b"pr\xfcfung".to_vec();
    }
    if let NodeData::Block {
        operation: Operation::Delay { duration, .. },
        ..
    } = &mut expected.nodes[2].data
    {
        *duration = 67;
    }
    if let Shape::Text { caption, .. } = &mut expected.nodes[2].shapes[1] {
        *caption = b"Delay 67 ms".to_vec();
    }
    assert_eq!(saved, expected);
    Ok(())
}

#[test]
fn branch_identity_survives_reordered_connectors_and_a_loop() -> io::Result<()> {
    let mut source = chart(108);
    let test = &mut source.nodes[0];
    test.kind = 1;
    test.links[0].push([0, 0]);
    if let NodeData::Block { operation, .. } = &mut test.data {
        *operation = Operation::Expression {
            argument: 2,
            mode: 0,
            modifier: None,
            left: b"a".to_vec(),
            right: Vec::new(),
            flag: 1,
            bit_option: None,
        };
    }
    let mut back = node(
        13,
        10,
        NodeData::Connector {
            fields: [0, 0, 1, 0, 0, 0, 0, 0],
            extension: Some(1),
        },
    );
    back.links[1] = vec![[0, 1], [0, 0]];
    source.nodes.insert(0, back);
    let graph = GraphMapper.to_model(&source)?;
    assert_eq!(graph.connections[0].branch, 1);
    assert_eq!(graph.connections[0].destination, 0);
    assert_eq!(graph.connections[1].branch, 0);
    assert_eq!(graph.connections[1].destination, 7);
    assert_eq!(EditMapper(&source).to_record(&graph)?, source);
    Ok(())
}

#[test]
fn unknown_timing_and_custom_captions_remain_read_only() -> io::Result<()> {
    for (unit, text) in [(1, "Delay 23 us"), (2, "Delay 23 us"), (0, "Slow down")] {
        let mut source = chart(108);
        if let NodeData::Block {
            operation: Operation::Delay { options, .. },
            ..
        } = &mut source.nodes[2].data
        {
            options[1] = unit;
        }
        if let Shape::Text { caption, .. } = &mut source.nodes[2].shapes[1] {
            *caption = text.as_bytes().to_vec();
        }
        let mut graph = GraphMapper.to_model(&source)?;
        let result = graph.blocks[1].set_delay(67);
        let saved = EditMapper(&source).to_record(&graph)?;
        if unit == 1 {
            assert!(result.is_ok());
            assert_eq!(graph.blocks[1].drawing.captions, ["Delay 67 us"]);
            assert_eq!(GraphMapper.to_model(&saved)?, graph);
        } else {
            assert!(result.is_err());
            assert_eq!(saved, source);
        }
    }
    Ok(())
}

#[test]
fn connectors_must_match_one_and_only_one_output() {
    let mut invalid = chart(104);
    invalid.nodes[0].links[0][0][1] = 0;
    assert!(GraphMapper.to_model(&invalid).is_err());
    let mut invalid = chart(104);
    invalid.nodes[1].links[1][1][0] = 8;
    assert!(GraphMapper.to_model(&invalid).is_err());
    let mut invalid = chart(104);
    invalid.nodes.pop();
    assert!(GraphMapper.to_model(&invalid).is_err());
    let mut invalid = chart(104);
    invalid.nodes.remove(1);
    assert!(GraphMapper.to_model(&invalid).is_err());
    let mut invalid = chart(104);
    invalid.nodes.push(invalid.nodes[1].clone());
    assert!(GraphMapper.to_model(&invalid).is_err());
    invalid.nodes[3].id = 87;
    assert!(GraphMapper.to_model(&invalid).is_err());
}

#[test]
fn unrepresentable_changes_cannot_silently_disappear() -> io::Result<()> {
    let source = chart(104);
    let mapper = EditMapper(&source);
    let mut graph = GraphMapper.to_model(&source)?;
    graph.blocks[1].user_label = "λ".into();
    assert!(mapper.to_record(&graph).is_err());
    graph.blocks[1].user_label.clear();
    graph.blocks[1].operation = Step::Delay {
        duration: 1,
        unit: TimeUnit::Milliseconds,
    };
    assert!(mapper.to_record(&graph).is_err(), "stale caption");
    let mut graph = GraphMapper.to_model(&source)?;
    graph.connections[0].input = 3;
    assert!(mapper.to_record(&graph).is_err());
    graph.connections.clear();
    assert!(mapper.to_record(&graph).is_err());
    assert_eq!(source, chart(104));
    Ok(())
}
