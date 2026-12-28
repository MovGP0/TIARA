//! Project the electrical contents on separate, non-overlapping areas of
//! a draft. Only instance-qualified names cross between those areas.
use super::{
    parts,
    reader::{At, Instance, Scope, Symbol},
};
use std::collections::{BTreeMap, BTreeSet};
use tiara_circuit::{
    device_catalogue::{Identity, Symbol as Body},
    schematic_document::{
        Document, Point, Rotation,
        kicad_project::{Placement, Project},
    },
};
use tiara_parts::drawing::PowerScope;

struct Names {
    prefix: String,
    global: BTreeSet<String>,
    ports: BTreeSet<String>,
}
impl Names {
    fn new(prefix: String, sheet: &Instance) -> Result<Self, String> {
        let mut global = BTreeSet::new();
        let mut ports = BTreeSet::new();
        for label in &sheet.labels {
            match &label.scope {
                Scope::Global => {
                    global.insert(label.name.clone());
                }
                Scope::Port(path) if path == &sheet.path => {
                    ports.insert(label.name.clone());
                }
                _ => {}
            }
        }
        for placed in &sheet.symbols {
            if placed.component.power == Some(PowerScope::Global) {
                global.insert(placed.component.field("Value").to_owned());
            }
            if placed
                .component
                .pins
                .iter()
                .any(|p| p.hidden && p.electrical == "power_in" && p.name.starts_with('/'))
            {
                return Err(
                    "Supply names beginning with / would conflict with local labels.".into(),
                );
            }
        }
        if global
            .iter()
            .any(|s| s.starts_with('/') || s.trim().is_empty() || s.contains("${"))
        {
            return Err("A global label or power name is unresolved or starts with the local path prefix /.".into());
        }
        Ok(Self {
            prefix,
            global,
            ports,
        })
    }
    fn local(&self, name: &str) -> String {
        format!("{}/{}", self.prefix, segment(name))
    }
    fn resolve(&self, name: &str) -> String {
        if self.global.contains(name) {
            name.to_owned()
        } else {
            self.local(name)
        }
    }
}

// Escape separators in both titles and label text, so a signal called
// "ADC/IN" can never address an unrelated nested sheet.
fn segment(text: &str) -> String {
    text.replace('%', "%25").replace('/', "%2F")
}

pub(super) fn assemble(
    instances: Vec<Instance>,
    notes: &mut Vec<String>,
) -> Result<Document, String> {
    let mut names: BTreeMap<String, Names> = BTreeMap::new();
    let mut paths = BTreeSet::new();
    for sheet in &instances {
        let prefix = match sheet.path.rsplit_once('/') {
            Some(("", _)) | None => String::new(),
            Some((parent, _)) => {
                let parent = names.get(parent).ok_or("Missing parent sheet.")?;
                format!("{}/{}", parent.prefix, segment(&sheet.title))
            }
        };
        if prefix.len() > 1024 || !paths.insert(prefix.clone()) {
            return Err(format!(
                "Duplicate or excessively long sheet path {prefix}. Give sibling sheets distinct names."
            ));
        }
        names.insert(sheet.path.clone(), Names::new(prefix, sheet)?);
    }
    let mut project = Project::default();
    let mut references = BTreeSet::new();
    let mut x = 10;
    let mut budget = WireBudget {
        checks: 5_000_000,
        segments: 100_000,
    };
    for sheet in instances {
        let own = &names[&sheet.path];
        let title = if own.prefix.is_empty() {
            format!("/  {}", sheet.title)
        } else {
            own.prefix.clone()
        };
        notes.extend(
            sheet
                .notes
                .iter()
                .map(|message| format!("{title}: {message}")),
        );
        x = tile(
            &mut project,
            sheet,
            &names,
            &mut references,
            x,
            &title,
            &mut budget,
        )
        .map_err(|why| format!("{title}: {why}"))?;
    }
    project.finish()
}

struct Prepared {
    identity: Identity,
    reference: String,
    at: At,
    rotation: Rotation,
    mirrored: bool,
    local_alias: Option<String>,
    grid: Option<i64>,
    radius: i32,
}

fn prepare(symbol: Symbol, own: &Names) -> Result<Prepared, String> {
    let Symbol {
        library,
        mut component,
        reference,
        at,
        unit,
        style,
        angle,
        mirror,
    } = symbol;
    let mut local_alias = None;
    if component.power == Some(PowerScope::Local) {
        let value = component
            .fields
            .iter_mut()
            .find(|f| f.name == "Value")
            .ok_or("Missing local supply name.")?;
        if value.value.trim().is_empty() || value.value.contains("${") {
            return Err("Unresolved local power name.".into());
        }
        if own.global.contains(&value.value) {
            local_alias = Some(value.value.clone());
        }
        value.value = own.local(&value.value);
    }
    let identity = parts::embedded_placement(&library, component, unit, style)?.identity();
    let Body::Library {
        drawing: Some(body),
        ..
    } = &identity.symbol
    else {
        return Err("Missing symbol drawing.".into());
    };
    let radius = body
        .pins
        .iter()
        .flat_map(|p| p.position_nm)
        .map(|p| (p / body.grid_nm).abs())
        .max()
        .unwrap_or_default();
    let grid = (radius > 0).then_some(i64::from(body.grid_nm));
    // KiCad stores a counter-clockwise turn followed by a sheet-axis
    // reflection. TIARA reflects X before its clockwise turn.
    let turns = usize::from(angle / 90);
    let mirrored = mirror.is_some();
    let rotation = Rotation::ALL[match mirror.as_deref() {
        Some("x") => (turns + 2) % 4,
        Some("y") => turns % 4,
        _ => (4 - turns % 4) % 4,
    }];
    Ok(Prepared {
        identity,
        reference,
        at,
        rotation,
        mirrored,
        local_alias,
        grid,
        radius,
    })
}

struct Grid {
    origin: At,
    x: i32,
    step: i64,
}
impl Grid {
    fn point(&self, at: At) -> Result<Point, String> {
        let scale = |v: i64, origin: i64| {
            let delta = v.checked_sub(origin).ok_or("KiCad coordinates overflow.")?;
            if delta % self.step != 0 {
                return Err(
                    "A wire, label or component lies off the common symbol grid. Align electrical anchors before importing.",
                );
            }
            i32::try_from(delta / self.step)
                .ok()
                .filter(|d| (0..=1_000_000).contains(d))
                .ok_or("KiCad sheet dimensions exceed the supported grid.")
        };
        Ok(Point::new(
            self.x + scale(at[0], self.origin[0])?,
            10 + scale(at[1], self.origin[1])?,
        ))
    }

    fn fit(sheet: &Instance, placed: &[Prepared], left: i32) -> Result<(Self, i32), String> {
        let steps: BTreeSet<_> = placed.iter().filter_map(|s| s.grid).collect();
        if steps.len() > 1 {
            return Err(
                "These symbols require different pin grids. No terminals were rounded.".into(),
            );
        }
        let mut points = placed
            .iter()
            .map(|s| s.at)
            .chain(sheet.wires.iter().flat_map(|&ends| <[At; 2]>::from(ends)))
            .chain(sheet.labels.iter().map(|l| l.at))
            .chain(sheet.junctions.iter().copied());
        let mut min = points.next().unwrap_or_default();
        let mut right = min[0];
        for [x, y] in points {
            min = [x.min(min[0]), y.min(min[1])];
            right = right.max(x);
        }
        let margin = placed.iter().map(|p| p.radius).max().unwrap_or_default() + 8;
        let grid = Self {
            origin: min,
            x: left + margin,
            step: steps.first().copied().unwrap_or(1_270_000),
        };
        let end = grid.point([right, min[1]])?.x + margin;
        if end > 1_000_000 {
            return Err("KiCad project exceeds the supported sheet size.".into());
        }
        Ok((grid, end.max(left + 40)))
    }
}

fn tile(
    project: &mut Project,
    mut sheet: Instance,
    names: &BTreeMap<String, Names>,
    references: &mut BTreeSet<(String, u16)>,
    left: i32,
    title: &str,
    budget: &mut WireBudget,
) -> Result<i32, String> {
    let own = &names[&sheet.path];
    let mut placed = Vec::new();
    for symbol in std::mem::take(&mut sheet.symbols) {
        let name = symbol.reference.clone();
        if symbol.component.power.is_none()
            && !references.insert((name.to_ascii_uppercase(), symbol.unit))
        {
            return Err(format!(
                "Duplicate reference {name}. Annotate each sheet instance first."
            ));
        }
        placed.push(prepare(symbol, own).map_err(|why| format!("{name}: {why}"))?);
    }
    let (grid, next) = Grid::fit(&sheet, &placed, left)?;
    if names.len() > 1 {
        project.title(Point::new(left, 2), title.to_owned());
    }
    for item in placed {
        let at = grid.point(item.at)?;
        project.place(Placement {
            identity: item.identity,
            reference: item.reference,
            at,
            rotation: item.rotation,
            mirrored: item.mirrored,
        })?;
        if let Some(name) = item.local_alias {
            project.label(at, &name)?;
        }
    }
    wires(project, &sheet, &grid, budget)?;
    for label in sheet.labels {
        let target = match label.scope {
            Scope::Port(path) => {
                let def = names.get(&path).ok_or("Unknown child instance.")?;
                if !def.ports.contains(&label.name) {
                    return Err(format!(
                        "Missing hierarchical label {} on {path}.",
                        label.name
                    ));
                }
                def
            }
            _ => own,
        };
        project.label(grid.point(label.at)?, &target.resolve(&label.name))?;
    }
    Ok(next)
}

struct WireBudget {
    checks: usize,
    segments: usize,
}

impl WireBudget {
    fn emit(&mut self, project: &mut Project, a: Point, b: Point) -> Result<(), String> {
        self.segments = self
            .segments
            .checked_sub(1)
            .ok_or("Over 100,000 wire segments after splitting at junctions.")?;
        project.wire(a, b);
        Ok(())
    }
}

// Crossing wire interiors have no electrical contact unless KiCad explicitly
// placed a junction. Split segments at those sites before attaching labels.
fn wires(
    project: &mut Project,
    sheet: &Instance,
    grid: &Grid,
    budget: &mut WireBudget,
) -> Result<(), String> {
    let junctions = sheet
        .junctions
        .iter()
        .map(|at| grid.point(*at))
        .collect::<Result<BTreeSet<_>, _>>()?;
    let mut cuts = junctions.clone();
    for label in &sheet.labels {
        cuts.insert(grid.point(label.at)?);
    }
    let mut interiors = BTreeSet::new();
    for &(a, b) in &sheet.wires {
        let (a, b) = (grid.point(a)?, grid.point(b)?);
        let (lo, hi) = (a.min(b), a.max(b));
        let mut prev = lo;
        for &at in cuts.range(lo..hi) {
            budget.checks = budget
                .checks
                .checked_sub(1)
                .ok_or("Too many candidate wire crossings.")?;
            if at == lo
                || i64::from(at.x - lo.x) * i64::from(hi.y - lo.y)
                    != i64::from(at.y - lo.y) * i64::from(hi.x - lo.x)
            {
                continue;
            }
            if !junctions.contains(&at) && !interiors.insert(at) {
                return Err("A label lies on a wire crossing without a junction.".into());
            }
            budget.emit(project, prev, at)?;
            prev = at;
        }
        budget.emit(project, prev, hi)?;
    }
    Ok(())
}
