use super::geometry::{Shape, envelope};
use super::{BTreeMap, BTreeSet, CLEARANCE, EPS, Layout, Point};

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
    messages: BTreeSet<String>,
    ends: BTreeSet<(usize, usize)>,
}

impl Report {
    fn warn(&mut self, message: String) {
        if self.messages.len() < MESSAGE_LIMIT {
            self.messages.insert(message);
        } else {
            self.messages
                .insert("Additional PCB issues omitted. Resolve the listed issues first.".into());
        }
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

    fn contact(&mut self, layout: &Layout, left: Copper<'_>, right: Copper<'_>, gap: f64) -> bool {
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
                Some("Package pad collision and copper short")
            } else {
                Some("Package pad collision")
            }
        } else if same {
            None
        } else if gap <= EPS {
            Some("Copper short or hole collision")
        } else if gap < CLEARANCE - EPS {
            Some("Clearance below 0.2 mm")
        } else {
            None
        };
        if let Some(reason) = conflict {
            self.warn(format!(
                "{reason} between {} and {}.",
                left.owner.label(layout),
                right.owner.label(layout)
            ));
        }
        same && gap <= EPS
    }

    fn placement(&mut self, layout: &Layout) -> Result<(), String> {
        let mut occupied = Vec::new();
        for part in &layout.parts {
            if let Some(at) = part.at {
                occupied.push((envelope(part, at, part.rotation), &part.reference));
            } else {
                self.warn(format!("{} is not placed.", part.reference));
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
                    self.warn(format!(
                        "Pad envelopes overlap for {name} and {other}. Check package clearance."
                    ));
                }
            }
        }
        Ok(())
    }
}

pub(super) type Islands<'a> = BTreeMap<&'a str, BTreeMap<usize, Vec<Point>>>;

/// Sweep by left edge before testing true rotated copper distances. Both
/// routing and the final design checks use these same electrical islands.
pub(super) fn analyze<'a>(
    layout: &Layout,
    items: &[Copper<'a>],
    report: &mut Report,
) -> Result<Islands<'a>, String> {
    let mut order: Vec<_> = (0..items.len()).collect();
    order.sort_by(|&a, &b| items[a].shape.bounds.min[0].total_cmp(&items[b].shape.bounds.min[0]));
    let mut parents: Vec<_> = (0..items.len()).collect();
    let mut budget = CHECK_BUDGET;
    for (pos, &i) in order.iter().enumerate() {
        let a = items[i];
        if !a.shape.bounds.inside(layout) {
            report.warn(format!(
                "{} violates the 0.2 mm board edge clearance.",
                a.owner.label(layout)
            ));
        }
        for &j in &order[pos + 1..] {
            let b = items[j];
            if b.shape.bounds.min[0] > a.shape.bounds.max[0] + CLEARANCE {
                break;
            }
            budget = budget
                .checked_sub(1)
                .ok_or("Too many overlapping features to complete PCB connectivity checks.")?;
            if !a.shape.bounds.near(b.shape.bounds, CLEARANCE) {
                continue;
            }
            if report.contact(layout, a, b, a.shape.gap(b.shape)) {
                let left = root(&mut parents, i);
                let right = root(&mut parents, j);
                parents[left.max(right)] = left.min(right);
            }
        }
    }
    let mut by_net = Islands::new();
    for (i, item) in items.iter().enumerate() {
        if let Some(net) = item.net {
            let positions = by_net
                .entry(net)
                .or_default()
                .entry(root(&mut parents, i))
                .or_default();
            if let Owner::Track(track, index) = item.owner {
                let points = &layout.tracks[track].points;
                if index == 0 {
                    positions.push(points[0]);
                }
                positions.push(points[index + 1]);
            } else {
                positions.push(item.shape.at);
            }
        }
    }
    Ok(by_net)
}

pub(super) fn issues(layout: &Layout) -> Vec<String> {
    let mut report = Report::default();
    if let Err(why) = report.placement(layout) {
        report.warn(why);
    }
    let items = copper(layout);
    match analyze(layout, &items, &mut report) {
        Ok(networks) => {
            for (name, groups) in networks {
                if groups.len() > 1 {
                    report.warn(format!(
                        "Unrouted net {name}: {} separate copper islands.",
                        groups.len()
                    ));
                }
            }
            for (i, track) in layout.tracks.iter().enumerate() {
                if [0, track.points.len() - 1]
                    .into_iter()
                    .any(|k| !report.ends.contains(&(i, k)))
                {
                    report.warn(format!(
                        "{} track {} has an unconnected end.",
                        track.net,
                        i + 1
                    ));
                }
            }
        }
        Err(why) => report.warn(why),
    }
    report.messages.into_iter().collect()
}
