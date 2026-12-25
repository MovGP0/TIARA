use super::*;

// Independent byte sequences assembled from field offsets, without using
// TIARA's writer. The line has more capacity than actual vertices.
fn bytes(hex: &str) -> Vec<u8> {
    hex.split_ascii_whitespace()
        .map(|word| u8::from_str_radix(word, 16).unwrap_or_else(|_| panic!("Bad fixture byte")))
        .collect()
}

fn line() -> Vec<u8> {
    bytes(
        "04 00 00 00 03 00 00 00
    0a 00 00 00 14 00 00 00 ff ff ff ff 2c 01 00 00 ff ff ff 7f 00 00 00 80
    a5 56 34 12 00 07 00 00 00 03 00 01 00 02
    00 00 00 00 00 00 e0 3f 00 00 00 00 00 00 f4 bf
    00 00 00 00 00 00 f0 3f 00 00 00 00 00 00 00 40
    00 00 00 00 00 00 00 80 00 00 00 00 00 00 08 40
    01 00 00 00 ff ff ff ff",
    )
}

fn circle() -> Vec<u8> {
    bytes(
        "00 00 00 00 00 00 f0 3f 00 00 00 00 00 00 00 40
    00 00 00 00 00 00 08 40 00 00 00 00 00 00 e0 3f
    ff ff ff ff 34 12 00 00 00 00 00 80 06 00 00 00
    01 00 00 00 ff ff ff ff
    03 02 01 00 04 00 00 00 02 00 00 00",
    )
}

#[test]
fn restores_integer_pixels_and_separate_diagram_coordinates() -> TestResult {
    let mut line = line();
    assert_eq!(line.len(), 102);
    line.extend([0x99, 0x88]);
    let circle = circle();
    assert_eq!(circle.len(), 68);
    let input = file(
        3,
        &[
            (LINE, &line),
            (PAGE, &1u32.to_le_bytes()),
            (CIRCLE, &circle),
        ],
    );
    let archive = decode(&input)?;
    let figures = archive.chart_figures()?;
    let [first, second] = figures.as_slice() else {
        panic!("Expected two drawings")
    };
    assert_eq!(first.object_index, 0);
    assert_eq!(second.object_index, 2);
    assert_eq!(first.extension, [0x99, 0x88]);
    assert_eq!(first.page, Some(1));
    assert_eq!(first.drawing.curve, None);
    assert_eq!(
        first.drawing.pen,
        ChartPen {
            color: 0x0012_3456,
            style: 7,
            width: 0x0001_0003
        }
    );
    assert_eq!(
        first.drawing.geometry,
        ChartGeometry::Line {
            capacity: 4,
            pixels: vec![[10, 20], [-1, 300], [i32::MAX, i32::MIN]],
            flags: 0xa5,
            position_flag: 2,
            positions: vec![[0.5, -1.25], [1., 2.], [-0., 3.]]
        }
    );
    assert_eq!(
        second.drawing.geometry,
        ChartGeometry::Circle {
            corners: [[1., 2.], [3., 0.5]],
            pixels: [[-1, 0x1234], [i32::MIN, 6]]
        }
    );
    assert_eq!(
        second.drawing.pen,
        ChartPen {
            color: 0x0001_0203,
            style: 4,
            width: 2
        }
    );
    assert_eq!(encode(&archive)?, input);
    Ok(())
}

#[test]
fn rejects_partial_figures_bad_counts_and_wrong_owner_types() -> TestResult {
    let invalid_figure = |tag, payload: &[u8]| -> io::Result<bool> {
        let input = file(2, &[(PAGE, &1u32.to_le_bytes()), (tag, payload)]);
        Ok(decode(&input)?.chart_figures().is_err())
    };
    for (tag, payload) in [(LINE, line()), (CIRCLE, circle())] {
        for end in 0..payload.len() {
            assert!(invalid_figure(tag, &payload[..end])?);
        }
    }
    for (at, value) in [(0, 2u32), (4, u32::MAX), (0, u32::MAX), (94, 2), (98, 1)] {
        let mut bad = line();
        bad[at..at + 4].copy_from_slice(&value.to_le_bytes());
        assert!(invalid_figure(LINE, &bad)?);
    }
    for (tag, mut bad, at) in [(CIRCLE, circle(), 16), (LINE, line(), 46)] {
        bad[at..at + 8].copy_from_slice(&f64::NAN.to_le_bytes());
        assert!(invalid_figure(tag, &bad)?);
    }
    Ok(())
}

#[test]
fn edit_keeps_extensions_order_and_exact_geometry_bytes() -> TestResult {
    let mut line = line();
    line.extend([0x99, 0x88]);
    let input = file(
        3,
        &[
            (PAGE, &1u32.to_le_bytes()),
            (LINE, &line),
            (CIRCLE, &circle()),
        ],
    );
    let archive = decode(&input)?;
    let figures = archive.chart_figures()?;
    let replace = |i: usize| FigureEdit::Replace {
        object_index: figures[i].object_index,
        drawing: &figures[i].drawing,
    };
    assert_eq!(
        encode_figures(&archive, 1, &[replace(0), replace(1)])?,
        input
    );
    assert!(encode_figures(&archive, 1, &[replace(0), replace(0)]).is_err());
    let mut changed = figures[0].drawing.clone();
    changed.pen.width = 23;
    let rewritten = encode_figures(
        &archive,
        1,
        &[FigureEdit::Replace {
            object_index: 1,
            drawing: &changed,
        }],
    )?;
    line[41..45].copy_from_slice(&23u32.to_le_bytes());
    assert_eq!(
        rewritten,
        file(
            3,
            &[
                (PAGE, &1u32.to_le_bytes()),
                (LINE, &line),
                (CIRCLE, &circle())
            ]
        )
    );
    let removed = encode_figures(
        &archive,
        1,
        &[FigureEdit::Delete { object_index: 1 }, replace(1)],
    )?;
    assert_eq!(
        removed,
        file(2, &[(PAGE, &1u32.to_le_bytes()), (CIRCLE, &circle())])
    );
    Ok(())
}

#[test]
fn adds_and_removes_curve_bound_drawings_without_rewriting_source_data() -> TestResult {
    let input = diagrams::comparison()?;
    let archive = decode(&input)?;
    let pages = archive.chart_pages()?;
    let page = pages[1].id;
    let mut drawing = ChartDrawing {
        geometry: ChartGeometry::Line {
            capacity: 50,
            pixels: vec![[1, 2], [3, 4]],
            flags: 0,
            position_flag: 0,
            positions: vec![],
        },
        pen: ChartPen {
            color: 0x1234,
            style: 1,
            width: 3,
        },
        curve: None,
    };
    let mut linked = ChartDrawing {
        geometry: ChartGeometry::Circle {
            corners: [[1., -2.], [3., 4.]],
            pixels: [[5, 6], [7, 8]],
        },
        curve: Some(pages[1].coordinates[0].curves[0].id),
        pen: ChartPen {
            color: 0xff,
            style: 0,
            width: 1,
        },
    };
    let inserted = encode_figures(
        &archive,
        page,
        &[FigureEdit::Insert(&drawing), FigureEdit::Insert(&linked)],
    )?;
    let edited = decode(&inserted)?;
    let figs = edited.chart_figures()?;
    assert_eq!(figs[0].drawing, drawing);
    assert_eq!(figs[1].drawing, linked);
    assert_eq!(edited.chart_pages()?, pages);
    assert_eq!(
        edited.objects[figs[0].object_index].records[0]
            .payload
            .len(),
        46
    );
    let remove = [
        FigureEdit::Delete {
            object_index: figs[0].object_index,
        },
        FigureEdit::Delete {
            object_index: figs[1].object_index,
        },
    ];
    assert!(encode_figures(&edited, pages[0].id, &remove).is_err());
    assert_eq!(encode_figures(&edited, page, &remove)?, input);
    for id in [
        pages[0].coordinates[0].curves[0].id,
        pages[1].coordinates[0].axes[0].id,
        u32::MAX,
    ] {
        linked.curve = Some(id);
        assert!(encode_figures(&archive, page, &[FigureEdit::Insert(&linked)]).is_err());
    }
    if let ChartGeometry::Line { position_flag, .. } = &mut drawing.geometry {
        *position_flag = 1;
    }
    assert!(encode_figures(&archive, page, &[FigureEdit::Insert(&drawing)]).is_err());
    Ok(())
}

#[test]
fn unknown_figure_revisions_remain_opaque_and_null_owners_survive() -> TestResult {
    let mut payload = circle();
    payload[48..52].fill(255);
    let mut input = file(2, &[(CIRCLE, &payload), (LINE, &[4, 3])]);
    let offset = input.len() - 8 - 10;
    input[offset + 2..offset + 4].copy_from_slice(&0x11u16.to_le_bytes());
    let archive = decode(&input)?;
    assert_eq!(archive.objects[1].kind, ObjectKind::Opaque);
    let figures = archive.chart_figures()?;
    assert_eq!(figures.len(), 1);
    assert_eq!(figures[0].page, None);
    assert_eq!(encode(&archive)?, input);
    Ok(())
}

#[test]
fn replacing_native_figures_preserves_their_original_records() -> TestResult {
    let bytes = diagrams::transient()?;
    let mut chart = decode(&bytes)?;
    let page = &chart.chart_pages()?[0];
    let curve = page.coordinates[0].curves[0].id;
    let mut polyline = line();
    polyline[94..98].copy_from_slice(&page.id.to_le_bytes());
    let mut ring = circle();
    ring[48..52].copy_from_slice(&page.id.to_le_bytes());
    ring[52..56].copy_from_slice(&curve.to_le_bytes());
    for (tag, payload) in [(LINE, &polyline), (CIRCLE, &ring)] {
        chart.objects.push(Object {
            kind: ObjectKind::Figure,
            records: vec![Record {
                tag,
                revision: 0x10,
                payload,
            }],
        });
    }
    let input = encode(&chart)?;
    let archive = decode(&input)?;
    let figures = archive.chart_figures()?;
    let line = figures
        .iter()
        .find(|f| matches!(&f.drawing.geometry,ChartGeometry::Line{pixels,..} if pixels.len()==3))
        .ok_or("Expected a three-point line")?;
    let circle = figures
        .iter()
        .find(|f| matches!(f.drawing.geometry, ChartGeometry::Circle { .. }))
        .ok_or("Expected a circle")?;
    assert_ne!(line.drawing.pen, circle.drawing.pen);
    assert!(figures.iter().any(|f| f.drawing.curve.is_some()));
    for figure in figures {
        let page = figure.page.ok_or("Expected an explicit figure page")?;
        let edit = FigureEdit::Replace {
            object_index: figure.object_index,
            drawing: &figure.drawing,
        };
        assert_eq!(encode_figures(&archive, page, &[edit])?, input);
    }
    Ok(())
}
