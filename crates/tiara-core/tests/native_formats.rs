use std::io;

use tiara_format_3dv::{Body, Content, Object, Property, Section, ThreeDv, Value, View};
use tiara_format_ports::{Export, Import};
use tiara_format_tfc::{Flowchart, Node, NodeData, Operation, Point, Shape, Tfc};
use tiara_format_tpc::{Field, Layout, Tpc, Value as Entry};

fn roundtrip<T: std::fmt::Debug + PartialEq>(
    codec: &(impl Import<T, Error = io::Error> + Export<T, Error = io::Error>),
    model: &T,
) -> io::Result<()> {
    let mut bytes = Vec::new();
    codec.export(model, &mut bytes)?;
    assert_eq!(model, &codec.import(&bytes)?);
    for end in 0..bytes.len() {
        assert!(
            codec.import(&bytes[..end]).is_err(),
            "accepted truncated input at {end}"
        );
    }
    Ok(())
}

#[test]
fn nested_view_properties_and_unknowns() -> io::Result<()> {
    let mut view = View {
        metadata: vec![b"Comments:test".to_vec()],
        sections: vec![
            Section {
                name: b"[Wires]".to_vec(),
                content: Content::Objects(vec![Object {
                    class: b"TWire".to_vec(),
                    identifier: b"W1".to_vec(),
                    model: vec![],
                    body: Body::Nested {
                        omitted: true,
                        sections: vec![Section {
                            name: b"[Main]".to_vec(),
                            content: Content::Properties(vec![
                                Property {
                                    name: b"X".to_vec(),
                                    value: Value::Double([3., -5., 5.]),
                                },
                                Property {
                                    name: b"Name".to_vec(),
                                    value: Value::Text(vec![255]),
                                },
                                Property {
                                    name: vec![],
                                    value: Value::Unknown {
                                        kind: b"new".to_vec(),
                                        data: vec![1, 2],
                                    },
                                },
                            ]),
                        }],
                    },
                }]),
            },
            Section {
                name: b"[Future]".to_vec(),
                content: Content::Raw(vec![1, 2, 3]),
            },
        ],
    };
    roundtrip(&ThreeDv, &view)?;
    view.sections[0].name = b"[Main]".to_vec();
    assert!(ThreeDv.export(&view, &mut Vec::new()).is_err());
    Ok(())
}

#[test]
fn flowchart_text_and_versioned_terminal() -> io::Result<()> {
    let mut chart = Flowchart {
        version: 108,
        counter: 1,
        nodes: vec![Node {
            kind: 8,
            id: 0,
            attributes: [0; 3],
            family: None,
            flags: [0; 5],
            anchors: [Point { x: -1, y: 0 }, Point { x: 3, y: 9 }],
            shapes: vec![Shape::Text {
                style: [0; 53],
                caption: b"start".to_vec(),
                expression: vec![],
                attributes: [0; 25],
            }],
            links: [vec![[1, 2]], vec![]],
            marker: 0,
            data: NodeData::Block {
                label: b"label1".to_vec(),
                user_label: vec![],
                operation: Operation::Terminal(Some((1, b"isr".to_vec()))),
            },
        }],
    };
    roundtrip(&Tfc, &chart)?;
    chart.version = 104;
    assert!(Tfc.export(&chart, &mut Vec::new()).is_err());
    Ok(())
}

#[test]
fn tagged_board_validates_nesting_and_lengths() -> io::Result<()> {
    let mut layout = Layout {
        document_name: b"example".to_vec(),
        fields: vec![
            Field {
                tag: 15_013,
                value: Entry::Text(vec![0xff]),
            },
            Field {
                tag: 5000,
                value: Entry::Rows(vec![vec![Field {
                    tag: 77,
                    value: Entry::Raw(vec![1, 2]),
                }]]),
            },
            Field {
                tag: 20_043,
                value: Entry::Number(1.),
            },
        ],
    };
    roundtrip(&Tpc, &layout)?;
    layout.fields[1].tag = 500;
    assert!(Tpc.export(&layout, &mut Vec::new()).is_err());
    layout.fields[1].tag = 5000;
    layout.document_name = vec![0; 256];
    assert!(Tpc.export(&layout, &mut Vec::new()).is_err());
    Ok(())
}

fn check<T>(
    codec: &(impl Import<T, Error = io::Error> + Export<T, Error = io::Error>),
    bytes: &[u8],
) -> io::Result<()> {
    let item = codec.import(bytes)?;
    let mut result = Vec::new();
    codec.export(&item, &mut result)?;
    if result != bytes {
        return Err(io::Error::other("File changed on round trip"));
    }
    Ok(())
}

#[test]
fn independent_native_records_round_trip_byte_for_byte() -> io::Result<()> {
    // TPC uses a counted name, a text field (15013) and a numeric trailer (20043).
    let mut board = b"\x04Demo\xa5\x3a\x03PCB\x4b\x4e\x08".to_vec();
    board.extend(1.25_f64.to_le_bytes());
    assert_eq!(Tpc.import(&board)?.document_name, b"Demo");
    check(&Tpc, &board)?;

    // Version 1, one metadata string and an opaque extension section.
    let view = b"\x01\0\0\0\x01\0\0\0\x04\0\0\0Demo\
                 \x01\0\0\0\x06\0\0\0[Test]\x03\0\0\0XYZ";
    assert_eq!(
        ThreeDv.import(view)?.sections[0].content,
        Content::Raw(b"XYZ".to_vec())
    );
    check(&ThreeDv, view)?;

    // A v104 terminal has no additional interrupt data after its labels.
    let mut chart = Vec::new();
    for word in [104_u32, 1, 1] {
        chart.extend(word.to_le_bytes());
    }
    chart.push(8);
    for word in [0_u32, 5, 6, 8, 9, 8] {
        chart.extend(word.to_le_bytes());
    }
    chart.extend([0; 5 + 4 + 3 + 8 + 1]); // flags, id, attributes, links, marker
    chart.extend(b"\x04\0\0\0Init\0\0\0\0");
    assert!(matches!(
        Tfc.import(&chart)?.nodes[0].data,
        NodeData::Block {
            operation: Operation::Terminal(None),
            ..
        }
    ));
    check(&Tfc, &chart)
}

#[test]
fn wizard_uses_outline_extents_and_preserves_project_data() -> io::Result<()> {
    use tiara_core::pcb_component_wizard::{
        BoardDimensions,
        tpc::{Dimensions, ProjectIndex, Template},
    };
    use tiara_format_ports::{ExportMapper, ImportMapper};
    use tiara_format_tpc as tag;
    let scalar = |tag, value| Field {
        tag,
        value: Entry::Number(value),
    };
    let vertices = [(10., -5.), (50., -5.), (50., 15.), (10., 15.)]
        .into_iter()
        .map(|(x, y)| vec![scalar(tag::X, x), scalar(tag::Y, y)])
        .collect();
    let mut layout = Layout {
        document_name: vec![0xff],
        fields: vec![
            Field {
                tag: 15_013,
                value: Entry::Text(vec![]),
            },
            Field {
                tag: tag::OUTLINES,
                value: Entry::Rows(vec![vec![
                    scalar(tag::LEFT, 10.),
                    scalar(tag::RIGHT, 50.),
                    scalar(tag::TOP, -5.),
                    scalar(tag::BOTTOM, 15.),
                    Field {
                        tag: tag::VERTICES,
                        value: Entry::Rows(vertices),
                    },
                ]]),
            },
            scalar(20_043, 1.),
        ],
    };
    let index = ProjectIndex {
        path: std::path::Path::new("demo.tpc"),
        modified: std::time::UNIX_EPOCH,
    };
    let mut project = index.to_model(&layout)?;
    assert_eq!(Template(&layout).to_record(&project)?, layout);
    project.stored_document_name = "edited".into();
    let mut data = Vec::new();
    Template(&layout).export(&project, &mut data)?;
    assert_eq!(index.import(&data)?, project);
    assert_eq!(
        Dimensions.import(&data)?,
        BoardDimensions {
            width: 40.,
            height: 20.
        }
    );
    let target = BoardDimensions {
        width: 100.,
        height: 25.,
    };
    let resized = Template(&layout).to_record(&target)?;
    assert_eq!(Dimensions.to_model(&resized)?, target);
    assert_eq!(
        Template(&resized).to_record(&BoardDimensions {
            width: 40.,
            height: 20.
        })?,
        layout
    );
    layout.fields.push(layout.fields[1].clone());
    assert!(Template(&layout).to_record(&target).is_err());
    Ok(())
}
