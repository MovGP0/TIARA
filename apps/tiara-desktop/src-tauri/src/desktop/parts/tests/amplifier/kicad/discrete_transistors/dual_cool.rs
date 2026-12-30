use super::super::{Asset, Path, files};
use tiara_parts::Pad;

const TOL: f64 = 1e-6;

type Point = [f64; 2];
// Left, top, right and bottom edges.
type Rect = [f64; 4];
// Pad number, and the rectangles that together make up its copper.
type Land = (&'static str, &'static [Rect]);
// Columns, rows and size of a group of stencil apertures.
type Grid = (&'static [f64], &'static [f64], Point);

struct Package {
    name: &'static str,
    // Gate 1, source 2 and drain 3. The drain comes last. Its first rectangle
    // is the exposed pad and its last four are the lead fingers.
    lands: &'static [Land],
    paste: [Grid; 3],
    // The upper keepout. The lower one is its mirror image.
    keepout: &'static [Rect],
    copper_pour: &'static str,
    body_half_width: f64,
}

const LEAD_ROWS: [f64; 4] = [-3.0, -1.0, 1.0, 3.0];
const TAB_ROWS: [f64; 4] = [-2.55, -0.85, 0.85, 2.55];

const PACKAGES: [Package; 2] = [
    Package {
        name: "ONSemi_TDFNW-8_507AR_8.3x8.4mm_P2mm",
        lands: &[
            ("1", &[[-4.71, -3.625, -3.44, -2.375]]),
            ("2", &[[-4.71, -1.625, -3.44, -0.375]]),
            ("2", &[[-4.71, 0.375, -3.44, 1.625]]),
            ("2", &[[-4.71, 2.375, -3.44, 3.625]]),
            (
                "3",
                &[
                    [-1.94, -3.5, 3.38, 3.5],
                    [3.38, -3.625, 3.56, 3.625],
                    [3.56, -3.625, 4.71, -2.375],
                    [3.56, -1.625, 4.71, -0.375],
                    [3.56, 0.375, 4.71, 1.625],
                    [3.56, 2.375, 4.71, 3.625],
                ],
            ),
        ],
        paste: [
            (&[-4.075], &LEAD_ROWS, [1.17, 1.15]),
            (&[4.135], &LEAD_ROWS, [0.95, 1.05]),
            (&[-0.94, 0.81, 2.56], &TAB_ROWS, [1.45, 1.4]),
        ],
        keepout: &[[-1.94, -4.05, 3.38, -3.5], [3.38, -4.05, 3.56, -3.625]],
        copper_pour: "not_allowed",
        body_half_width: 3.95,
    },
    Package {
        name: "ONSemi_PQFN-8_483AQ_8x8mm_P2mm",
        lands: &[
            ("1", &[[-4.5, -3.55, -3.375, -2.45]]),
            (
                "2",
                &[
                    [-3.855, -1.55, -3.375, 3.55],
                    [-4.5, -1.55, -3.855, -0.45],
                    [-4.5, 0.45, -3.855, 1.55],
                    [-4.5, 2.45, -3.855, 3.55],
                ],
            ),
            (
                "3",
                &[
                    [-1.83, -3.45, 3.4, 3.45],
                    [3.4, -3.55, 4.5, -2.45],
                    [3.4, -1.55, 4.5, -0.45],
                    [3.4, 0.45, 4.5, 1.55],
                    [3.4, 2.45, 4.5, 3.55],
                ],
            ),
        ],
        paste: [
            (&[-3.9375], &LEAD_ROWS, [1.025, 1.0]),
            (&[3.95], &LEAD_ROWS, [1.0, 1.0]),
            (&[-0.915, 0.785, 2.485], &TAB_ROWS, [1.35, 1.4]),
        ],
        keepout: &[[-1.83, -4.05, 3.4, -3.45]],
        copper_pour: "allowed",
        body_half_width: 4.0,
    },
];

// The parsed pads, and the normalised text for custom outlines, graphics and
// zones.
fn load(name: &str) -> Result<(Vec<Pad>, String), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/TIARA.pretty")
        .join(format!("{name}.kicad_mod"));
    let items = files::load(&path, None)?;
    let Asset::Footprint(model) = &items.first().ok_or("missing footprint")?.asset else {
        return Err(format!("{name} is not a footprint"));
    };
    let text = std::fs::read_to_string(&path).map_err(|error| format!("{name}: {error}"))?;
    Ok((model.pads.clone(), normalise(&text)))
}

// One space between tokens and none before a closing parenthesis, whatever
// the layout of the file.
fn normalise(text: &str) -> String {
    text.replace('(', " (")
        .replace(')', ") ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace(" )", ")")
}

// Every "(key ...)" expression, up to its matching parenthesis.
fn blocks<'a>(text: &'a str, key: &str) -> Vec<&'a str> {
    let opening = format!("({key} ");
    text.match_indices(opening.as_str())
        .map(|(start, _)| {
            let rest = &text[start..];
            let mut depth = 0_i32;
            let end = rest.find(|character: char| {
                match character {
                    '(' => depth += 1,
                    ')' => depth -= 1,
                    _ => {}
                }
                depth == 0
            });
            end.map_or(rest, |end| &rest[..=end])
        })
        .collect()
}

// The only expression of this kind that contains the marker.
fn only_block<'a>(text: &'a str, key: &str, marker: &str) -> Result<&'a str, String> {
    let mut found = blocks(text, key)
        .into_iter()
        .filter(|block| block.contains(marker));
    match (found.next(), found.next()) {
        (Some(block), None) => Ok(block),
        _ => Err(format!("{key} with {marker} must occur once")),
    }
}

// Reads the numbers before the next closing parenthesis.
fn values<const N: usize>(text: &str) -> Option<[f64; N]> {
    let (body, _) = text.split_once(')')?;
    body.split_ascii_whitespace()
        .map(|value| value.parse::<f64>().ok())
        .collect::<Option<Vec<_>>>()?
        .try_into()
        .ok()
}

fn numbers<const N: usize>(block: &str, key: &str) -> Result<[f64; N], String> {
    block
        .split_once(&format!("({key} "))
        .and_then(|(_, rest)| values(rest))
        .ok_or_else(|| format!("missing or invalid {key}"))
}

fn polygon(block: &str) -> Result<Vec<Point>, String> {
    block
        .split("(xy ")
        .skip(1)
        .map(values::<2>)
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| "invalid polygon".to_owned())
}

fn near<const N: usize>(left: [f64; N], right: [f64; N]) -> bool {
    left.iter()
        .zip(right)
        .all(|(left, right)| (left - right).abs() < TOL)
}

const fn edges([x, y]: Point, [width, height]: Point) -> Rect {
    [
        x - width / 2.0,
        y - height / 2.0,
        x + width / 2.0,
        y + height / 2.0,
    ]
}

const fn pad_edges(pad: &Pad) -> Rect {
    edges(pad.position_mm, pad.size_mm)
}

const fn grow([left, top, right, bottom]: Rect, by: f64) -> Rect {
    [left - by, top - by, right + by, bottom + by]
}

const fn mirror([left, top, right, bottom]: Rect) -> Rect {
    [left, -bottom, right, -top]
}

const fn rect_area([left, top, right, bottom]: Rect) -> f64 {
    (right - left) * (bottom - top)
}

fn inside(inner: Rect, outer: Rect) -> bool {
    inner[0] >= outer[0] - TOL
        && inner[1] >= outer[1] - TOL
        && inner[2] <= outer[2] + TOL
        && inner[3] <= outer[3] + TOL
}

// The larger axis gap between two rectangles, negative when they overlap.
fn gap(first: Rect, second: Rect) -> f64 {
    let across = (second[0] - first[2]).max(first[0] - second[2]);
    let down = (second[1] - first[3]).max(first[1] - second[3]);
    across.max(down)
}

fn sides(points: &[Point]) -> impl Iterator<Item = (Point, Point)> {
    points
        .iter()
        .copied()
        .zip(points.iter().copied().cycle().skip(1))
}

fn area(points: &[Point]) -> f64 {
    let doubled: f64 = sides(points)
        .map(|(from, to)| from[0].mul_add(to[1], -(to[0] * from[1])))
        .sum();
    doubled.abs() / 2.0
}

// Whether a right-angled outline contains a rectangle: its centre lies inside
// and no side of the outline cuts through it.
fn covers(points: &[Point], rect: Rect) -> bool {
    let x = f64::midpoint(rect[0], rect[2]);
    let y = f64::midpoint(rect[1], rect[3]);
    let crossings = sides(points)
        .filter(|(from, to)| (from[1] > y) != (to[1] > y) && from[0] > x)
        .count();
    let uncut = sides(points).all(|(from, to)| {
        let side = [
            from[0].min(to[0]),
            from[1].min(to[1]),
            from[0].max(to[0]),
            from[1].max(to[1]),
        ];
        gap(side, rect) > -TOL
    });
    crossings % 2 == 1 && uncut
}

// The rectangles do not overlap, so an outline that covers them all and has
// their total area is exactly their union.
fn is_union(points: &[Point], rects: &[Rect]) -> bool {
    let total: f64 = rects.iter().map(|rect| rect_area(*rect)).sum();
    (area(points) - total).abs() < TOL && rects.iter().all(|rect| covers(points, *rect))
}

fn on_layer(pad: &Pad, layer: &str) -> bool {
    pad.layers.iter().any(|found| found.as_str() == layer)
}

fn exactly_on(pad: &Pad, layers: &[&str]) -> bool {
    pad.layers.len() == layers.len() && layers.iter().all(|layer| on_layer(pad, layer))
}

fn layer_pads<'a>(pads: &'a [Pad], layer: &str) -> Vec<&'a Pad> {
    pads.iter().filter(|pad| on_layer(pad, layer)).collect()
}

// The copper outline of a land in footprint coordinates.
fn outline(pad: &Pad, text: &str) -> Result<Vec<Point>, String> {
    if pad.shape == "rect" {
        let [left, top, right, bottom] = pad_edges(pad);
        return Ok(vec![
            [left, top],
            [right, top],
            [right, bottom],
            [left, bottom],
        ]);
    }
    assert_eq!(pad.shape, "custom", "pad {} shape", pad.number);
    let block = only_block(text, "pad", &format!("(pad \"{}\" smd custom", pad.number))?;
    assert_eq!(block.matches("(gr_").count(), 1, "one copper primitive");
    assert!(block.contains("(gr_poly ") && block.contains("(fill yes)"));
    assert!(block.contains("(anchor rect)"));
    assert!(near(numbers::<1>(block, "width")?, [0.0]), "outline width");

    let [x, y] = numbers::<2>(block, "at")?;
    let points: Vec<Point> = polygon(block)?
        .into_iter()
        .map(|[across, down]| [x + across, y + down])
        .collect();
    let anchor = edges([x, y], numbers::<2>(block, "size")?);
    assert!(covers(&points, anchor), "anchor must not add copper");
    Ok(points)
}

fn copper<'a>(pads: &'a [Pad], text: &str) -> Result<Vec<(&'a Pad, Vec<Point>)>, String> {
    layer_pads(pads, "F.Cu")
        .into_iter()
        .map(|pad| Ok((pad, outline(pad, text)?)))
        .collect()
}

fn expected_paste(package: &Package) -> Vec<Rect> {
    package
        .paste
        .iter()
        .flat_map(|&(columns, rows, size)| {
            columns
                .iter()
                .flat_map(move |&x| rows.iter().map(move |&y| edges([x, y], size)))
        })
        .collect()
}

#[test]
fn dual_cool_lands_keep_gate_source_and_drain_numbers() -> Result<(), String> {
    for package in &PACKAGES {
        let name = package.name;
        let (pads, text) = load(name)?;
        let lands = copper(&pads, &text)?;
        assert_eq!(lands.len(), package.lands.len(), "{name} land count");
        for &(number, rects) in package.lands {
            let matches = lands
                .iter()
                .filter(|(pad, points)| pad.number == number && is_union(points, rects))
                .count();
            assert_eq!(matches, 1, "{name} pad {number} at {:?}", rects.first());
        }
        for pad in &pads {
            assert_eq!(pad.kind, "smd", "{name}");
            assert!(pad.drill_mm.is_none(), "{name} drill");
            assert!(pad.angle.abs() < TOL, "{name} pad angle");
            assert!(near(pad.offset_mm, [0.0; 2]), "{name} pad offset");
        }
        assert!(text.contains("(duplicate_pad_numbers_are_jumpers no)"));
    }
    Ok(())
}

#[test]
fn dual_cool_mask_openings_match_the_copper() -> Result<(), String> {
    for package in &PACKAGES {
        let name = package.name;
        let (pads, text) = load(name)?;
        // Copper and mask share each numbered pad, with no expansion override.
        // Every other pad is a stencil aperture.
        for pad in &pads {
            let layers: &[&str] = if pad.number.is_empty() {
                &["F.Paste"]
            } else {
                &["F.Cu", "F.Mask"]
            };
            assert!(
                exactly_on(pad, layers),
                "{name} pad {:?} layers",
                pad.number
            );
        }
        assert_eq!(layer_pads(&pads, "F.Mask").len(), package.lands.len());
        assert!(!text.contains("(solder_"), "{name} mask or paste override");
    }
    Ok(())
}

#[test]
fn dual_cool_paste_stays_on_its_land_without_overlap() -> Result<(), String> {
    for package in &PACKAGES {
        let name = package.name;
        let (pads, text) = load(name)?;
        let paste = layer_pads(&pads, "F.Paste");
        let expected = expected_paste(package);
        assert_eq!(paste.len(), expected.len(), "{name} aperture count");
        for rect in expected {
            let matches = paste
                .iter()
                .filter(|pad| near(pad_edges(pad), rect))
                .count();
            assert_eq!(matches, 1, "{name} aperture {rect:?}");
        }
        for (index, one) in paste.iter().enumerate() {
            assert_eq!(one.shape, "roundrect", "{name} aperture shape");
            assert!(
                one.corner_radius_mm.is_some_and(|r| (r - 0.1).abs() < TOL),
                "{name} aperture radius"
            );
            for other in paste.iter().skip(index + 1) {
                let web = gap(pad_edges(one), pad_edges(other));
                assert!(web >= 0.25 - TOL, "{name} stencil web {web}");
            }
        }

        // One aperture per gate and source lead, and 16 on the drain, each at
        // least 0.05 mm inside the copper.
        let lands = copper(&pads, &text)?;
        for (number, wanted) in [("1", 1), ("2", 3), ("3", 16)] {
            let count = paste
                .iter()
                .filter(|aperture| {
                    let rect = grow(pad_edges(aperture), 0.05);
                    lands
                        .iter()
                        .any(|(pad, points)| pad.number == number && covers(points, rect))
                })
                .count();
            assert_eq!(count, wanted, "{name} apertures on pad {number}");
        }
    }
    Ok(())
}

#[test]
fn dual_cool_drain_paste_covers_the_exposed_pad_and_four_fingers() -> Result<(), String> {
    for package in &PACKAGES {
        let name = package.name;
        let (pads, text) = load(name)?;
        let paste: Vec<Rect> = layer_pads(&pads, "F.Paste")
            .into_iter()
            .map(pad_edges)
            .collect();
        let Some(&("3", rects)) = package.lands.last() else {
            return Err(format!("{name}: the drain must be the last land"));
        };
        let count = |land: Rect| paste.iter().filter(|rect| inside(**rect, land)).count();
        let tab = rects.first().ok_or("missing exposed pad")?;
        assert_eq!(count(*tab), 12, "{name} exposed pad apertures");
        for finger in rects.iter().rev().take(4) {
            assert_eq!(count(*finger), 1, "{name} drain finger {finger:?}");
        }

        // Each aperture has four corners of radius 0.1 mm.
        let rounding = (4.0 - std::f64::consts::PI) * 0.1_f64.powi(2);
        let lands = copper(&pads, &text)?;
        let (_, drain) = lands
            .iter()
            .find(|(pad, _)| pad.number == "3")
            .ok_or("missing drain")?;
        let printed: f64 = paste
            .iter()
            .filter(|rect| covers(drain, **rect))
            .map(|rect| rect_area(*rect) - rounding)
            .sum();
        let percent = 100.0 * printed / area(drain);
        assert!(
            (60.0..=70.0).contains(&percent),
            "{name} drain coverage {percent}"
        );
    }
    Ok(())
}

#[test]
fn dual_cool_markings_show_the_gate_corner() -> Result<(), String> {
    for package in &PACKAGES {
        let name = package.name;
        let (pads, text) = load(name)?;
        let gate = pads
            .iter()
            .find(|pad| pad.number == "1")
            .ok_or("missing gate")?;
        let [left, top, right, _] = pad_edges(gate);
        assert!(right < 0.0 && top < 0.0, "{name} gate is at the upper left");

        // The silkscreen triangle points down at the gate, clear of its mask.
        let marker = only_block(&text, "fp_poly", "(layer \"F.SilkS\")")?;
        let [line] = numbers::<1>(marker, "width")?;
        let points = polygon(marker)?;
        assert_eq!(points.len(), 3, "{name} marker");
        let tip = points
            .iter()
            .copied()
            .max_by(|one, other| one[1].total_cmp(&other[1]))
            .ok_or("missing marker tip")?;
        assert!(left < tip[0] && tip[0] < right, "{name} marker tip {tip:?}");
        assert!(tip[1] + line / 2.0 < top, "{name} marker touches the gate");

        // The body outline has a 1 mm chamfer at the same corner.
        let half = package.body_half_width;
        let expected = [
            [1.0 - half, -4.0],
            [half, -4.0],
            [half, 4.0],
            [-half, 4.0],
            [-half, -3.0],
        ];
        let body = polygon(only_block(&text, "fp_poly", "(layer \"F.Fab\")")?)?;
        assert_eq!(body.len(), expected.len(), "{name} body outline");
        for (point, wanted) in body.iter().zip(expected) {
            assert!(
                near(*point, wanted),
                "{name} body {point:?}, not {wanted:?}"
            );
        }
    }
    Ok(())
}

#[test]
fn dual_cool_keepouts_flank_the_exposed_pad() -> Result<(), String> {
    for package in &PACKAGES {
        let name = package.name;
        let (_, text) = load(name)?;
        let zones = blocks(&text, "zone");
        assert_eq!(zones.len(), 2, "{name} zones");
        let rules = format!(
            "(keepout (tracks not_allowed) (vias not_allowed) (pads allowed) \
             (copperpour {}) (footprints allowed))",
            package.copper_pour
        );
        let mut outlines = Vec::new();
        for zone in zones {
            assert!(zone.contains("(layer \"F.Cu\")"), "{name} keepout layer");
            assert!(zone.contains(&rules), "{name} keepout rules");
            outlines.push(polygon(zone)?);
        }

        let upper = package.keepout.to_vec();
        let lower: Vec<Rect> = upper.iter().map(|rect| mirror(*rect)).collect();
        for rects in [upper, lower] {
            let matches = outlines
                .iter()
                .filter(|points| is_union(points, &rects))
                .count();
            assert_eq!(matches, 1, "{name} keepout {rects:?}");
            // Keepouts may touch the lands but not overlap them.
            for land in package.lands.iter().flat_map(|(_, land)| land.iter()) {
                assert!(
                    rects.iter().all(|rect| gap(*rect, *land) > -TOL),
                    "{name} keepout overlaps {land:?}"
                );
            }
        }
    }
    Ok(())
}
