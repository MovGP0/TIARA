use super::*;

fn overlays(grids: Vec<[usize; 2]>) -> io::Result<Vec<u8>> {
    let source_bytes = diagrams::sweep(&[CurveView::Amplitude])?;
    let archive = decode(&source_bytes)?;
    let pages = archive.chart_pages()?;
    let source = &pages[0].coordinates[0].curves[0].source;
    let group = NewChartCoordinates {
        mode: CoordinateMode::Continuous,
        axes: vec![FREQUENCY, GAIN, FREQUENCY, PHASE],
        curves: vec![
            curve(source, CurveView::Amplitude),
            NewChartCurve {
                axes: [2, 3],
                ..curve(source, CurveView::Phase)
            },
        ],
        grids,
    };
    let other = NewChartCoordinates {
        grids: vec![[0, 1]],
        ..group.clone()
    };
    let page = NewChartPage {
        title: b"Two overlays",
        coordinates: vec![group, other],
        adjust_x: false,
        adjust_y: false,
    };
    encode_charts(&[provider(archive, source.provider_id)?], &[page])
}

fn pair(curve: &ChartCurve<'_>) -> [u32; 2] {
    [curve.x_axis, curve.y_axis]
}

#[test]
fn grid_binding_replaces_only_the_axis_words_and_preserves_extension_bytes() -> TestResult {
    let bytes = overlays(vec![[0, 1]])?;
    let mut before = decode(&bytes)?;
    let pages = before.chart_pages()?;
    let group = &pages[0].coordinates[0];
    let axes = pair(&group.curves[1]);
    let grid = before
        .objects
        .iter_mut()
        .find(|object| {
            matches!(object.kind,
                ObjectKind::Grid { coordinates, .. } if coordinates == group.id
            )
        })
        .ok_or("overlay grid")?;
    let mut payload = grid.records[0].payload.to_vec();
    payload.extend(b"\x00\x1b\xff\x00\x02");
    grid.records[0].payload = &payload;
    grid.records[0].revision = 0x11;
    before.objects.push(Object {
        kind: ObjectKind::Opaque,
        records: vec![Record {
            tag: 0x0450,
            revision: 0x20,
            payload: b"opaque",
        }],
    });
    assert!(encode_grid(&before, group.id, 1, axes).is_err());
    let edited = encode_grid(&before, group.id, 0, axes)?;
    let reopened = decode(&edited)?;
    assert_eq!(reopened.chart_pages()?, pages);
    assert_eq!(reopened.objects.len(), before.objects.len());
    let mut changed = 0;
    for (old, new) in before.objects.iter().zip(&reopened.objects) {
        if let ObjectKind::Grid {
            id, coordinates, ..
        } = old.kind
            && coordinates == group.id
        {
            changed += 1;
            assert_eq!(
                new.kind,
                ObjectKind::Grid {
                    id,
                    coordinates,
                    axes
                }
            );
            assert_eq!(new.records[0].revision, old.records[0].revision);
            assert_eq!(&new.records[0].payload[..8], &payload[..8]);
            assert_eq!(&new.records[0].payload[16..], &payload[16..]);
        } else {
            assert_eq!(old, new);
        }
    }
    assert_eq!(changed, 1);
    assert_eq!(encode_grid(&reopened, group.id, 0, axes)?, edited);
    assert_eq!(
        encode_grid(&reopened, group.id, 0, pair(&group.curves[0]))?,
        encode(&before)?
    );
    Ok(())
}

#[test]
fn grid_can_be_appended_without_reusing_an_opaque_identifier() -> TestResult {
    let bytes = overlays(vec![])?;
    let mut before = decode(&bytes)?;
    let pages = before.chart_pages()?;
    let group = &pages[0].coordinates[0];
    let axes = pair(&group.curves[0]);
    let reserved = before
        .objects
        .iter()
        .filter_map(|entry| entry.kind.id())
        .max()
        .ok_or("id")?
        + 1;
    let tag = reserved.to_le_bytes();
    before.objects.push(Object {
        kind: ObjectKind::Opaque,
        records: vec![Record {
            tag: 0x0450,
            revision: 0x12,
            payload: &tag,
        }],
    });
    assert!(encode_grid(&before, group.id, 1, axes).is_err());
    let encoded = encode_grid(&before, group.id, 0, axes)?;
    let after = decode(&encoded)?;
    let (added, original) = after.objects.split_last().ok_or("new grid")?;
    assert_eq!(original, before.objects);
    assert_eq!(after.chart_pages()?, pages);
    assert_eq!(added.records[0].revision, 0x10);
    assert_eq!(added.records[0].payload.len(), 16);
    assert!(
        matches!(added.kind, ObjectKind::Grid { id, coordinates, axes: bound }
        if coordinates == group.id && id != reserved && bound == axes)
    );
    Ok(())
}

#[test]
fn grid_slot_can_repeat_an_overlay_binding_and_restore_it_without_disturbing_its_peers()
-> TestResult {
    let ac = diagrams::sweep(&[CurveView::Amplitude])?;
    let archive = decode(&ac)?;
    let source = &archive.chart_pages()?[0].coordinates[0].curves[0].source;
    let bindings = [[0, 1], [0, 2], [0, 3], [0, 4]];
    let page = NewChartPage {
        title: b"Shared frequency",
        coordinates: vec![NewChartCoordinates {
            mode: CoordinateMode::Continuous,
            axes: vec![FREQUENCY, GAIN, GAIN, GAIN, GAIN],
            curves: bindings
                .into_iter()
                .map(|axes| NewChartCurve {
                    axes,
                    ..curve(source, CurveView::Amplitude)
                })
                .collect(),
            grids: bindings.to_vec(),
        }],
        adjust_x: false,
        adjust_y: false,
    };
    let bytes = encode_charts(&[provider(archive, source.provider_id)?], &[page])?;
    let mut before = decode(&bytes)?;
    let pages = before.chart_pages()?;
    let group = &pages[0].coordinates[0];
    let axes = pair(&group.curves[0]);
    let mut slots = before
        .objects
        .iter()
        .enumerate()
        .filter_map(|(index, entry)| {
            matches!(entry.kind, ObjectKind::Grid { .. }).then_some(index)
        });
    let target = slots.nth(2).ok_or("third grid")?;
    let mut payload = before.objects[target].records[0].payload.to_vec();
    payload.extend(b"only this grid");
    before.objects[target].records[0].payload = &payload;
    before.objects[target].records[0].revision = 0x11;
    let edited = encode_grid(&before, group.id, 2, axes)?;
    let after = decode(&edited)?;
    assert_eq!(after.chart_pages()?, pages);
    assert_eq!(after.objects.len(), before.objects.len());
    for (index, (old, new)) in before.objects.iter().zip(&after.objects).enumerate() {
        if index == target {
            assert!(matches!(new.kind, ObjectKind::Grid { axes: bound, .. } if bound == axes));
            assert_eq!(new.records[0].revision, 0x11);
            assert_eq!(&new.records[0].payload[..8], &payload[..8]);
            assert_eq!(&new.records[0].payload[16..], b"only this grid");
        } else {
            assert_eq!(old, new);
        }
    }
    assert_eq!(
        encode_grid(&after, group.id, 2, pair(&group.curves[2]))?,
        encode(&before)?
    );
    assert!(encode_grid(&after, group.id, 4, axes).is_err());
    Ok(())
}

#[test]
fn grid_change_cannot_convert_an_overlay_into_a_stack() -> TestResult {
    let bytes = overlays(vec![[0, 1], [0, 1]])?;
    let archive = decode(&bytes)?;
    let pages = archive.chart_pages()?;
    let group = &pages[0].coordinates[0];
    assert!(encode_grid(&archive, group.id, 1, pair(&group.curves[1])).is_err());
    Ok(())
}

#[test]
fn grid_rejects_reversed_mixed_unrelated_and_ambiguous_pairs() -> TestResult {
    let bytes = overlays(vec![[0, 1]])?;
    let mut archive = decode(&bytes)?;
    let pages = archive.chart_pages()?;
    let group = &pages[0].coordinates[0];
    let [x, y] = pair(&group.curves[0]);
    let other = &pages[0].coordinates[1].curves[0];
    for axes in [
        [y, x],
        [x, x],
        [x, u32::MAX],
        [x, other.y_axis],
        pair(other),
        [x, group.curves[1].y_axis],
        [group.curves[1].x_axis, y],
    ] {
        assert!(encode_grid(&archive, group.id, 0, axes).is_err());
    }
    assert!(encode_grid(&archive, u32::MAX, 0, [x, y]).is_err());
    let grid = archive
        .objects
        .iter_mut()
        .find(|object| {
            matches!(object.kind,
                ObjectKind::Grid { coordinates, .. } if coordinates == group.id
            )
        })
        .ok_or("grid")?;
    grid.records[0].payload = b"bad";
    assert!(encode_grid(&archive, group.id, 0, [x, y]).is_err());

    for bytes in [overlays(vec![[0, 1], [2, 3]])?, diagrams::digital()?] {
        let archive = decode(&bytes)?;
        let pages = archive.chart_pages()?;
        let group = &pages[0].coordinates[0];
        assert!(encode_grid(&archive, group.id, 0, pair(&group.curves[0])).is_err());
    }
    Ok(())
}
