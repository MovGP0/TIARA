use tiara_signals::axis::{AxisRange, AxisScale};

use super::*;
use crate::presentation::{AXIS_FONTS_AT, read_axis_caption, read_font};

fn assert_untouched(before: &Archive<'_>, after: &Archive<'_>, edited: &[u32]) {
    assert_eq!(before.header, after.header);
    assert_eq!(before.objects.len(), after.objects.len());
    for (old, new) in before.objects.iter().zip(&after.objects) {
        assert_eq!(old.kind, new.kind);
        if old.kind.id().is_none_or(|id| !edited.contains(&id)) {
            assert_eq!(old.records, new.records);
        } else {
            assert_ne!(old.records, new.records);
        }
    }
}

#[test]
fn rewrites_one_page_axis_and_curve_without_changing_samples_or_opaque_records() -> TestResult {
    let bytes = diagrams::comparison()?;
    let mut before = decode(&bytes)?;
    before.objects.push(Object {
        kind: ObjectKind::Opaque,
        records: vec![Record {
            tag: 0x0408,
            revision: 0x10,
            payload: b"Unchanged data\0\xff",
        }],
    });
    let original = before.chart_pages()?;
    let page = &original[1];
    let diagram = &page.coordinates[0];
    let axis = &diagram.axes[0];
    let curve = &diagram.curves[0];
    let saved = AxisRange::new(0.001, 0.05);
    let current = AxisRange::new(0.002, 0.015);
    let caption_font = ChartFont {
        family: b"Arial Narrow",
        color: 0x0012_3456,
        size_points: 14,
        style_flags: 3,
    };
    let edits = [
        PresentationEdit::PageTitle {
            id: page.id,
            title: b"Scope comparison",
        },
        PresentationEdit::Axis {
            id: axis.id,
            edit: AxisEdit {
                caption: Some("Zeit 𝑡 ("),
                unit_suffix: Some(b"ms)"),
                mode: Some(AxisMode::Logarithmic),
                current_range: Some(current),
                saved_range: Some(saved),
                divisions: Some(4),
                number_format: Some(2),
                divide_by_factor: Some(0.0),
                precision: Some(5),
                caption_font: Some(caption_font),
                ..AxisEdit::default()
            },
        },
        PresentationEdit::CurvePen {
            id: curve.id,
            edit: PenEdit {
                color: Some(0x0002_0468),
                style: Some(2),
                width: Some(4),
            },
        },
    ];
    let bytes = encode_edited(&before, &edits)?;
    let after = decode(&bytes)?;
    let edited = after.chart_pages()?;
    assert_untouched(&before, &after, &[page.id, axis.id, curve.id]);
    assert_eq!(original[0], edited[0]);
    assert_eq!(edited[1].title, b"Scope comparison");
    let diagram = &edited[1].coordinates[0];
    let changed = &diagram.axes[0];
    assert_eq!(changed.id, axis.id);
    assert_eq!(changed.orientation, axis.orientation);
    assert_eq!(changed.caption, ArchiveText::Unicode("Zeit 𝑡 (".into()));
    assert_eq!(changed.unit_suffix, b"ms)");
    assert_eq!(changed.current_range, current);
    assert_eq!(changed.saved_range, saved);
    assert_eq!(changed.scale, AxisScale::Logarithmic);
    assert_eq!(
        changed.formatting,
        ChartAxisFormatting {
            divisions: 4,
            number_format: 2,
            divide_by_factor: 0.0,
            precision: 5,
            caption_font,
            number_font: axis.formatting.number_font,
        }
    );
    let changed_curve = &diagram.curves[0];
    assert_eq!(changed_curve.source, curve.source);
    assert_eq!(
        [changed_curve.x_axis, changed_curve.y_axis],
        [curve.x_axis, curve.y_axis]
    );
    assert_eq!(
        changed_curve.pen,
        ChartPen {
            color: 0x0002_0468,
            style: 2,
            width: 4
        }
    );
    Ok(())
}

#[test]
fn ac_amplitude_modes_round_trip_in_display_units_without_touching_samples() -> TestResult {
    let mut bytes = diagrams::sweep(&[CurveView::Amplitude, CurveView::Phase])?;
    for (mode, range) in [
        (AxisMode::Linear, AxisRange::new(0.0, 1.0)),
        (AxisMode::Logarithmic, AxisRange::new(0.01, 1.0)),
        (AxisMode::Decibels, AxisRange::new(-40.0, 0.0)),
    ] {
        let before = decode(&bytes)?;
        let pages = before.chart_pages()?;
        let id = pages[0].coordinates[0].curves[0].y_axis;
        let edit = AxisEdit {
            mode: Some(mode),
            current_range: Some(range),
            saved_range: Some(range),
            ..AxisEdit::default()
        };
        let saved = encode_edited(&before, &[PresentationEdit::Axis { id, edit }])?;
        let after = decode(&saved)?;
        assert_untouched(&before, &after, &[id]);
        let edited = after.chart_pages()?;
        let axis = &edited[0].coordinates[0].axes[1];
        assert_eq!(axis.mode(), mode);
        assert_eq!(axis.current_range, range);
        assert_eq!(axis.saved_range, range);
        if mode == AxisMode::Decibels {
            assert_eq!(axis.scale, AxisScale::Linear);
            assert!(axis.decibels);
        }
        bytes = saved;
    }
    Ok(())
}

#[test]
fn decibel_mode_cannot_be_applied_to_frequency_phase_or_transient_axes() -> TestResult {
    let edit = AxisEdit {
        mode: Some(AxisMode::Decibels),
        ..AxisEdit::default()
    };
    for bytes in [
        diagrams::sweep(&[CurveView::Phase])?,
        diagrams::transient()?,
    ] {
        let before = decode(&bytes)?;
        let pages = before.chart_pages()?;
        let curve = &pages[0].coordinates[0].curves[0];
        for id in [curve.x_axis, curve.y_axis] {
            assert!(encode_edited(&before, &[PresentationEdit::Axis { id, edit }]).is_err());
        }
    }
    Ok(())
}

#[test]
fn upgrades_only_the_legacy_caption_field_to_utf16() -> TestResult {
    let bytes = diagrams::transient()?;
    let mut archive = decode(&bytes)?;
    let object = archive
        .objects
        .iter_mut()
        .find(|object| object.records[0].tag == AXIS)
        .ok_or("Missing fixture axis")?;
    let id = object.kind.id().ok_or("Missing fixture axis ID")?;
    let record = object.records[0];
    let mut at = AXIS_FONTS_AT;
    read_font(record, &mut at)?;
    read_font(record, &mut at)?;
    let caption_at = at + 32;
    at = caption_at;
    read_axis_caption(record, &mut at)?;
    let suffix_at = at;
    obss::read_string_bytes(record.payload, &mut at)?;
    let mut legacy = record.payload[..caption_at].to_vec();
    legacy.extend(b"\x06Temps\0");
    legacy.extend_from_slice(&record.payload[suffix_at..=at]);
    object.records[0] = Record {
        tag: AXIS,
        revision: 0x10,
        payload: &legacy,
    };
    assert_eq!(
        archive.chart_pages()?[0].coordinates[0].axes[0].caption,
        ArchiveText::Legacy(b"Temps")
    );
    let edited = encode_edited(
        &archive,
        &[PresentationEdit::Axis {
            id,
            edit: AxisEdit {
                caption: Some("Δt ("),
                mode: Some(AxisMode::Linear),
                ..AxisEdit::default()
            },
        }],
    )?;
    let reopened = decode(&edited)?;
    let pages = reopened.chart_pages()?;
    let axis = &pages[0].coordinates[0].axes[0];
    assert_eq!(axis.caption, ArchiveText::Unicode("Δt (".into()));
    assert_eq!(axis.unit_suffix, b"s)");
    let changed = reopened
        .objects
        .iter()
        .find(|object| object.kind.id() == Some(id))
        .ok_or("Missing upgraded axis")?
        .records[0];
    assert_eq!(changed.revision, 0x11);
    assert_eq!(changed.payload[12], 0);
    assert_eq!(&changed.payload[..caption_at], &legacy[..caption_at]);
    assert_eq!(
        &changed.payload[caption_at + 12..],
        &record.payload[suffix_at..=at]
    );
    Ok(())
}

#[test]
fn digital_pen_edit_updates_only_the_selected_pen_word() -> TestResult {
    let bytes = diagrams::digital()?;
    let archive = decode(&bytes)?;
    let pages = archive.chart_pages()?;
    let curve = &pages[0].coordinates[0].curves[0];
    let edited = encode_edited(
        &archive,
        &[PresentationEdit::CurvePen {
            id: curve.id,
            edit: PenEdit {
                width: Some(3),
                ..PenEdit::default()
            },
        }],
    )?;
    let reopened = decode(&edited)?;
    let find_curve = |objects: &[Object<'_>]| {
        objects
            .iter()
            .position(|object| object.kind.id() == Some(curve.id))
            .ok_or("Missing digital curve")
    };
    let index = find_curve(&archive.objects)?;
    let old = archive.objects[index].records[0].payload;
    let new = reopened.objects[index].records[0].payload;
    assert_eq!(&old[..20], &new[..20]);
    assert_eq!(&new[20..24], &3_u32.to_le_bytes());
    assert_eq!(&old[24..], &new[24..]);
    Ok(())
}

#[test]
fn rejects_unknown_invalid_or_duplicate_edits_and_preserves_noop_archives() -> TestResult {
    let bytes = diagrams::transient()?;
    let archive = decode(&bytes)?;
    let pages = archive.chart_pages()?;
    let page = &pages[0];
    let id = page.id;
    let axis = &page.coordinates[0].axes[0];
    let rename = PresentationEdit::PageTitle {
        id,
        title: b"New chart",
    };
    assert!(encode_edited(&archive, &[rename, rename]).is_err());
    assert!(
        encode_edited(
            &archive,
            &[PresentationEdit::PageTitle {
                id: 0xffff,
                title: b"Missing"
            }]
        )
        .is_err()
    );
    assert!(
        encode_edited(
            &archive,
            &[PresentationEdit::PageTitle {
                id: axis.id,
                title: b"Wrong type"
            }]
        )
        .is_err()
    );
    assert!(
        encode_edited(
            &archive,
            &[PresentationEdit::PageTitle {
                id,
                title: &[b'x'; 255]
            }]
        )
        .is_err()
    );
    assert!(
        encode_edited(
            &archive,
            &[PresentationEdit::PageTitle {
                id,
                title: b"Embedded\0NUL"
            }]
        )
        .is_err()
    );
    for edit in [
        AxisEdit {
            mode: Some(AxisMode::Logarithmic),
            ..AxisEdit::default()
        },
        AxisEdit {
            number_format: Some(3),
            ..AxisEdit::default()
        },
    ] {
        assert!(encode_edited(&archive, &[PresentationEdit::Axis { id: axis.id, edit }]).is_err());
    }
    assert_eq!(
        encode_edited(
            &archive,
            &[PresentationEdit::PageTitle {
                id,
                title: page.title
            }]
        )?,
        bytes
    );
    assert_eq!(encode_edited(&archive, &[])?, bytes);
    Ok(())
}

#[test]
fn visibility_round_trip_keeps_every_non_page_record_and_other_pages() -> TestResult {
    let bytes = diagrams::comparison()?;
    let before = decode(&bytes)?;
    let pages = before.chart_pages()?;
    let page = &pages[0];
    let id = page.id;
    let mut view = page.view.clone();
    view.show_grid = false;
    view.hidden.insert(page.coordinates[0].curves[0].id);
    let set = |view| encode_edited(&before, &[PresentationEdit::PageView { id, view }]);
    let changed = set(&view)?;
    let after = decode(&changed)?;
    assert_untouched(&before, &after, &[id]);
    assert_eq!(after.chart_pages()?[0].view, view);
    assert_eq!(after.chart_pages()?[1], pages[1]);
    let restored = encode_edited(
        &after,
        &[PresentationEdit::PageView {
            id,
            view: &page.view,
        }],
    )?;
    assert_eq!(restored, bytes);
    view.hidden.insert(pages[1].coordinates[0].curves[0].id);
    assert!(encode_edited(&before, &[PresentationEdit::PageView { id, view: &view }]).is_err());
    Ok(())
}

#[test]
fn page_revisions_preserve_resize_layout_and_opaque_suffix() -> TestResult {
    for (revision, flags) in [(0x10, &[7][..]), (0x20, &[7, 9]), (0x30, &[7, 9, 1, 2])] {
        let mut bytes = vec![0; 4];
        bytes.extend([2, b'X', 0]);
        bytes.extend([0; 32]);
        let at = bytes.len();
        bytes.extend(flags);
        bytes.extend([88, 99]);
        let record = Record {
            tag: PAGE,
            revision,
            payload: &bytes,
        };
        let original = crate::presentation::read_page(0, record)?.view;
        assert_eq!(original, PageView::default());
        assert_eq!(original.rewrite(record)?, (revision, bytes.clone()));
        let mut view = original;
        view.show_axes = false;
        let (rev, hidden) = view.rewrite(record)?;
        assert_eq!(rev, revision);
        assert!(hidden.starts_with(&bytes));
        let hidden = Record {
            payload: &hidden,
            ..record
        };
        assert_eq!(crate::presentation::read_page(0, hidden)?.view, view);
        view.adjust[0] = false;
        let (rev, adjusted) = view.rewrite(hidden)?;
        assert_eq!(rev, 0x30);
        assert_eq!(
            &adjusted[at..at + 6],
            &[
                7,
                if revision == 0x10 { 0 } else { 9 },
                0,
                if revision == 0x30 { 2 } else { 1 },
                88,
                99
            ]
        );
        let edited = Record {
            revision: rev,
            payload: &adjusted,
            ..record
        };
        assert_eq!(crate::presentation::read_page(0, edited)?.view, view);
        let mut broken = adjusted;
        broken[at + 7..at + 11].fill(255);
        assert!(
            crate::presentation::read_page(
                0,
                Record {
                    revision: rev,
                    payload: &broken,
                    ..record
                }
            )
            .is_err()
        );
    }
    Ok(())
}
