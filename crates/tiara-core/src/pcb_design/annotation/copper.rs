//! Preserve only routes for which every previous physical contact still
//! belongs to one provable target net. Preserve the width of each track.
use super::super::{EPS, Land, Layer, Track, geometry::Shape};
use super::{Assignments, BTreeMap, BTreeSet, Contact, ForwardChanges, Layout, NetRename};

type Contacts<'a> = BTreeSet<Contact<'a>>;

fn groups<'a>(pads: &Assignments<'a>) -> BTreeMap<&'a str, Contacts<'a>> {
    let mut groups: BTreeMap<&str, Contacts<'_>> = BTreeMap::new();
    for (&contact, &name) in pads {
        if let Some(name) = name {
            groups.entry(name).or_default().insert(contact);
        }
    }
    groups
}

// A name on its own is insufficient. A generated net name may now belong
// to an unrelated set of contacts. Exact, nonempty contact sets also handle
// simultaneous name permutations without a cascade of textual replacements.
fn map_nets<'a>(
    old: &Assignments<'a>,
    new: &Assignments<'a>,
    changes: &mut ForwardChanges,
) -> (BTreeMap<&'a str, &'a str>, BTreeSet<&'a str>) {
    let mut rules = BTreeMap::new();
    let mut safe = BTreeSet::new();
    let current = groups(new);
    let exact: BTreeMap<_, _> = current.iter().map(|(&n, pads)| (pads, n)).collect();
    for (name, pads) in groups(old) {
        if let Some(&next) = exact.get(&pads) {
            if name != next {
                changes.renamed_nets.push(NetRename {
                    before: name.to_owned(),
                    after: next.to_owned(),
                });
            }
            rules.insert(name, next);
            safe.insert(name);
        } else if let Some(contacts) = current.get(name)
            && !pads.is_disjoint(contacts)
        {
            rules.insert(name, name);
            if pads.is_subset(contacts) {
                safe.insert(name);
            }
        }
    }
    (rules, safe)
}

struct Obstacle<'a> {
    net: Option<&'a str>,
    front: Shape,
    back: Option<Shape>,
}

// A footprint can change its name or artwork while keeping some or all of
// its physical landings. Compare all contours per contact, ignoring only the
// net spelling, which the endpoint mapping checks separately.
fn contours<'a>(
    layout: &'a Layout,
    replacements: &BTreeSet<&str>,
) -> BTreeMap<Contact<'a>, Vec<Land>> {
    let mut result = BTreeMap::<Contact<'_>, Vec<Land>>::new();
    for part in &layout.parts {
        if part.at.is_some() && replacements.contains(part.reference.as_str()) {
            for pad in &part.pads {
                let mut geometry = pad.clone();
                geometry.net = None;
                result
                    .entry((&part.reference, &pad.number))
                    .or_default()
                    .push(geometry);
            }
        }
    }
    result
}

fn obstacles<'a>(layout: &'a Layout, replacements: &BTreeSet<&str>) -> Vec<Obstacle<'a>> {
    let mut result = Vec::new();
    for part in &layout.parts {
        let Some(at) = part.at else { continue };
        if !replacements.contains(part.reference.as_str()) {
            continue;
        }
        for pad in &part.pads {
            result.push(Obstacle {
                net: pad.net.as_deref(),
                front: Shape::land(at, part.rotation, pad),
                back: pad.drill.map(|_| {
                    let back = pad.stack.as_ref().map(|s| &s.back);
                    Shape::contour(at, part.rotation, pad, back)
                }),
            });
        }
    }
    result
}

fn touches(
    track: &Track,
    net: &str,
    replacements: &[Obstacle<'_>],
    budget: &mut usize,
) -> Result<bool, String> {
    for pair in track.points.windows(2) {
        *budget = budget
            .checked_sub(replacements.len())
            .ok_or("Too many replacement pads to check against existing copper.")?;
        let swept = Shape::segment(pair[0], pair[1], track.width);
        if replacements.iter().any(|pad| {
            let other = match track.layer {
                Layer::Front => Some(pad.front),
                Layer::Back => pad.back,
            };
            pad.net != Some(net)
                && other.is_some_and(|shape| {
                    swept.bounds.near(shape.bounds, EPS) && swept.gap(shape) <= EPS
                })
        }) {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(super) fn transfer(
    original: &Layout,
    candidate: &mut Layout,
    old: &Assignments<'_>,
    new: &Assignments<'_>,
    changes: &mut ForwardChanges,
) -> Result<(), String> {
    let (targets, mut safe) = map_nets(old, new, changes);
    for rule in &original.rules.nets {
        if let Some(&target) = targets.get(rule.net.as_str()) {
            let mut retained = rule.clone();
            target.clone_into(&mut retained.net);
            candidate.rules.nets.push(retained);
        } else {
            changes.removed_rules.push(rule.net.clone());
        }
    }

    // An identically numbered replacement can have completely different
    // positions, drill stacks and copper contours. Invalidate those landings.
    let moved: BTreeSet<_> = changes
        .footprints
        .iter()
        .map(|f| f.reference.as_str())
        .collect();
    let current = contours(candidate, &moved);
    for (key, previous) in contours(original, &moved) {
        if let Some(Some(name)) = old.get(&key)
            && current.get(&key) != Some(&previous)
        {
            safe.remove(*name);
        }
    }
    // A replacement may also land on a previously unrelated trace. Check
    // the whole swept track on its own side, not just its end coordinates.
    let replacements = obstacles(candidate, &moved);
    let mut budget = 30_000_000;
    let mut retained = Vec::new();
    for (index, track) in original.tracks.iter().enumerate() {
        let source = track.net.as_str();
        if safe.contains(source) && !touches(track, targets[source], &replacements, &mut budget)? {
            let mut trace = track.clone();
            targets[source].clone_into(&mut trace.net);
            retained.push(trace);
        } else {
            changes.removed_tracks.push(index);
        }
    }
    candidate.tracks = retained;
    Ok(())
}
