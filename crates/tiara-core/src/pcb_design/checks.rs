use super::geometry::{Shape, envelope};
use super::{BTreeMap, BTreeSet, EPS, Layer, Layout, Point};

mod diagnostics;
pub use diagnostics::{DrcIssue, DrcKind, DrcTarget};
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Owner {
    Pad(usize, usize),
    Track(usize, usize),
}

impl Owner {
    fn label(self, layout: &Layout) -> String {
        match self {
            Self::Pad(i, j) => {
                let part = &layout.parts[i];
                let pad = &part.pads[j];
                if pad.number.is_empty() {
                    format!("{} hole {}", part.reference, j + 1)
                } else {
                    format!("{} pad {}", part.reference, pad.number)
                }
            }
            Self::Track(i, _) => format!("{} track {}", layout.tracks[i].net, i + 1),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Copper<'a> {
    pub shape: Shape,
    pub net: Option<&'a str>,
    owner: Owner,
}

#[derive(Clone, Copy)]
pub(super) enum Plane {
    Outer(Layer),
    Inner,
}

impl Copper<'_> {
    // Keep a single physical index for a hole across all its faces, but
    // intersect each face with copper on that plane only. The router uses
    // the same projection, including the offset rear contours of FPL pads.
    pub(super) fn on(self, layout: &Layout, plane: Plane) -> Option<Shape> {
        let (i, j) = match self.owner {
            Owner::Track(i, _) => {
                return matches!(plane, Plane::Outer(side) if side == layout.tracks[i].layer)
                    .then_some(self.shape);
            }
            Owner::Pad(i, j) => (i, j),
        };
        let part = &layout.parts[i];
        let pad = &part.pads[j];
        if matches!(plane, Plane::Outer(Layer::Front)) {
            return Some(self.shape);
        }
        pad.drill?;
        let face = pad.stack.as_ref().and_then(|stack| match plane {
            Plane::Inner => stack.inner.as_ref(),
            Plane::Outer(_) => Some(&stack.back),
        });
        Some(Shape::contour(part.at?, part.rotation, pad, face))
    }
}

pub(super) fn copper(layout: &Layout) -> Vec<Copper<'_>> {
    let mut result = Vec::new();
    for (i, part) in layout.parts.iter().enumerate() {
        let Some(at) = part.at else { continue };
        for (j, pad) in part.pads.iter().enumerate() {
            result.push(Copper {
                shape: Shape::land(at, part.rotation, pad),
                net: pad.net.as_deref(),
                owner: Owner::Pad(i, j),
            });
        }
    }
    for (i, track) in layout.tracks.iter().enumerate() {
        for (j, pair) in track.points.windows(2).enumerate() {
            result.push(Copper {
                shape: Shape::segment(pair[0], pair[1], track.width),
                net: Some(&track.net),
                owner: Owner::Track(i, j),
            });
        }
    }
    result
}

const fn root(parents: &mut [usize], mut i: usize) -> usize {
    while parents[i] != i {
        parents[i] = parents[parents[i]];
        i = parents[i];
    }
    i
}

const CHECK_BUDGET: usize = 2_000_000;
const MESSAGE_LIMIT: usize = 200;

#[derive(Default)]
pub(super) struct Report {
    messages: BTreeMap<String, DrcIssue>,
    ends: BTreeSet<(usize, usize)>,
}

impl Report {
    // Keep the first physical location for each message. Multiple segments of
    // a track and several faces of a plated pad may report the same problem.
    fn warn(&mut self, build: impl FnOnce() -> DrcIssue) {
        if self.messages.len() > MESSAGE_LIMIT {
            return;
        }
        let mut issue = build();
        if self.messages.len() == MESSAGE_LIMIT && !self.messages.contains_key(&issue.message) {
            issue = DrcIssue::incomplete(
                "Additional PCB issues omitted. Resolve the listed issues first.".into(),
            );
        }
        self.messages.entry(issue.message.clone()).or_insert(issue);
    }

    fn endpoints(&mut self, layout: &Layout, segment: Owner, other: Shape) {
        if let Owner::Track(i, j) = segment {
            let track = &layout.tracks[i];
            let last = track.points.len() - 1;
            for k in [j, j + 1] {
                if k == 0 || k == last {
                    let p = track.points[k];
                    if Shape::segment(p, p, track.width).gap(other) <= EPS {
                        self.ends.insert((i, k));
                    }
                }
            }
        }
    }

    fn contact(
        &mut self,
        layout: &Layout,
        left: Copper<'_>,
        right: Copper<'_>,
        gap: f64,
        plane: Plane,
    ) -> bool {
        let same = left.net.is_some() && left.net == right.net;
        // A compound pad may consist of several copper shapes, including
        // repeated unconnected lands. Their own overlap is intentional.
        if let (Owner::Pad(a, i), Owner::Pad(b, j)) = (left.owner, right.owner)
            && a == b
            && left.net.is_none()
        {
            let pads = &layout.parts[a].pads;
            if !pads[i].number.is_empty() && pads[i].number == pads[j].number {
                return false;
            }
        }
        let pads_collide =
            matches!((left.owner,right.owner),(Owner::Pad(a,_),Owner::Pad(b,_)) if a!=b);
        if same && gap <= EPS {
            let one_track =
                matches!((left.owner,right.owner),(Owner::Track(a,_),Owner::Track(b,_)) if a==b);
            if !one_track {
                self.endpoints(layout, left.owner, right.shape);
                self.endpoints(layout, right.owner, left.shape);
            }
        }
        let conflict = if pads_collide && gap <= EPS {
            if !same && left.net.is_some() && right.net.is_some() {
                Some((
                    DrcKind::Collision,
                    "Package pad collision and copper short".to_owned(),
                ))
            } else {
                Some((DrcKind::Collision, "Package pad collision".to_owned()))
            }
        } else if same {
            None
        } else if gap <= EPS {
            Some((
                DrcKind::Collision,
                "Copper short or hole collision".to_owned(),
            ))
        } else if gap < layout.rules.clearance - EPS {
            Some((
                DrcKind::Clearance,
                format!("Clearance below {} mm", layout.rules.clearance),
            ))
        } else {
            None
        };
        if let Some((kind, reason)) = conflict {
            self.warn(|| DrcIssue {
                kind,
                message: format!(
                    "{reason} between {} and {}.",
                    left.owner.label(layout),
                    right.owner.label(layout)
                ),
                targets: vec![left.owner.target(layout), right.owner.target(layout)],
                layer: plane.layer(),
                net: None,
            });
        }
        same && gap <= EPS
    }

    fn placement(&mut self, layout: &Layout) -> Result<(), String> {
        let mut occupied = Vec::new();
        for part in &layout.parts {
            if let Some(at) = part.at {
                occupied.push((envelope(part, at, part.rotation), &part.reference));
            } else {
                self.warn(|| {
                    DrcIssue::placement(
                        format!("{} is not placed.", part.reference),
                        [&part.reference],
                    )
                });
            }
        }
        occupied.sort_by(|a, b| a.0.min[0].total_cmp(&b.0.min[0]));
        let mut budget = CHECK_BUDGET;
        for (i, (a, name)) in occupied.iter().enumerate() {
            for (b, other) in &occupied[i + 1..] {
                if b.min[0] >= a.max[0] - EPS {
                    break;
                }
                budget = budget
                    .checked_sub(1)
                    .ok_or("Too many overlapping packages to complete placement checks.")?;
                if a.near(*b, -EPS) {
                    self.warn(|| DrcIssue::placement(format!(
                        "Pad envelopes overlap for {name} and {other}. Check package clearance."
                    ), [*name, *other]));
                }
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
pub(super) struct Site {
    pub at: Point,
    /// Only plated holes allow the router to start on either side.
    pub layer: Option<Layer>,
}

pub(super) type Islands<'a> = BTreeMap<&'a str, BTreeMap<usize, Vec<Site>>>;

// Sweep a single copper plane by left edge before testing exact rotated
// shapes. One physical pad keeps the same index on every plane it spans.
fn sweep(
    layout: &Layout,
    items: &[Copper<'_>],
    report: &mut Report,
    parents: &mut [usize],
    plane: Plane,
) -> Result<(), String> {
    let mut items = items.to_vec();
    let mut order = Vec::new();
    for (index, item) in items.iter_mut().enumerate() {
        if let Some(shape) = item.on(layout, plane) {
            item.shape = shape;
            order.push(index);
        }
    }
    order.sort_by(|&a, &b| items[a].shape.bounds.min[0].total_cmp(&items[b].shape.bounds.min[0]));
    let clearance = layout.rules.clearance;
    let mut budget = CHECK_BUDGET;
    for (pos, &i) in order.iter().enumerate() {
        let a = items[i];
        if !a.shape.bounds.inside(layout) {
            report.warn(|| DrcIssue {
                kind: DrcKind::Edge,
                message: format!(
                    "{} violates the {clearance} mm board edge clearance.",
                    a.owner.label(layout)
                ),
                targets: vec![a.owner.target(layout)],
                net: a.net.map(str::to_owned),
                layer: plane.layer(),
            });
        }
        for &j in &order[pos + 1..] {
            let b = items[j];
            if b.shape.bounds.min[0] > a.shape.bounds.max[0] + clearance {
                break;
            }
            budget = budget
                .checked_sub(1)
                .ok_or("Too many overlapping features to complete PCB connectivity checks.")?;
            if !a.shape.bounds.near(b.shape.bounds, clearance) {
                continue;
            }
            if report.contact(layout, a, b, a.shape.gap(b.shape), plane) {
                let left = root(parents, i);
                let right = root(parents, j);
                parents[left.max(right)] = left.min(right);
            }
        }
    }
    Ok(())
}

/// Routing and the final design checks use the same electrical islands.
/// A plated hole connects both sides. A track endpoint or surface pad
/// never authorizes switching layers.
pub(super) fn analyze<'a>(
    layout: &Layout,
    items: &[Copper<'a>],
    report: &mut Report,
) -> Result<Islands<'a>, String> {
    let mut parents: Vec<_> = (0..items.len()).collect();
    sweep(
        layout,
        items,
        report,
        &mut parents,
        Plane::Outer(Layer::Front),
    )?;
    let mut stacks = layout
        .parts
        .iter()
        .flat_map(|p| &p.pads)
        .filter_map(|p| p.stack.as_ref());
    // Retain legacy FPL stack checks even for projects without layer settings.
    if layout.rules.layers >= 2 || stacks.clone().next().is_some() {
        sweep(
            layout,
            items,
            report,
            &mut parents,
            Plane::Outer(Layer::Back),
        )?;
    }
    if stacks.any(|s| s.inner.is_some()) {
        sweep(layout, items, report, &mut parents, Plane::Inner)?;
    }
    let mut by_net = Islands::new();
    for (i, item) in items.iter().enumerate() {
        if let Some(net) = item.net {
            let positions = by_net
                .entry(net)
                .or_default()
                .entry(root(&mut parents, i))
                .or_default();
            match item.owner {
                Owner::Track(track, index) => {
                    let track = &layout.tracks[track];
                    let layer = Some(track.layer);
                    if index == 0 {
                        positions.push(Site {
                            at: track.points[0],
                            layer,
                        });
                    }
                    positions.push(Site {
                        at: track.points[index + 1],
                        layer,
                    });
                }
                Owner::Pad(i, j) => {
                    let pad = &layout.parts[i].pads[j];
                    positions.push(Site {
                        at: item.shape.at,
                        layer: pad.drill.is_none().then_some(Layer::Front),
                    });
                }
            }
        }
    }
    Ok(by_net)
}

pub(super) fn issues(layout: &Layout) -> Vec<String> {
    inspect(layout, true).into_keys().collect()
}

// Other nets may still be unrouted when a routing proposal covers just
// the selected nets. Geometry, widths and track endpoints remain mandatory.
pub(super) fn routing_issues(layout: &Layout) -> Vec<String> {
    inspect(layout, false).into_keys().collect()
}

fn inspect(layout: &Layout, include_unrouted: bool) -> BTreeMap<String, DrcIssue> {
    let mut report = Report::default();
    let widths = layout.rules.widths();
    for (index, track) in layout.tracks.iter().enumerate() {
        let width = widths
            .get(track.net.as_str())
            .copied()
            .unwrap_or(layout.rules.width);
        if track.width < width - EPS {
            report.warn(|| DrcIssue {
                kind: DrcKind::Width,
                message: format!(
                    "{} track {} is {} mm wide, below the {width} mm net width.",
                    track.net,
                    index + 1,
                    track.width
                ),
                targets: vec![DrcTarget::Track {
                    track: index,
                    segment: None,
                    point: None,
                }],
                layer: Some(track.layer),
                net: Some(track.net.clone()),
            });
        }
    }
    if let Err(why) = report.placement(layout) {
        report.warn(|| DrcIssue::incomplete(why));
    }
    let items = copper(layout);
    match analyze(layout, &items, &mut report) {
        Ok(networks) => {
            for (name, groups) in networks {
                if include_unrouted && groups.len() > 1 {
                    report.warn(|| DrcIssue {
                        kind: DrcKind::Unrouted,
                        message: format!(
                            "Unrouted net {name}: {} separate copper islands.",
                            groups.len()
                        ),
                        targets: Vec::new(),
                        layer: None,
                        net: Some(name.to_owned()),
                    });
                }
            }
            for (i, track) in layout.tracks.iter().enumerate() {
                let last = track.points.len() - 1;
                let open = [0, last].map(|k| (!report.ends.contains(&(i, k))).then_some(k));
                if open.iter().any(Option::is_some) {
                    report.warn(|| DrcIssue {
                        kind: DrcKind::Dangling,
                        message: format!("{} track {} has an unconnected end.", track.net, i + 1),
                        targets: open
                            .into_iter()
                            .flatten()
                            .map(|k| DrcTarget::Track {
                                track: i,
                                segment: Some(k.saturating_sub(1)),
                                point: Some(k),
                            })
                            .collect(),
                        layer: Some(track.layer),
                        net: Some(track.net.clone()),
                    });
                }
            }
        }
        Err(why) => report.warn(|| DrcIssue::incomplete(why)),
    }
    report.messages
}
