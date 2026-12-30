//! Native coordinates. Each display path is in absolute sheet coordinates.
//! Blocks retain their local geometry and have a downward-positive world Y.
use crate::{Node, Point, Shape};
use std::io;
use tiara_flowchart::Block;

type XY = [i32; 2];

/// The first path is the block contour. Pin tails and text must not shift
/// the centre of an asymmetric block such as Start or Stop.
#[must_use]
pub fn center(block: &Block) -> XY {
    let Some(points) = block.drawing.paths.first() else {
        return [0, 0];
    };
    let Some(&first) = points.first() else {
        return [0, 0];
    };
    let mut lo = first;
    let mut hi = first;
    for p in points {
        for k in 0..2 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    [lo[0].midpoint(hi[0]), lo[1].midpoint(hi[1])]
}

pub(super) fn check_position(at: XY) -> io::Result<()> {
    if at
        .iter()
        .any(|&v| !(i32::MIN + 256..=i32::MAX - 256).contains(&v))
    {
        return Err(io::Error::other(
            "Position is outside the TFC drawing range.",
        ));
    }
    Ok(())
}

pub(super) fn translate(node: &mut Node, from: XY, to: XY) -> io::Result<()> {
    check_position(to)?;
    if !node
        .shapes
        .iter()
        .any(|shape| matches!(shape,Shape::Path{world,..} if !world.is_empty()))
    {
        return Err(io::Error::other("Cannot move a block without an outline."));
    }
    let shift = |v: i32, k: usize| {
        i32::try_from(i64::from(v) + i64::from(to[k]) - i64::from(from[k]))
            .map_err(|_| io::Error::other("Moving this block would overflow TFC coordinates."))
    };
    for point in node.anchors.iter_mut().chain(
        node.shapes
            .iter_mut()
            .filter_map(|s| match s {
                Shape::Path { world, .. } => Some(world.iter_mut()),
                Shape::Text { .. } => None,
            })
            .flatten(),
    ) {
        point.x = shift(point.x, 0)?;
        point.y = shift(point.y, 1)?;
    }
    Ok(())
}

fn path(kind: u8, local: Vec<Point>, world: Vec<Point>) -> Shape {
    Shape::Path {
        kind,
        flag: u8::from(kind == 2),
        local,
        world,
        style: [0; 54],
        markers: vec![],
        attributes: [0; 19],
    }
}

const fn contour(kind: u8) -> &'static [XY] {
    match kind {
        1 => &[[0, -30], [80, 0], [0, 30], [-80, 0], [0, -30]],
        5 => &[
            [-80, -30],
            [50, -30],
            [65, -26],
            [76, -15],
            [80, 0],
            [76, 15],
            [65, 26],
            [50, 30],
            [-80, 30],
            [-80, -30],
        ],
        6 | 7 => &[[-60, -30], [80, -30], [60, 30], [-80, 30], [-60, -30]],
        8 | 9 => &[
            [-50, -30],
            [50, -30],
            [65, -26],
            [76, -15],
            [80, 0],
            [76, 15],
            [65, 26],
            [50, 30],
            [-50, 30],
            [-65, 26],
            [-76, 15],
            [-80, 0],
            [-76, -15],
            [-65, -26],
            [-50, -30],
        ],
        _ => &[[-80, -30], [80, -30], [80, 30], [-80, 30], [-80, -30]],
    }
}

fn text(caption: Vec<u8>, expression: &[u8]) -> Shape {
    Shape::Text {
        caption,
        expression: expression.to_vec(),
        style: [0; 53],
        attributes: [0; 25],
    }
}

pub(super) fn shapes(kind: u8, [x, y]: XY, caption: Vec<u8>) -> Vec<Shape> {
    let draw = |k, points: &[XY]| {
        path(
            k,
            points
                .iter()
                .map(|&[dx, dy]| Point { x: dx, y: -dy })
                .collect(),
            points
                .iter()
                .map(|&[dx, dy]| Point {
                    x: x + dx,
                    y: y + dy,
                })
                .collect(),
        )
    };
    let mut shapes = vec![draw(0, contour(kind))];
    if kind == 1 {
        shapes.push(draw(2, &[[80, 0], [90, 0]]));
    }
    if kind != 9 {
        shapes.push(draw(2, &[[0, 30], [0, 40]]));
    }
    if kind != 8 {
        shapes.push(draw(2, &[[0, -30], [0, -40]]));
    }
    let expression: &[u8] = match kind {
        1 => b"bit",
        3 => b"x = 0",
        4 => b"+1",
        5 => b"wait",
        6 => b"x <-",
        7 => b"port <-",
        8 => b"START",
        9 => b"STOP",
        _ => b"Code macro",
    };
    shapes.push(text(caption, expression));
    if kind == 1 {
        shapes.push(text(b"Y".to_vec(), b"Y"));
        shapes.push(text(b"N".to_vec(), b"N"));
    }
    shapes
}

/// Output pins precede the input pin on the supported block shapes.
fn pin(node: &Node, slot: usize) -> XY {
    let mut paths = node.shapes.iter().filter_map(|s| match s {
        Shape::Path { world, .. } => Some(world),
        Shape::Text { .. } => None,
    });
    let outline = paths.next();
    let p = paths
        .nth(slot)
        .and_then(|path| path.last())
        .or_else(|| outline.and_then(|path| path.first()))
        .unwrap_or(&node.anchors[0]);
    [p.x, p.y]
}

fn segment([x, y]: XY, [x2, y2]: XY) -> Shape {
    path(
        2,
        vec![Point { x: 0, y: 0 }; 2],
        vec![Point { x, y }, Point { x: x2, y: y2 }],
    )
}

pub(super) fn route(source: &Node, branch: u32, destination: &Node) -> Vec<Shape> {
    let right = matches!(source.kind, 1 | 2) && branch == 0;
    let slot = match destination.kind {
        1 | 2 => 2,
        9 => 0,
        _ => 1,
    };
    let [x, y] = pin(source, branch as usize);
    let [u, v] = pin(destination, slot);
    let mut points = vec![[x, y]];
    if v > y && (x != u || right) && (!right || u >= x) {
        let elbow = if right { y } else { y.midpoint(v) };
        points.extend([[x, elbow], [u, elbow]]);
    } else if v <= y || right {
        let row = if right { y } else { y.saturating_add(12) };
        let side = x
            .saturating_add(if right { 20 } else { 110 })
            .max(u.saturating_add(110));
        let entry = v.saturating_sub(12);
        points.extend([[x, row], [side, row], [side, entry], [u, entry]]);
    }
    points.push([u, v]);
    points.dedup();
    let mut result: Vec<_> = points.windows(2).map(|p| segment(p[0], p[1])).collect();
    for dx in [-5, 5] {
        result.push(segment(
            [u, v],
            [u.saturating_add(dx), v.saturating_sub(10)],
        ));
    }
    result
}

// An imported bend can carry its own local geometry or markers. Subdivide a
// new straight segment rather than discarding records when straightening it.
fn subdivide(route: &mut Vec<Shape>, missing: usize) -> io::Result<()> {
    let parts = u32::try_from(missing + 1)
        .map_err(|_| io::Error::other("Too many TFC connector segments."))?;
    for (i, shape) in route.iter().take(route.len() - 2).enumerate() {
        let Shape::Path { world, .. } = shape else {
            continue;
        };
        let [a, b] = world.as_slice() else { continue };
        let distance = a.x.abs_diff(b.x).max(a.y.abs_diff(b.y));
        if distance < parts {
            continue;
        }
        let mut points = vec![[a.x, a.y]];
        for j in 1..parts {
            let d = j * (distance / parts);
            let step = |x: i32, y: i32| match x.cmp(&y) {
                std::cmp::Ordering::Less => x.saturating_add_unsigned(d),
                std::cmp::Ordering::Greater => x.saturating_sub_unsigned(d),
                std::cmp::Ordering::Equal => x,
            };
            points.push([step(a.x, b.x), step(a.y, b.y)]);
        }
        points.push([b.x, b.y]);
        route.splice(i..=i, points.windows(2).map(|p| segment(p[0], p[1])));
        return Ok(());
    }
    Err(io::Error::other(
        "New TFC route is too short to retain custom connector segments.",
    ))
}

fn plain_segment(shape: &Shape) -> bool {
    let Shape::Path {
        kind: 2,
        flag: 1,
        style,
        attributes,
        markers,
        local,
        ..
    } = shape
    else {
        return false;
    };
    *style == [0; 54]
        && *attributes == [0; 19]
        && markers.is_empty()
        && local.len() == 2
        && local.iter().all(|p| p.x == 0 && p.y == 0)
}

/// Keep the original annotations and paths in order, updating only world
/// coordinates. Added elbows inherit style but never duplicate markers.
pub(super) fn reroute(node: &mut Node, mut route: Vec<Shape>) -> io::Result<()> {
    let original = node
        .shapes
        .iter()
        .filter(|s| matches!(s, Shape::Path { .. }))
        .count();
    if original > route.len() {
        if node.shapes.iter().all(plain_segment) {
            node.shapes = route;
            return Ok(());
        }
        let missing = original - route.len();
        subdivide(&mut route, missing)?;
    }
    let shaft = original.saturating_sub(2);
    let insert_at = node
        .shapes
        .iter()
        .enumerate()
        .filter(|(_, s)| matches!(s, Shape::Path { .. }))
        .nth(shaft)
        .map_or(node.shapes.len(), |(i, _)| i);
    let prior = node.shapes[..insert_at].iter().rev().find_map(|s| match s {
        Shape::Path { style, .. } => Some(*style),
        Shape::Text { .. } => None,
    });
    let count = route.len() - original;
    if count > 0 {
        let mut extra = route[shaft..shaft + count].to_vec();
        for p in &mut extra {
            if let (Shape::Path { style, .. }, Some(old)) = (p, prior) {
                *style = old;
            }
        }
        node.shapes.splice(insert_at..insert_at, extra);
    }
    let paths = node
        .shapes
        .iter_mut()
        .filter(|s| matches!(s, Shape::Path { .. }));
    for (s, r) in paths.zip(route) {
        if let (Shape::Path { world, .. }, Shape::Path { world: new, .. }) = (s, r) {
            *world = new;
        }
    }
    Ok(())
}
