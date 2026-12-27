//! Rebind analog curves without regenerating the source archive.

use std::collections::{BTreeMap, BTreeSet};
use std::io;

use super::encoding::OwnedRecord;
use super::presentation::curve_offsets;
use super::presentation_edit::{AxisMode, FrequencySweeps, rewrite_axis};
use super::{
    AXIS, Archive, AxisEdit, ChartCoordinates, ChartCurve, CoordinateMode, CurveSourceKind, GRID,
    Object, ObjectKind, Record, decode, encode, invalid, read_object_kind, validate_links,
};

/// One grid in display order. Curve IDs are original object IDs, not signal IDs.
pub struct ChartRow<'a> {
    pub curves: Vec<u32>,
    pub x: AxisEdit<'a>,
    pub y: AxisEdit<'a>,
}

struct Changes {
    axes: Vec<OwnedRecord>,
    grids: Vec<OwnedRecord>,
    curves: BTreeMap<u32, OwnedRecord>,
}

fn copy_axis(record: Record<'_>, id: u32, edit: AxisEdit<'_>) -> io::Result<OwnedRecord> {
    let (revision, mut payload) = rewrite_axis(record, id, edit)?;
    payload[..4].copy_from_slice(&id.to_le_bytes());
    Ok(OwnedRecord {
        tag: AXIS,
        revision,
        payload,
    })
}

fn grid_record(original: Option<Record<'_>>, words: [u32; 4]) -> OwnedRecord {
    let mut grid = original.map_or_else(
        || OwnedRecord {
            tag: GRID,
            revision: 0x10,
            payload: vec![0; 16],
        },
        |record| OwnedRecord {
            tag: GRID,
            revision: record.revision,
            payload: record.payload.to_vec(),
        },
    );
    for (word, value) in grid.payload.as_chunks_mut::<4>().0.iter_mut().zip(words) {
        word.copy_from_slice(&value.to_le_bytes());
    }
    grid
}

fn rebind_curve(record: Record<'_>, [x, y]: [u32; 2]) -> io::Result<OwnedRecord> {
    let mut payload = record.payload.to_vec();
    let (_, at) = curve_offsets(record.tag);
    let axes = payload
        .get_mut(at..at + 8)
        .ok_or_else(|| invalid("Missing TDR curve axes."))?;
    axes[..4].copy_from_slice(&x.to_le_bytes());
    axes[4..].copy_from_slice(&y.to_le_bytes());
    Ok(OwnedRecord {
        tag: record.tag,
        revision: record.revision,
        payload,
    })
}

fn take_row(
    row: &ChartRow<'_>,
    pending: &mut BTreeMap<u32, &ChartCurve<'_>>,
    scales: &BTreeMap<u32, bool>,
    sweeps: &FrequencySweeps,
) -> io::Result<[u32; 2]> {
    let first = row
        .curves
        .first()
        .and_then(|id| pending.get(id))
        .ok_or_else(|| invalid("Missing, repeated or unrelated curve in TDR row."))?;
    let (x, y) = (first.x_axis, first.y_axis);
    let x_db = row
        .x
        .mode
        .map_or(scales[&x], |mode| mode == AxisMode::Decibels);
    let y_db = row
        .y
        .mode
        .map_or(scales[&y], |mode| mode == AxisMode::Decibels);
    let mut conversion = false;
    let mut amplitudes = true;
    for curve in &row.curves {
        let source = pending
            .remove(curve)
            .ok_or_else(|| invalid("Repeated or unrelated curve in TDR row."))?;
        if scales[&source.x_axis] != x_db {
            return Err(invalid("Cannot change decibel mode on a TDR X axis."));
        }
        conversion |= scales[&source.y_axis] != y_db;
        amplitudes &= sweeps.amplitude(source);
    }
    if conversion && (!amplitudes || row.y.mode.is_none()) {
        return Err(invalid(
            "Changing decibel mode requires AC amplitude curves and an explicit target mode.",
        ));
    }
    Ok([x, y])
}

fn opaque_id(object: &Object<'_>) -> Option<u32> {
    // Unknown registered classes may also own an ID in the first word.
    if object.kind != ObjectKind::Opaque {
        return None;
    }
    Some(u32::from_le_bytes(
        *object.records.first()?.payload.first_chunk()?,
    ))
}

fn plan(
    archive: &Archive<'_>,
    group: &ChartCoordinates<'_>,
    rows: &[ChartRow<'_>],
) -> io::Result<Changes> {
    let mut records = BTreeMap::new();
    let mut grids = Vec::new();
    let mut used = BTreeSet::new();
    for object in &archive.objects {
        let Some(id) = object.kind.id() else {
            if let Some(id) = opaque_id(object) {
                used.insert(id);
            }
            continue;
        };
        let record = *object
            .records
            .first()
            .ok_or_else(|| invalid("Missing TDR object record."))?;
        records.insert(id, record);
        if matches!(object.kind, ObjectKind::Grid { coordinates, .. } if coordinates == group.id) {
            grids.push(id);
        }
    }
    let mut next = records.keys().next_back().copied().unwrap_or_default();
    let mut allocate = |candidate: Option<u32>| -> io::Result<u32> {
        if let Some(id) = candidate.filter(|id| used.insert(*id)) {
            return Ok(id);
        }
        loop {
            next = next
                .checked_add(1)
                .ok_or_else(|| invalid("TDR object IDs exhausted."))?;
            if used.insert(next) {
                return Ok(next);
            }
        }
    };
    let scales: BTreeMap<_, _> = group
        .axes
        .iter()
        .map(|axis| (axis.id, axis.decibels))
        .collect();
    let sweeps = FrequencySweeps::new(archive);
    let mut pending = BTreeMap::new();
    for curve in &group.curves {
        if curve.source.kind != CurveSourceKind::Analog {
            return Err(invalid(
                "Digital waveforms cannot be rebound as analog rows.",
            ));
        }
        pending.insert(curve.id, curve);
    }
    let mut changes = Changes {
        axes: Vec::new(),
        grids: Vec::new(),
        curves: BTreeMap::new(),
    };
    for (index, row) in rows.iter().enumerate() {
        let [x, y] = take_row(row, &mut pending, &scales, &sweeps)?;
        let pair = [allocate(Some(x))?, allocate(Some(y))?];
        changes.axes.push(copy_axis(records[&x], pair[0], row.x)?);
        changes.axes.push(copy_axis(records[&y], pair[1], row.y)?);
        let original = grids.get(index).copied();
        let id = allocate(original)?;
        changes.grids.push(grid_record(
            original.map(|key| records[&key]),
            [id, group.id, pair[0], pair[1]],
        ));
        for &curve in &row.curves {
            changes
                .curves
                .insert(curve, rebind_curve(records[&curve], pair)?);
        }
    }
    if !pending.is_empty() || rows.is_empty() {
        return Err(invalid("Each curve must appear in exactly one TDR row."));
    }
    Ok(changes)
}

fn object(record: &OwnedRecord) -> io::Result<Object<'_>> {
    let record = record.record();
    Ok(Object {
        kind: read_object_kind(record)?,
        records: vec![record],
    })
}

fn free_grid_id(archive: &Archive<'_>) -> io::Result<u32> {
    let used = archive
        .objects
        .iter()
        .filter_map(|entry| entry.kind.id().or_else(|| opaque_id(entry)))
        .collect::<BTreeSet<_>>();
    (1..=u32::MAX)
        .find(|id| !used.contains(id))
        .ok_or_else(|| invalid("TDR object IDs exhausted."))
}

fn independent_rows(group: &ChartCoordinates<'_>, grids: &[[u32; 2]]) -> bool {
    // Exactly one disjoint grid per curve binding encodes the order of
    // stacked rows. Retargeting such a grid would silently change the layout.
    if grids.len() < 2 {
        return false;
    }
    let pairs: BTreeSet<_> = group
        .curves
        .iter()
        .map(|curve| [curve.x_axis, curve.y_axis])
        .collect();
    grids.len() == pairs.len()
        && grids.iter().all(|axes| pairs.contains(axes))
        && grids.iter().flatten().collect::<BTreeSet<_>>().len() == 2 * grids.len()
}

/// Select the axis pair of an existing analog overlay curve for one grid.
///
/// The zero-based slot counts grids in this coordinate system in archive order.
/// With no grids, slot 0 appends one. The curves, bindings, samples, axis records,
/// other grids and any existing grid-specific trailing bytes are unchanged.
///
/// # Errors
/// Rejects malformed archives, digital or unknown coordinates, missing slots,
/// independent stacked rows and pairs not used together by a curve.
pub fn encode_grid(
    archive: &Archive<'_>,
    coordinates: u32,
    slot: usize,
    axes: [u32; 2],
) -> io::Result<Vec<u8>> {
    if archive.objects.iter().any(|entry| entry.records.is_empty()) {
        return Err(invalid("Missing TDR object record."));
    }
    validate_links(&archive.objects)?;
    let pages = archive.chart_pages()?;
    let group = pages
        .iter()
        .flat_map(|page| &page.coordinates)
        .find(|group| group.id == coordinates)
        .ok_or_else(|| invalid("Missing TDR coordinate system."))?;
    if !matches!(
        group.mode,
        CoordinateMode::Continuous | CoordinateMode::HarmonicStems
    ) || group
        .curves
        .iter()
        .any(|curve| curve.source.kind != CurveSourceKind::Analog)
    {
        return Err(invalid("Grid axis selection requires analog coordinates."));
    }
    if axes[0] == axes[1]
        || !group
            .curves
            .iter()
            .any(|curve| [curve.x_axis, curve.y_axis] == axes)
    {
        return Err(invalid(
            "Select the X and Y axes of one curve in this coordinate system.",
        ));
    }
    let mut grids = Vec::new();
    let mut selected = None;
    for (index, entry) in archive.objects.iter().enumerate() {
        let ObjectKind::Grid {
            id,
            coordinates: owner,
            axes: pair,
        } = entry.kind
        else {
            continue;
        };
        if owner != coordinates {
            continue;
        }
        let [record] = entry.records.as_slice() else {
            return Err(invalid("Invalid TDR grid record count."));
        };
        if read_object_kind(*record)? != entry.kind {
            return Err(invalid("TDR grid does not match its stored record."));
        }
        if grids.len() == slot {
            selected = Some((index, id, *record));
        }
        grids.push(pair);
    }
    if independent_rows(group, &grids) {
        return Err(invalid(
            "Cannot reassign grids in an independent TDR stack.",
        ));
    }
    let (index, id, old) = match selected {
        Some((index, id, record)) => {
            grids[slot] = axes;
            if independent_rows(group, &grids) {
                return Err(invalid(
                    "Grid selection would convert the overlay to a TDR stack.",
                ));
            }
            (index, id, Some(record))
        }
        None if grids.is_empty() && slot == 0 => {
            (archive.objects.len(), free_grid_id(archive)?, None)
        }
        None => return Err(invalid("Missing TDR grid slot.")),
    };
    let grid = grid_record(old, [id, coordinates, axes[0], axes[1]]);
    let mut objects = archive
        .objects
        .iter()
        .map(|entry| Object {
            kind: entry.kind,
            records: entry.records.clone(),
        })
        .collect::<Vec<_>>();
    if let Some(target) = objects.get_mut(index) {
        *target = object(&grid)?;
    } else {
        objects.push(object(&grid)?);
    }
    encode(&Archive {
        container_revision: archive.container_revision,
        header: archive.header,
        objects,
    })
}

/// Replace the axes and grids of a single coordinate system. Reuse the first
/// curve's axis templates per row so revision-specific fields survive splits.
///
/// # Errors
/// Refuses invalid archives, digital or partial layouts, incompatible ranges
/// and bindings that do not resolve after serialization.
pub fn encode_layout(
    archive: &Archive<'_>,
    coordinates: u32,
    rows: &[ChartRow<'_>],
) -> io::Result<Vec<u8>> {
    let pages = archive.chart_pages()?;
    let group = pages
        .iter()
        .flat_map(|page| &page.coordinates)
        .find(|group| group.id == coordinates)
        .ok_or_else(|| invalid("Missing TDR coordinate system."))?;
    let changes = plan(archive, group, rows)?;
    let replaced: BTreeSet<_> = group
        .curves
        .iter()
        .flat_map(|curve| [curve.x_axis, curve.y_axis])
        .collect();
    let mut objects = Vec::new();
    let mut axes = changes.axes.iter();
    let mut grids = changes.grids.iter();
    for original in &archive.objects {
        match original.kind {
            ObjectKind::PageItem { id, .. } if replaced.contains(&id) => {
                for axis in axes.by_ref() {
                    objects.push(object(axis)?);
                }
            }
            ObjectKind::Grid {
                coordinates: owner, ..
            } if owner == coordinates => {
                for grid in grids.by_ref() {
                    objects.push(object(grid)?);
                }
            }
            ObjectKind::PageItem { id, .. } if changes.curves.contains_key(&id) => {
                objects.push(object(&changes.curves[&id])?);
            }
            _ => objects.push(Object {
                kind: original.kind,
                records: original.records.clone(),
            }),
        }
    }
    for grid in grids {
        objects.push(object(grid)?);
    }
    let bytes = encode(&Archive {
        container_revision: archive.container_revision,
        header: archive.header,
        objects,
    })?;
    decode(&bytes)?.chart_pages()?;
    Ok(bytes)
}
