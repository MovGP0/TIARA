use std::io;

use tiara_flowchart::{Operation as Step, TimeUnit};
use tiara_format_ports::{Export, ExportMapper, Import, ImportMapper};
use tiara_format_tfc::{
    BlockSpec, Change, EditMapper, Flowchart, GraphMapper, NodeData, Operation, Shape, Tfc, edit,
    new_chart,
};

#[path = "fixtures/timing.rs"]
mod timing;

fn bytes(chart: &Flowchart) -> io::Result<Vec<u8>> {
    let mut buffer = vec![];
    Tfc.export(chart, &mut buffer)?;
    Ok(buffer)
}

// Independent field-level encoding of a one-node graph. Include a surrogate
// pair so counting bytes or Unicode scalar values cannot pass as UTF-16.
fn one_output() -> Vec<u8> {
    fn number(out: &mut Vec<u8>, value: u32) {
        out.extend(value.to_le_bytes());
    }
    fn text(out: &mut Vec<u8>, units: u32, value: &str) {
        number(out, units);
        out.extend(value.encode_utf16().flat_map(u16::to_le_bytes));
    }
    let mut out = vec![];
    for value in [111, 12, 1] {
        number(&mut out, value);
    }
    out.push(7); // Output block.
    number(&mut out, 1);
    out.push(3); // Text shape.
    out.extend([0x4e; 53]);
    text(&mut out, 4, "信号🚦");
    text(&mut out, 1, "Ω");
    out.extend([0xc3; 25]);
    for value in [10, 25, 30, 40, 7] {
        number(&mut out, value);
    }
    out.extend([11; 5]);
    number(&mut out, 11);
    out.extend([30; 3]);
    for value in [1, 0, 0] {
        // Family, then the two pin counts.
        number(&mut out, value);
    }
    out.push(0x7f);
    text(&mut out, 5, "out11");
    text(&mut out, 3, "μ→ω");
    number(&mut out, 9);
    out.push(1);
    text(&mut out, 5, "PORTB");
    text(&mut out, 1, "字");
    number(&mut out, 15);
    out
}

#[test]
fn utf16_lengths_count_code_units_and_keep_inactive_operands_and_drawing_styles() -> io::Result<()>
{
    let original = one_output();
    let chart = Tfc.import(&original)?;
    let graph = GraphMapper.to_model(&chart)?;
    let pin = &graph.blocks[0];
    assert_eq!(pin.user_label, "μ→ω");
    assert_eq!(pin.drawing.captions, ["信号🚦"]);
    assert!(
        matches!(&pin.operation,Step::Port{output:true, left,right,mask:15,argument:9,..} if left=="PORTB" && right=="字")
    );
    assert_eq!(bytes(&chart)?, original);
    let update = edit(
        &chart,
        &Change::Update {
            id: 11,
            block: BlockSpec::Write {
                port: "PORTA".into(),
                value: 7,
                mask: 31,
            },
        },
    )?;
    let reopened = Tfc.import(&bytes(&update)?)?;
    assert_eq!(update, reopened);
    assert!(
        matches!(&reopened.nodes[0].shapes[0],Shape::Text{expression,attributes,style,..} if expression=="Ω".as_bytes() && attributes==&[0xc3;25] && style==&[0x4e;53])
    );
    assert!(
        matches!(&reopened.nodes[0].data,NodeData::Block{operation:Operation::Port{argument:7,mask:31,right,..},..} if right=="字".as_bytes())
    );
    Ok(())
}

#[test]
fn direct_pin_timing_chain_survives_duration_and_label_changes() -> io::Result<()> {
    let source = timing::chart();
    let mut graph = GraphMapper.to_model(&source)?;
    assert_eq!(graph.connections.len(), 2);
    assert!(graph.connections.iter().all(|c| c.id.is_none()));
    graph.blocks[1].set_delay(87).map_err(io::Error::other)?;
    graph.blocks[1].user_label = "启动 🚀".into();
    let edited = EditMapper(&source).to_record(&graph)?;
    let reopened = Tfc.import(&bytes(&edited)?)?;
    assert_eq!(graph, GraphMapper.to_model(&reopened)?);
    let renamed = edit(
        &reopened,
        &Change::Label {
            id: 1,
            text: "Пауза ⏱".into(),
        },
    )?;
    let timed = edit(
        &renamed,
        &Change::Update {
            id: 1,
            block: BlockSpec::Delay {
                duration: 148,
                micros: true,
            },
        },
    )?;
    let final_graph = GraphMapper.to_model(&Tfc.import(&bytes(&timed)?)?)?;
    assert_eq!(final_graph.blocks[1].user_label, "Пауза ⏱");
    assert_eq!(final_graph.blocks[1].drawing.captions, ["Delay 148 us"]);
    assert_eq!(
        final_graph.blocks[1].operation,
        Step::Delay {
            duration: 148,
            unit: TimeUnit::Microseconds
        }
    );
    assert_eq!(graph.connections, final_graph.connections);
    assert!(
        edit(
            &source,
            &Change::Move {
                id: 1,
                x: 130,
                y: 60
            }
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn unsupported_shapes_operations_families_encodings_and_truncations_are_rejected() -> io::Result<()>
{
    let input = one_output();
    for end in 0..input.len() {
        assert!(Tfc.import(&input[..end]).is_err(), "truncated at {end}");
    }
    for (offset, byte) in [
        (0, 112),
        (12, 6),
        (12, 10),
        (12, 11),
        (12, 12),
        (17, 1),
        (17, 255),
    ] {
        let mut bad = input.clone();
        bad[offset] = byte;
        assert!(Tfc.import(&bad).is_err());
    }
    let mut bad = input.clone();
    bad[71..75].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(Tfc.import(&bad).is_err());
    bad.clone_from(&input);
    bad[75..77].copy_from_slice(&0xdc00_u16.to_le_bytes());
    assert!(Tfc.import(&bad).is_err());
    let mut bad = Tfc.import(&input)?;
    bad.nodes[0].family = Some(2);
    assert!(bytes(&bad).is_err());
    assert!(GraphMapper.to_model(&bad).is_err());
    bad.nodes[0].family = Some(1);
    if let NodeData::Block { user_label, .. } = &mut bad.nodes[0].data {
        user_label.push(0xff);
    }
    assert!(bytes(&bad).is_err());
    assert!(GraphMapper.to_model(&bad).is_err());
    let mut unverified = new_chart();
    unverified.version = 111;
    let mut output = Vec::new();
    assert!(Tfc.export(&unverified, &mut output).is_err());
    assert!(output.is_empty());
    Ok(())
}
