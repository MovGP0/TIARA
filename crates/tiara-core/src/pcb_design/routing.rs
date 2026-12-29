//! Each track stays on one face. Both manual and automatic routing check
//! the full swept width against copper projected onto that face.
use super::{
    EPS, Layer, Layout, MAX_SHAPES, Point, Track, checks,
    geometry::{Shape, length},
};
use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap};

#[cfg(test)]
mod tests;

#[derive(Clone, Copy)]
struct Trace<'a> {
    net: &'a str,
    width: f64,
}

struct Router<'a> {
    layout: &'a Layout,
    obstacles: Vec<(Option<&'a str>, Shape)>,
    remaining: usize,
    search_sites: usize,
}

impl<'a> Router<'a> {
    fn new(layout: &'a Layout, items: &[checks::Copper<'a>], layer: Layer) -> Self {
        Self {
            layout,
            obstacles: items
                .iter()
                .filter_map(|item| Some((item.net, item.on(layout, checks::Plane::Outer(layer))?)))
                .collect(),
            remaining: 30_000_000,
            search_sites: 8_000_000,
        }
    }

    fn clear(&mut self, trace: Trace<'_>, start: Point, end: Point) -> Result<bool, String> {
        let swept = Shape::segment(start, end, trace.width);
        if !swept.bounds.inside(self.layout) {
            return Ok(false);
        }
        self.remaining = self
            .remaining
            .checked_sub(self.obstacles.len() + 1)
            .ok_or("Routing search limit reached. Route individual nets or simplify the layout.")?;
        Ok(!self.obstacles.iter().any(|&(other, shape)| {
            other != Some(trace.net) && swept.blocks(shape, self.layout.rules.clearance)
        }))
    }

    fn check_track(&mut self, track: &Track) -> Result<(), String> {
        track.validate()?;
        let profile = Trace {
            net: &track.net,
            width: track.width,
        };
        for pair in track.points.windows(2) {
            if !self.clear(profile, pair[0], pair[1])? {
                return Err(format!(
                    "Track on {} violates board edge or copper clearance. Add a waypoint.",
                    track.net
                ));
            }
        }
        Ok(())
    }

    fn find(
        &mut self,
        trace: Trace<'_>,
        start: Point,
        end: Point,
    ) -> Result<Option<Vec<Point>>, String> {
        if self.clear(trace, start, end)? {
            return Ok(Some(vec![start, end]));
        }
        // No path can escape an obstructed or off-board starting disk.
        // This also bounds both lattice anchors to the board dimensions.
        if !self.clear(trace, start, start)? || !self.clear(trace, end, end)? {
            return Ok(None);
        }
        for corner in [[start[0], end[1]], [end[0], start[1]]] {
            if self.clear(trace, start, corner)? && self.clear(trace, corner, end)? {
                return Ok(Some(vec![start, corner, end]));
            }
        }
        let grid = Grid::new(self.layout, start, end, trace.width);
        self.search_sites = self
            .search_sites
            .checked_sub(grid.count())
            .ok_or("Grid search limit reached. Route individual nets or simplify the layout.")?;
        let mut cost = vec![u32::MAX; grid.count()];
        let mut previous = vec![usize::MAX; grid.count()];
        let mut queue = BinaryHeap::new();
        cost[grid.first] = 0;
        queue.push(Reverse((0, 0, grid.first)));
        while let Some(Reverse((score, estimate, index))) = queue.pop() {
            if score - estimate != cost[index] {
                continue;
            }
            let point = grid.point(index);
            if length(point, end) <= grid.step * 1.5 && self.clear(trace, point, end)? {
                let mut path = vec![end];
                let mut current = index;
                while current != usize::MAX {
                    let p = grid.point(current);
                    if path.last().is_none_or(|&last| length(last, p) > EPS) {
                        path.push(p);
                    }
                    current = previous[current];
                }
                path.reverse();
                return self.simplify(trace, &path).map(Some);
            }
            for (next, edge) in grid.neighbors(index) {
                let candidate = cost[index] + edge;
                if candidate >= cost[next] || !self.clear(trace, point, grid.point(next))? {
                    continue;
                }
                previous[next] = index;
                cost[next] = candidate;
                let h = grid.heuristic(next);
                queue.push(Reverse((candidate + h, h, next)));
            }
        }
        Ok(None)
    }

    fn simplify(&mut self, trace: Trace<'_>, path: &[Point]) -> Result<Vec<Point>, String> {
        let mut out = vec![path[0]];
        let mut anchor = 0;
        for i in 2..path.len() {
            if !self.clear(trace, path[anchor], path[i])? {
                out.push(path[i - 1]);
                anchor = i - 1;
            }
        }
        out.push(path[path.len() - 1]);
        Ok(out)
    }
}

/// Keep each search bounded even on a large mechanical outline. Anchor the
/// lattice to the first pad, and permit an exact off-grid last segment.
struct Grid {
    step: f64,
    width: usize,
    height: usize,
    first: usize,
    start: Point,
    goal: Point,
}

impl Grid {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Grid dimensions are positive and limited to 513 sites per axis."
    )]
    fn new(layout: &Layout, start: Point, goal: Point, trace_width: f64) -> Self {
        // For large boards, skip whole grid lines rather than inventing a
        // pitch that would move every waypoint off the configured lattice.
        let pitch = layout.rules.grid;
        let step = pitch * (layout.width.max(layout.height) / (512.0 * pitch)).ceil();
        let edge = layout.rules.clearance + trace_width / 2.0;
        let sites = |span: f64| ((span + EPS) / step).floor() as usize;
        let col = sites(start[0] - edge);
        let row = sites(start[1] - edge);
        let width = col + sites(layout.width - edge - start[0]) + 1;
        let height = row + sites(layout.height - edge - start[1]) + 1;
        Self {
            step,
            width,
            height,
            first: row * width + col,
            start,
            goal,
        }
    }

    const fn count(&self) -> usize {
        self.width * self.height
    }

    #[allow(clippy::cast_precision_loss, reason = "Grid indices are at most 513.")]
    fn point(&self, index: usize) -> Point {
        let dx = (index % self.width) as f64 - (self.first % self.width) as f64;
        let dy = (index / self.width) as f64 - (self.first / self.width) as f64;
        [
            dx.mul_add(self.step, self.start[0]),
            dy.mul_add(self.step, self.start[1]),
        ]
    }

    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Positive distance measured on a bounded grid, rounded down."
    )]
    fn heuristic(&self, index: usize) -> u32 {
        (length(self.point(index), self.goal) * 9.0 / self.step) as u32
    }

    fn neighbors(&self, index: usize) -> impl Iterator<Item = (usize, u32)> + '_ {
        let x = index % self.width;
        let y = index / self.width;
        (y.saturating_sub(1)..=(y + 1).min(self.height - 1)).flat_map(move |row| {
            (x.saturating_sub(1)..=(x + 1).min(self.width - 1)).filter_map(move |col| {
                let next = row * self.width + col;
                (next != index).then_some((next, if x == col || y == row { 10 } else { 14 }))
            })
        })
    }
}

pub(super) fn manual(layout: &mut Layout, net: &str, points: &[Point]) -> Result<(), String> {
    manual_on(layout, net, points, Layer::Front)
}

pub(super) fn manual_on(
    layout: &mut Layout,
    net: &str,
    points: &[Point],
    layer: Layer,
) -> Result<(), String> {
    let items = checks::copper(layout);
    if !layout.parts.iter().any(|part| {
        part.at.is_some() && part.pads.iter().any(|pad| pad.net.as_deref() == Some(net))
    }) {
        return Err(format!("Place a component on net {net} before routing."));
    }
    if layer == Layer::Back
        && !layout.parts.iter().any(|part| {
            part.at.is_some()
                && part
                    .pads
                    .iter()
                    .any(|pad| pad.drill.is_some() && pad.net.as_deref() == Some(net))
        })
    {
        return Err(format!(
            "Net {net} needs a plated through hole to reach the back layer."
        ));
    }
    let unplaced: usize = layout
        .parts
        .iter()
        .filter(|part| part.at.is_none())
        .map(|part| part.pads.len())
        .sum();
    if (items.len() + unplaced).saturating_add(points.len()) > MAX_SHAPES + 1 {
        return Err("Track would exceed the PCB segment limit.".into());
    }
    let candidate = Track {
        net: net.to_owned(),
        width: layout.rules.width_for(net),
        layer,
        points: points.to_vec(),
    };
    Router::new(layout, &items, layer).check_track(&candidate)?;
    layout.tracks.push(candidate);
    Ok(())
}

fn segments(track: &Track) -> Vec<Shape> {
    track
        .points
        .windows(2)
        .map(|p| Shape::segment(p[0], p[1], track.width))
        .collect()
}

// Check each former contact individually. A count of connected islands
// would miss a lost branch if the edit simultaneously connected a new one.
fn preserve_junctions(layout: &Layout, index: usize, edited: &Track) -> Result<(), String> {
    let before = segments(&layout.tracks[index]);
    let after = segments(edited);
    let mut budget = 30_000_000_usize;
    let mut keep = |others: &[Shape]| -> Result<(), String> {
        budget = budget
            .checked_sub((before.len() + after.len()) * others.len())
            .ok_or("Too many copper contacts to safely reshape this track.")?;
        let touches = |path: &[Shape]| {
            path.iter().any(|a| {
                others
                    .iter()
                    .any(|b| a.bounds.near(b.bounds, EPS) && a.gap(*b) <= EPS)
            })
        };
        if touches(&before) && !touches(&after) {
            return Err(format!(
                "Keep the existing pad and track junctions on {} connected.",
                edited.net
            ));
        }
        Ok(())
    };
    for package in &layout.parts {
        let Some(at) = package.at else { continue };
        for pad in &package.pads {
            if pad.net.as_ref() != Some(&edited.net)
                || (edited.layer == Layer::Back && pad.drill.is_none())
            {
                continue;
            }
            let face = match edited.layer {
                Layer::Front => None,
                Layer::Back => pad.stack.as_ref().map(|stack| &stack.back),
            };
            keep(&[Shape::contour(at, package.rotation, pad, face)])?;
        }
    }
    for (i, other) in layout.tracks.iter().enumerate() {
        if i == index || other.net != edited.net || other.layer != edited.layer {
            continue;
        }
        // A crossing may move across a bend of the other polyline. Ends
        // already terminating on the edited trace must stay attached.
        keep(&segments(other))?;
        for end in [other.points[0], other.points[other.points.len() - 1]] {
            keep(&[Shape::segment(end, end, other.width)])?;
        }
    }
    Ok(())
}

pub(super) fn reshape(layout: &mut Layout, index: usize, points: &[Point]) -> Result<(), String> {
    let track = layout.tracks.get(index).ok_or("Unknown PCB track.")?;
    if points.first() != track.points.first() || points.last() != track.points.last() {
        return Err("Track endpoints must remain fixed when editing bends.".into());
    }
    let items = checks::copper(layout);
    let unplaced: usize = layout
        .parts
        .iter()
        .filter(|p| p.at.is_none())
        .map(|p| p.pads.len())
        .sum();
    let other_shapes = items.len() + unplaced - (track.points.len() - 1);
    if other_shapes.saturating_add(points.len()) > MAX_SHAPES + 1 {
        return Err("Track would exceed the PCB segment limit.".into());
    }
    let edited = Track {
        net: track.net.clone(),
        width: track.width,
        layer: track.layer,
        points: points.to_vec(),
    };
    Router::new(layout, &items, edited.layer).check_track(&edited)?;
    preserve_junctions(layout, index, &edited)?;
    layout.tracks[index] = edited;
    Ok(())
}

struct Link<'a> {
    net: &'a str,
    layer: Option<Layer>,
    ends: [usize; 2],
    from: Point,
    to: Point,
    length: f64,
}

fn candidates<'a>(networks: &checks::Islands<'a>) -> Result<(Vec<Link<'a>>, usize), String> {
    let mut links = Vec::new();
    let mut first = 0;
    let mut budget = 150_000_usize;
    for (&net, groups) in networks {
        for (i, sources) in groups.values().enumerate() {
            for (j, targets) in groups.values().enumerate().skip(i + 1) {
                budget = budget
                    .checked_sub(sources.len() * targets.len())
                    .ok_or("Too many routing candidates. Complete some connections manually.")?;
                for &from in sources {
                    for &to in targets {
                        if from.layer.is_some() && to.layer.is_some() && from.layer != to.layer {
                            continue;
                        }
                        links.push(Link {
                            net,
                            layer: from.layer.or(to.layer),
                            ends: [first + i, first + j],
                            from: from.at,
                            to: to.at,
                            length: length(from.at, to.at),
                        });
                    }
                }
            }
        }
        first += groups.len();
    }
    links.sort_by(|a, b| a.length.total_cmp(&b.length));
    Ok((links, first))
}

const fn group(groups: &[usize], index: usize) -> usize {
    let mut root = index;
    while groups[root] != root {
        root = groups[root];
    }
    root
}

pub(super) fn auto(layout: &mut Layout) -> Result<(), String> {
    route(layout, None)
}

pub(super) fn selected(
    layout: &mut Layout,
    layer: Layer,
    nets: &BTreeSet<&str>,
) -> Result<(), String> {
    route(layout, Some((layer, nets)))
}

fn route(layout: &mut Layout, selection: Option<(Layer, &BTreeSet<&str>)>) -> Result<(), String> {
    if layout.parts.iter().any(|part| part.at.is_none()) {
        return Err("Place all packages before routing.".into());
    }
    let items = checks::copper(layout);
    let mut networks = checks::analyze(layout, &items, &mut checks::Report::default())?;
    if let Some((layer, nets)) = selection {
        networks.retain(|net, groups| {
            if !nets.contains(net) {
                return false;
            }
            for sites in groups.values_mut() {
                sites.retain(|site| site.layer.is_none_or(|side| side == layer));
            }
            groups.values().all(|sites| !sites.is_empty())
        });
    }
    let (links, count) = candidates(&networks)?;
    let mut groups: Vec<_> = (0..count).collect();
    let mut routers: Vec<_> = [Layer::Front, Layer::Back]
        .into_iter()
        .filter(|&layer| layer == Layer::Front || layout.rules.layers >= 2)
        .filter(|&layer| selection.is_none_or(|(side, _)| side == layer))
        .map(|layer| (layer, Router::new(layout, &items, layer)))
        .collect();
    let widths = layout.rules.widths();
    let mut shapes = items.len();
    let mut additions = Vec::new();
    for link in links {
        let [a, b] = link.ends.map(|idx| group(&groups, idx));
        if a == b || link.length <= EPS {
            continue;
        }
        let width = widths.get(link.net).copied().unwrap_or(layout.rules.width);
        let trace = Trace {
            net: link.net,
            width,
        };
        for (layer, router) in &mut routers {
            if link.layer.is_some_and(|side| side != *layer) {
                continue;
            }
            let Some(points) = router.find(trace, link.from, link.to)? else {
                continue;
            };
            shapes += points.len() - 1;
            if shapes > MAX_SHAPES {
                return Err("Routing would exceed the PCB segment limit.".into());
            }
            for pair in points.windows(2) {
                router
                    .obstacles
                    .push((Some(link.net), Shape::segment(pair[0], pair[1], width)));
            }
            additions.push(Track {
                net: link.net.into(),
                width,
                layer: *layer,
                points,
            });
            groups[a.max(b)] = a.min(b);
            break;
        }
    }
    layout.tracks.extend(additions);
    Ok(())
}
