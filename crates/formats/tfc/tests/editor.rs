use std::io;

use tiara_flowchart::{Graph, Operation as Step, TimeUnit};
use tiara_format_ports::{Export, Import, ImportMapper};
use tiara_format_tfc::{
    BlockSpec, Change, Flowchart, GraphMapper, NodeData, Operation, Shape, Tfc, block_spec, center,
    edit, new_chart,
};

fn reopen(chart: &Flowchart) -> io::Result<Graph> {
    let mut bytes = Vec::new();
    Tfc.export(chart, &mut bytes)?;
    let parsed = Tfc.import(&bytes)?;
    assert_eq!(parsed, *chart);
    GraphMapper.to_model(&parsed)
}

const fn connect(source: u32, branch: u32, destination: u32) -> Change {
    Change::Connect {
        source,
        branch,
        destination,
    }
}

#[test]
fn the_starter_sheet_is_a_complete_timed_program() -> io::Result<()> {
    let source = new_chart();
    let graph = reopen(&source)?;
    assert_eq!(
        graph.blocks.iter().map(center).collect::<Vec<_>>(),
        [[160, 60], [160, 180], [160, 300]]
    );
    assert_eq!(
        graph.blocks[1].operation,
        Step::Delay {
            duration: 10,
            unit: TimeUnit::Milliseconds
        }
    );
    assert_eq!(graph.blocks[1].drawing.captions, ["Delay 10 ms"]);
    assert_eq!(
        graph
            .connections
            .iter()
            .map(|c| (c.source, c.destination))
            .collect::<Vec<_>>(),
        [(0, 1), (1, 2)]
    );
    assert_eq!(
        graph.connections[0].drawing.paths[0],
        [[160, 100], [160, 140]]
    );
    assert_eq!(
        graph.connections[1].drawing.paths[0],
        [[160, 220], [160, 260]]
    );
    assert_eq!(edit(&source, &connect(1, 0, 2))?, source);
    Ok(())
}

#[test]
fn adding_a_decision_preserves_yes_and_no_through_rewire_and_delete() -> io::Result<()> {
    let test = BlockSpec::TestBit {
        variable: "flag".into(),
        bit: 5,
    };
    let mut chart = edit(
        &new_chart(),
        &Change::Add {
            x: 460,
            y: 180,
            block: test.clone(),
        },
    )?;
    assert_eq!(chart.nodes[5].id, 5);
    assert!(edit(&chart, &connect(5, 1, 2)).is_err());
    for command in [connect(1, 0, 5), connect(5, 0, 1), connect(5, 1, 2)] {
        chart = edit(&chart, &command)?;
    }
    let graph = reopen(&chart)?;
    assert_eq!(block_spec(&graph.blocks[3]), Some(test));
    let branches = graph
        .connections
        .iter()
        .filter(|e| e.source == 5)
        .map(|e| (e.branch, e.destination, e.drawing.paths[0][0]))
        .collect::<Vec<_>>();
    assert_eq!(branches, [(0, 1, [550, 180]), (1, 2, [460, 220])]);
    assert!(
        edit(
            &chart,
            &Change::Disconnect {
                source: 5,
                branch: 0
            }
        )
        .is_err()
    );
    assert!(edit(&chart, &Change::Delete { id: 1 }).is_err());
    chart = edit(
        &chart,
        &Change::Disconnect {
            source: 5,
            branch: 1,
        },
    )?;
    chart = edit(&chart, &Change::Delete { id: 5 })?;
    let graph = reopen(&chart)?;
    assert_eq!(graph.connections.len(), 1);
    assert_eq!(graph.blocks.len(), 3);
    assert_eq!(chart.nodes[1].links, [vec![], vec![[3, 1]]]);
    chart = edit(&chart, &connect(1, 0, 2))?;
    assert_eq!(reopen(&chart)?.connections.len(), 2);
    Ok(())
}

#[test]
fn movement_reattaches_both_wires_and_keeps_native_details() -> io::Result<()> {
    let mut original = new_chart();
    original.nodes[1].attributes = [6, 71, 55];
    if let Shape::Path { style, markers, .. } = &mut original.nodes[3].shapes[0] {
        *style = [21; 54];
        markers.push([31; 17]);
    }
    let moved = edit(
        &original,
        &Change::Move {
            id: 1,
            x: 390,
            y: 200,
        },
    )?;
    let graph = reopen(&moved)?;
    assert_eq!(center(&graph.blocks[1]), [390, 200]);
    assert_eq!(moved.nodes[1].attributes, [6, 71, 55]);
    assert_eq!(moved.nodes[0], original.nodes[0]);
    assert_eq!(moved.nodes[2], original.nodes[2]);
    assert!(
        matches!(&moved.nodes[3].shapes[0],Shape::Path{style,markers,..}
        if *style==[21;54] && *markers==[[31;17]])
    );
    assert!(
        moved.nodes[3].shapes[1..]
            .iter()
            .all(|s| matches!(s,Shape::Path{markers,..} if markers.is_empty()))
    );
    for (edge, (start, end)) in graph
        .connections
        .iter()
        .zip([([160, 100], [390, 160]), ([390, 240], [160, 260])])
    {
        let paths = &edge.drawing.paths;
        assert_eq!(paths[0][0], start);
        assert_eq!(paths[paths.len() - 3][1], end);
        assert_eq!(paths[paths.len() - 2][0], end);
        assert_eq!(paths[paths.len() - 1][0], end);
        for p in &paths[..paths.len() - 2] {
            assert!(p[0][0] == p[1][0] || p[0][1] == p[1][1]);
        }
    }
    Ok(())
}

#[test]
fn straightening_an_imported_connector_preserves_internal_markers() -> io::Result<()> {
    let mut bent = edit(
        &new_chart(),
        &Change::Move {
            id: 1,
            x: 390,
            y: 200,
        },
    )?;
    if let Shape::Path { markers, .. } = &mut bent.nodes[3].shapes[1] {
        markers.push([47; 17]);
    }
    let straight = edit(
        &bent,
        &Change::Move {
            id: 1,
            x: 160,
            y: 180,
        },
    )?;
    let graph = reopen(&straight)?;
    let segments = &graph.connections[0].drawing.paths;
    assert_eq!(segments.len(), 5);
    assert_eq!(segments[0][0], [160, 100]);
    assert_eq!(segments[2][1], [160, 140]);
    assert_eq!(segments[0][1], segments[1][0]);
    assert_eq!(segments[1][1], segments[2][0]);
    assert!(matches!(&straight.nodes[3].shapes[1], Shape::Path{markers,..} if *markers==[[47;17]]));
    Ok(())
}

#[test]
fn separating_touching_pins_materializes_their_links_as_wires() -> io::Result<()> {
    let mut chart = new_chart();
    chart.nodes.truncate(3);
    chart.nodes[0].links = [vec![[1, 0]], vec![[1, 1]]];
    chart.nodes[1].links = [vec![[2, 0], [0, 0]], vec![[2, 0], [0, 0]]];
    chart.nodes[2].links = [vec![[1, 0]], vec![[1, 0]]];
    assert!(reopen(&chart)?.connections.iter().all(|e| e.id.is_none()));
    let updated = edit(
        &chart,
        &Change::Move {
            id: 1,
            x: 360,
            y: 160,
        },
    )?;
    let graph = reopen(&updated)?;
    assert_eq!(graph.connections.len(), 2);
    assert!(
        graph
            .connections
            .iter()
            .all(|e| e.id.is_some() && e.drawing.paths.len() >= 3)
    );
    assert_eq!(updated.nodes[0].links[0], [[1, 0]]);
    assert_eq!(updated.nodes[1].links[0], [[2, 0]]);
    Ok(())
}

#[test]
fn supported_block_operations_survive_round_trip() -> io::Result<()> {
    for spec in [
        BlockSpec::Start,
        BlockSpec::Stop,
        BlockSpec::Assign {
            variable: "ticks".into(),
            value: 245,
        },
        BlockSpec::TestBit {
            variable: "ticks".into(),
            bit: 7,
        },
        BlockSpec::Delay {
            duration: 20,
            micros: true,
        },
        BlockSpec::Read {
            variable: "value".into(),
            port: "PORTA".into(),
            mask: 31,
        },
        BlockSpec::Write {
            port: "PORTB".into(),
            value: 190,
            mask: 225,
        },
        BlockSpec::Code {
            lines: vec!["; µs".into(), "NOP".into()],
        },
    ] {
        let source = new_chart();
        let added = edit(
            &source,
            &Change::Add {
                x: 720,
                y: -180,
                block: spec.clone(),
            },
        )?;
        let graph = reopen(&added)?;
        assert_eq!(center(&graph.blocks[3]), [720, -180]);
        assert_eq!(block_spec(&graph.blocks[3]), Some(spec.clone()));
        assert_eq!(edit(&added, &Change::Update { id: 5, block: spec })?, added);
    }
    Ok(())
}

#[test]
fn code_and_labels_preserve_settings_and_delay_text_follows_units() -> io::Result<()> {
    let mut chart = edit(
        &new_chart(),
        &Change::Add {
            x: 350,
            y: 60,
            block: BlockSpec::Code { lines: vec![] },
        },
    )?;
    if let NodeData::Block {
        operation: Operation::Code { options, .. },
        ..
    } = &mut chart.nodes[5].data
    {
        *options = [43; 15];
    }
    let code = BlockSpec::Code {
        lines: vec!["MOVLW 01H".into(), String::new(), "NOP".into()],
    };
    let delay = BlockSpec::Delay {
        duration: 90,
        micros: true,
    };
    for command in [
        Change::Label {
            id: 5,
            text: "réglage".into(),
        },
        Change::Update {
            id: 5,
            block: code.clone(),
        },
        Change::Update {
            id: 1,
            block: delay.clone(),
        },
    ] {
        chart = edit(&chart, &command)?;
    }
    let graph = reopen(&chart)?;
    assert_eq!(graph.blocks[3].user_label, "réglage");
    assert_eq!(block_spec(&graph.blocks[3]), Some(code));
    assert_eq!(block_spec(&graph.blocks[1]), Some(delay));
    assert_eq!(graph.blocks[1].drawing.captions, ["Delay 90 us"]);
    assert!(
        matches!(&chart.nodes[5].data,NodeData::Block{operation:Operation::Code{options,..},..} if *options==[43;15])
    );
    Ok(())
}

#[test]
fn failed_changes_are_transactional_and_never_renumber_outputs() {
    let source = new_chart();
    for change in [
        Change::Update {
            id: 1,
            block: BlockSpec::Stop,
        },
        Change::Move {
            id: 1,
            x: i32::MAX,
            y: i32::MIN,
        },
        Change::Label {
            id: 1,
            text: "数".into(),
        },
        Change::Label {
            id: 1,
            text: "line\nbreak".into(),
        },
        Change::Delete { id: 3 },
        Change::Disconnect {
            source: 0,
            branch: 1,
        },
        connect(0, 0, 99),
        connect(1, 1, 2),
        connect(1, 0, 0),
        connect(2, 0, 1),
        Change::Add {
            x: 300,
            y: 0,
            block: BlockSpec::TestBit {
                variable: "x".into(),
                bit: 8,
            },
        },
        Change::Add {
            x: 300,
            y: 0,
            block: BlockSpec::Assign {
                variable: "2x".into(),
                value: 1,
            },
        },
        Change::Add {
            x: 300,
            y: 0,
            block: BlockSpec::Code {
                lines: vec!["a\nb".into()],
            },
        },
    ] {
        assert!(edit(&source, &change).is_err(), "{change:?}");
    }
    assert_eq!(source, new_chart());
}

#[test]
fn legacy_charts_keep_their_revision_and_refuse_code_macros() -> io::Result<()> {
    let mut source = Flowchart {
        version: 104,
        counter: 0,
        nodes: vec![],
    };
    for (y, block) in [(0, BlockSpec::Start), (160, BlockSpec::Stop)] {
        source = edit(&source, &Change::Add { x: 100, y, block })?;
    }
    source = edit(&source, &connect(0, 0, 1))?;
    assert_eq!(source.version, 104);
    assert_eq!(reopen(&source)?.connections.len(), 1);
    let code = Change::Add {
        x: 300,
        y: 0,
        block: BlockSpec::Code { lines: vec![] },
    };
    assert!(edit(&source, &code).is_err_and(|e| e.to_string().contains("110")));
    Ok(())
}

fn adder() -> io::Result<(Flowchart, [BlockSpec; 6])> {
    let mut chart = Flowchart {
        version: 106,
        counter: 0,
        nodes: vec![],
    };
    let instructions = [
        BlockSpec::Start,
        BlockSpec::Read {
            variable: "low".into(),
            port: "PORTA".into(),
            mask: 255,
        },
        BlockSpec::Read {
            variable: "high".into(),
            port: "PORTB".into(),
            mask: 255,
        },
        BlockSpec::Copy {
            variable: "sum".into(),
            source: "low".into(),
        },
        BlockSpec::Add {
            variable: "sum".into(),
            source: "high".into(),
        },
        BlockSpec::WriteVariable {
            variable: "sum".into(),
            port: "PORTC".into(),
            mask: 255,
        },
    ];
    for (row, block) in (0..).zip(&instructions) {
        chart = edit(
            &chart,
            &Change::Add {
                x: 200,
                y: 90 + row * 120,
                block: block.clone(),
            },
        )?;
    }
    for (source, target) in (0..).zip([1, 2, 3, 4, 5, 1]) {
        chart = edit(&chart, &connect(source, 0, target))?;
    }
    Ok((chart, instructions))
}

#[test]
fn revision_106_read_add_write_loop_keeps_operand_modes() -> io::Result<()> {
    let (mut chart, instructions) = adder()?;
    let graph = reopen(&chart)?;
    assert_eq!(
        graph
            .blocks
            .iter()
            .filter_map(block_spec)
            .collect::<Vec<_>>(),
        instructions
    );
    assert_eq!(
        (graph.connections[5].destination, graph.connections[5].input),
        (1, 1)
    );
    assert!(matches!(
        &graph.blocks[3].operation,
        Step::Expression {
            argument: 0,
            mode: 0,
            modifier: Some(1),
            flag: 0,
            ..
        }
    ));
    assert!(matches!(
        &graph.blocks[4].operation,
        Step::Expression {
            argument: 1,
            mode: 0,
            modifier: Some(1),
            flag: 0,
            ..
        }
    ));
    assert!(
        matches!(&graph.blocks[5].operation,Step::Port{output:true,mode:0,mask:255,right,..} if right=="sum")
    );
    let changes = [
        BlockSpec::Copy {
            variable: "sum".into(),
            source: "high".into(),
        },
        BlockSpec::Add {
            variable: "sum".into(),
            source: "low".into(),
        },
        BlockSpec::WriteVariable {
            variable: "low".into(),
            port: "PORTC".into(),
            mask: 15,
        },
    ];
    for (id, block) in (3..).zip(&changes) {
        chart = edit(
            &chart,
            &Change::Update {
                id,
                block: block.clone(),
            },
        )?;
    }
    let edited = reopen(&chart)?;
    assert_eq!(
        edited.blocks[3..]
            .iter()
            .filter_map(block_spec)
            .collect::<Vec<_>>(),
        changes
    );
    assert_eq!(edited.blocks[4].drawing.captions, ["sum = sum + low"]);
    Ok(())
}

#[test]
fn a_moved_contact_with_a_shared_branch_keeps_both_inputs() -> io::Result<()> {
    let mut chart = new_chart();
    chart.nodes.remove(3);
    chart.nodes[0].links[1][0] = [6, 1];
    chart.nodes[1].links[0].push([0, 0]);
    chart.nodes[1].links[1][1] = [6, 1];
    let mut source = chart.nodes[0].clone();
    source.id = 5;
    source.links = [vec![[1, 1]], vec![[6, 0]]];
    let mut edge = chart.nodes[3].clone();
    edge.id = 6;
    edge.data = NodeData::Connector {
        fields: [0, 0, 0, 5, 5, 0, 0, 0],
        extension: Some(1),
    };
    edge.links[1] = vec![[5, 0], [0, 0]];
    chart.nodes.extend([source, edge]);
    let graph = reopen(&chart)?;
    let updated = edit(
        &chart,
        &Change::Move {
            id: 1,
            x: 540,
            y: 200,
        },
    )?;
    let after = reopen(&updated)?;
    let endpoints = |g: &Graph| {
        g.connections
            .iter()
            .map(|e| (e.source, e.destination, e.input))
            .collect::<Vec<_>>()
    };
    assert_eq!(endpoints(&graph), endpoints(&after));
    assert!(after.connections.iter().all(|e| e.id.is_some()));
    Ok(())
}
