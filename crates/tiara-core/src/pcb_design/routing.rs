//! Front copper only. Use exact swept-segment clearance for both manually
//! drawn tracks and every autorouter move, including diagonal grid steps.
use super::{
    CLEARANCE, EPS, Layout, MAX_SHAPES, Point, TRACK_WIDTH, Track, checks,
    geometry::{Shape, length},
};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

struct Router<'a> {
    layout: &'a Layout,
    obstacles: Vec<(Option<&'a str>, Shape)>,
    remaining: usize,
    search_sites: usize,
}

impl<'a> Router<'a> {
    fn new(layout: &'a Layout, items: &[checks::Copper<'a>]) -> Self {
        Self {
            layout,
            obstacles: items.iter().map(|item| (item.net, item.shape)).collect(),
            remaining: 30_000_000,
            search_sites: 8_000_000,
        }
    }

    fn clear(&mut self, net: &str, start: Point, end: Point) -> Result<bool, String> {
        let swept = Shape::segment(start, end, TRACK_WIDTH);
        if !swept.bounds.inside(self.layout) {
            return Ok(false);
        }
        self.remaining = self
            .remaining
            .checked_sub(self.obstacles.len() + 1)
            .ok_or("Routing search limit reached. Route individual nets or simplify the layout.")?;
        Ok(!self
            .obstacles
            .iter()
            .any(|&(other, shape)| other != Some(net) && swept.blocks(shape)))
    }

    fn find(&mut self, net: &str, start: Point, end: Point) -> Result<Option<Vec<Point>>, String> {
        if self.clear(net, start, end)? {
            return Ok(Some(vec![start, end]));
        }
        // No path can escape an obstructed or off-board starting disk.
        // This also bounds both lattice anchors to the board dimensions.
        if !self.clear(net, start, start)? || !self.clear(net, end, end)? {
            return Ok(None);
        }
        for corner in [[start[0], end[1]], [end[0], start[1]]] {
            if self.clear(net, start, corner)? && self.clear(net, corner, end)? {
                return Ok(Some(vec![start, corner, end]));
            }
        }
        let grid = Grid::new(self.layout, start, end);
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
            if length(point, end) <= grid.step * 1.5 && self.clear(net, point, end)? {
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
                return self.simplify(net, &path).map(Some);
            }
            for (next, edge) in grid.neighbors(index) {
                let candidate = cost[index] + edge;
                if candidate >= cost[next] || !self.clear(net, point, grid.point(next))? {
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

    fn simplify(&mut self, net: &str, path: &[Point]) -> Result<Vec<Point>, String> {
        let mut out = vec![path[0]];
        let mut anchor = 0;
        for i in 2..path.len() {
            if !self.clear(net, path[anchor], path[i])? {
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
    fn new(layout: &Layout, start: Point, goal: Point) -> Self {
        let step = 0.25_f64.max(layout.width.max(layout.height) / 512.0);
        let edge = CLEARANCE + TRACK_WIDTH / 2.0;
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
    let items = checks::copper(layout);
    if !layout.parts.iter().any(|part| {
        part.at.is_some() && part.pads.iter().any(|pad| pad.net.as_deref() == Some(net))
    }) {
        return Err(format!("Place a component on net {net} before routing."));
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
    let track = Track {
        net: net.to_owned(),
        width: TRACK_WIDTH,
        points: points.to_vec(),
    };
    track.validate()?;
    let mut router = Router::new(layout, &items);
    for pair in points.windows(2) {
        if !router.clear(net, pair[0], pair[1])? {
            return Err(format!(
                "Track on {net} violates board edge or copper clearance. Add a waypoint."
            ));
        }
    }
    layout.tracks.push(track);
    Ok(())
}

struct Link<'a> {
    net: &'a str,
    ends: [usize; 2],
    from: Point,
    to: Point,
    length: f64,
}

fn candidates<'a>(networks: &checks::Islands<'a>) -> Result<(Vec<Link<'a>>, usize), String> {
    let mut links = Vec::new();
    let mut first = 0;
    for (&net, groups) in networks {
        for (i, sources) in groups.values().enumerate() {
            for (j, targets) in groups.values().enumerate().skip(i + 1) {
                for &from in sources {
                    for &to in targets {
                        if links.len() >= 150_000 {
                            return Err(
                                "Too many routing candidates. Complete some connections manually."
                                    .into(),
                            );
                        }
                        links.push(Link {
                            net,
                            ends: [first + i, first + j],
                            from,
                            to,
                            length: length(from, to),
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
    if layout.parts.iter().any(|part| part.at.is_none()) {
        return Err("Place all packages before routing.".into());
    }
    let items = checks::copper(layout);
    let networks = checks::analyze(layout, &items, &mut checks::Report::default())?;
    let (links, count) = candidates(&networks)?;
    let mut groups: Vec<_> = (0..count).collect();
    let mut router = Router::new(layout, &items);
    let mut additions = Vec::new();
    for link in links {
        let [a, b] = link.ends.map(|idx| group(&groups, idx));
        if a == b || link.length <= EPS {
            continue;
        }
        let Some(points) = router.find(link.net, link.from, link.to)? else {
            continue;
        };
        if router.obstacles.len() + points.len() > MAX_SHAPES + 1 {
            return Err("Routing would exceed the PCB segment limit.".into());
        }
        for pair in points.windows(2) {
            router.obstacles.push((
                Some(link.net),
                Shape::segment(pair[0], pair[1], TRACK_WIDTH),
            ));
        }
        additions.push(Track {
            net: link.net.into(),
            width: TRACK_WIDTH,
            points,
        });
        groups[a.max(b)] = a.min(b);
    }
    layout.tracks.extend(additions);
    Ok(())
}
