//! TSC locations are signed eighths of a grid square. A movement in the
//! editor represents a translation, never a request to snap an import.
use super::{Error, NativeRecord, Point, Wire, shift_native_point, wire_ids, wire_point_data};

/// Truncation toward zero can change the grid cell when a fractional point
/// crosses the origin. A normal edit must reopen at the requested location.
pub(super) fn move_point(data: &mut [u8], at: usize, target: Point) -> Result<(), Error> {
    if shift_native_point(data, at, target)? != target {
        return Err(Error::NativeWriteUnsupported);
    }
    Ok(())
}

fn delta(from: Point, to: Point) -> Option<Point> {
    Some(Point::new(
        to.x.checked_sub(from.x)?,
        to.y.checked_sub(from.y)?,
    ))
}

/// A nonzero edge shorter than a grid square can disappear from the list
/// of projected segments. Splitting such a record would discard that edge.
pub(super) fn require_visible_edges(record: &NativeRecord, points: &[Point]) -> Result<(), Error> {
    let (native, _) = wire_point_data(&record.data)?;
    if points.windows(2).enumerate().any(|(i, pair)| {
        let start = 4 * i;
        pair[0] == pair[1] && native[start..start + 4] != native[start + 4..start + 8]
    }) {
        return Err(Error::NativeWriteUnsupported);
    }
    Ok(())
}

/// Move the complete record when all visible edges have the same translation
/// and label. Preserve every vertex, including those hidden by projection.
pub(super) fn rigid_wire(
    record: &NativeRecord,
    points: &[Point],
    segments: &[(usize, &Wire)],
) -> Result<Option<NativeRecord>, Error> {
    let Some(&(first, wire)) = segments.first() else {
        return Ok(None);
    };
    let shift = delta(points[first], wire.from).ok_or(Error::NativeWriteUnsupported)?;
    if segments.len() != points.windows(2).filter(|p| p[0] != p[1]).count()
        || !segments.iter().all(|&(i, segment)| {
            segment.identifier == wire.identifier
                && delta(points[i], segment.from) == Some(shift)
                && delta(points[i + 1], segment.to) == Some(shift)
        })
    {
        require_visible_edges(record, points)?;
        return Ok(None);
    }
    let mut moved = record.clone();
    let last = 10 + 4 * (points.len() - 1);
    if moved.data[..4] != moved.data[10..14] || moved.data[4..8] != moved.data[last..last + 4] {
        return Err(Error::NativeWriteUnsupported);
    }
    for (index, point) in points.iter().enumerate() {
        move_point(
            &mut moved.data,
            10 + 4 * index,
            point.moved(shift.x, shift.y),
        )?;
    }
    moved.data.copy_within(10..14, 0);
    moved.data.copy_within(last..last + 4, 4);
    wire_ids::apply(&mut moved, wire.identifier.as_ref())?;
    Ok(Some(moved))
}
