//! Find one translation for a pasted selection. Never move its pieces
//! independently, or put a pasted terminal on top of existing wiring.
use super::{Bounds, Layout, Point};
use crate::editor::{Sheet, symbols};
use tiara_circuit::symbol_library::SymbolLibrary;

// Even touching edges can connect pasted pins or a zero-width wire.
const fn clear(a: Bounds, b: Bounds) -> bool {
    a.left > b.right || b.left > a.right || a.top > b.bottom || b.top > a.bottom
}

fn nearby(request: Point, margin: i32) -> impl Iterator<Item = Point> {
    let shifts = (0..=margin).flat_map(|radius| {
        (-radius..=radius).flat_map(move |dx| {
            let dy = radius - dx.abs();
            [(dx, dy), (dx, -dy)]
                .into_iter()
                .take(if dy == 0 { 1 } else { 2 })
        })
    });
    shifts.filter_map(move |(dx, dy)| {
        Some(Point::new(
            request.x.checked_add(dx)?,
            request.y.checked_add(dy)?,
        ))
    })
}

#[allow(clippy::cast_possible_truncation)]
fn edges(request: Point, area: Bounds, sheet: Bounds) -> [Point; 4] {
    // Beyond the local search, try each exterior edge. Float casts saturate
    // and every candidate still has to fit the document's coordinate range.
    let mut choices = [
        Point::new((sheet.right - area.left).floor() as i32, request.y),
        Point::new((sheet.left - area.right).ceil() as i32, request.y),
        Point::new(request.x, (sheet.bottom - area.top).floor() as i32),
        Point::new(request.x, (sheet.top - area.bottom).ceil() as i32),
    ];
    choices[0].x = choices[0].x.saturating_add(1);
    choices[1].x = choices[1].x.saturating_sub(1);
    choices[2].y = choices[2].y.saturating_add(1);
    choices[3].y = choices[3].y.saturating_sub(1);
    choices
        .sort_by_key(|p| u64::from(p.x.abs_diff(request.x)) + u64::from(p.y.abs_diff(request.y)));
    choices
}

pub(in crate::editor) fn offset(
    sheet: &Sheet,
    library: &mut SymbolLibrary,
    native: bool,
    request: Point,
) -> Result<Point, String> {
    if !sheet.clipboard_fits(request) {
        return Err("Paste exceeds the document coordinate range".into());
    }
    let source = sheet.clipboard().document();
    symbols::warm_catalogue(source, library);
    let incoming = Layout::project(source, &symbols::project_catalogue(source, library));
    let Some(area) = incoming
        .occupied
        .values()
        .copied()
        .chain(source.wires().iter().map(|w| Bounds::span(w.from, w.to)))
        .reduce(Bounds::union)
    else {
        return Ok(request);
    };
    let doc = sheet.document();
    let symbols = if native {
        symbols::project(doc, library)
    } else {
        symbols::project_catalogue(doc, library)
    };
    let mut existing = Layout::project(doc, &symbols);
    // A pasted component becomes a member of its active group.
    let mut scope = doc.active_group();
    let mut parents = Vec::new();
    while let Some(id) = scope {
        parents.push((id.number(), existing.occupied.remove(&id.number())));
        scope = doc
            .groups()
            .iter()
            .find(|g| g.id == id)
            .and_then(|g| g.parent);
    }
    let obstacles: Vec<_> = existing
        .occupied
        .values()
        .copied()
        .chain(doc.wires().iter().map(|w| Bounds::span(w.from, w.to)))
        .collect();
    let Some(total) = obstacles.iter().copied().reduce(Bounds::union) else {
        return Ok(request);
    };
    nearby(request, 16)
        .chain(edges(request, area, total))
        .find(|p| {
            let placed = area.translated(p.x, p.y);
            obstacles.iter().all(|b| clear(placed, *b))
                && sheet.clipboard_fits(*p)
                && parents.iter().all(|&(id, frame)| {
                    let frame_area = placed.framed();
                    let expanded = frame.map_or(frame_area, |f| f.union(frame_area));
                    Some(expanded) == frame || existing.collision(id, expanded, None).is_none()
                })
        })
        .ok_or_else(|| "No clear space for the paste. Choose another location.".into())
}
