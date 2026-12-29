//! Largest-first packing. Place only the unplaced packages and keep room
//! for previously routed copper. Use pad envelopes because the handoff does
//! not contain verified component courtyards.
use super::{
    EPS, LIMIT, Layout, Point,
    geometry::{Bounds, Shape, envelope},
};

fn fit(
    layout: &Layout,
    occupied: &[Bounds],
    local: Bounds,
    gap: f64,
    budget: &mut usize,
) -> Result<Option<Point>, String> {
    let [width, height] = local.size();
    let clearance = layout.rules.clearance;
    let mut y = clearance;
    // Each advance skips at least one obstacle's right or bottom edge.
    for _ in 0..=occupied.len() {
        if y + height > layout.height - clearance + EPS {
            break;
        }
        let mut x = clearance;
        let mut next = f64::INFINITY;
        for _ in 0..=occupied.len() {
            if x + width > layout.width - clearance + EPS {
                break;
            }
            let candidate = Bounds {
                min: [x, y],
                max: [x + width, y + height],
            };
            let mut right = x;
            for obstacle in occupied {
                *budget = budget
                    .checked_sub(1)
                    .ok_or("Placement search limit reached. Place some packages manually.")?;
                if candidate.near(*obstacle, gap - EPS) {
                    right = right.max(obstacle.max[0] + gap);
                    next = next.min(obstacle.max[1] + gap);
                }
            }
            if right <= x {
                let origin = [x - local.min[0], y - local.min[1]];
                return Ok((origin[0].abs() <= LIMIT && origin[1].abs() <= LIMIT).then_some(origin));
            }
            x = right;
        }
        if next <= y {
            break;
        }
        y = next;
    }
    Ok(None)
}

pub(super) fn place(layout: &mut Layout) -> Result<(), String> {
    let mut occupied = Vec::new();
    let mut pending = Vec::new();
    for (index, part) in layout.parts.iter().enumerate() {
        if let Some(origin) = part.at {
            occupied.push(envelope(part, origin, part.rotation));
        } else {
            let [w, h] = envelope(part, [0.0; 2], part.rotation).size();
            pending.push((index, w * h));
        }
    }
    for track in &layout.tracks {
        occupied.extend(
            track
                .points
                .windows(2)
                .map(|p| Shape::segment(p[0], p[1], track.width).bounds),
        );
    }
    pending.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut result = Vec::new();
    let mut budget = 8_000_000;
    for (index, _) in pending {
        let part = &layout.parts[index];
        let mut chosen = None;
        let clearance = layout.rules.clearance;
        'spacing: for gap in [clearance.max(1.0), clearance] {
            for turn in [part.rotation, (part.rotation + 90) % 360] {
                let local = envelope(part, [0.0; 2], turn);
                if let Some(at) = fit(layout, &occupied, local, gap, &mut budget)? {
                    chosen = Some((at, turn));
                    break 'spacing;
                }
            }
        }
        let (at, turn) = chosen.ok_or_else(|| {
            format!(
                "{} does not fit. Enlarge the board or rearrange the placed packages.",
                part.reference
            )
        })?;
        occupied.push(envelope(part, at, turn));
        result.push((index, at, turn));
    }
    for (index, at, turn) in result {
        layout.parts[index].at = Some(at);
        layout.parts[index].rotation = turn;
    }
    Ok(())
}
