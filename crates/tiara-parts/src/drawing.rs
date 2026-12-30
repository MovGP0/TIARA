//! Symbol-local drawing data shared by the library preview and saved units.
use crate::Terminal;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub type Point = [i32; 2];
pub type Color = [u8; 4];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Artwork {
    pub graphics: Vec<Graphic>,
    pub show_names: bool,
    pub show_numbers: bool,
    pub name_offset_nm: i32,
}

impl Default for Artwork {
    fn default() -> Self {
        Self {
            graphics: Vec::new(),
            show_names: true,
            show_numbers: true,
            name_offset_nm: 508_000,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Graphic {
    pub unit: u16,
    pub style: u16,
    pub stroke: Stroke,
    pub fill: Fill,
    pub geometry: Geometry,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stroke {
    pub width_nm: i32,
    pub pattern: String,
    pub color: Option<Color>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Fill {
    None,
    Outline,
    Background,
    Color { rgba: Color },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Geometry {
    Rectangle {
        start: Point,
        end: Point,
    },
    Circle {
        center: Point,
        radius_nm: i32,
    },
    Arc {
        start: Point,
        mid: Point,
        end: Point,
    },
    Polyline {
        points: Vec<Point>,
    },
    Bezier {
        points: [Point; 4],
    },
    Text {
        label: Box<Label>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Label {
    pub value: String,
    pub at: Point,
    pub angle: i32,
    /// `KiCad` stores font height before width.
    pub size_nm: Point,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thickness_nm: Option<i32>,
    pub face: Option<String>,
    pub bold: bool,
    pub italic: bool,
    pub justify: Vec<String>,
    pub color: Option<Color>,
    pub box_size: Option<Point>,
    pub margins: [i32; 4],
}

/// Only designated power symbols name a network by the placed value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PowerScope {
    Global,
    Local,
}

/// Ordered by ERC priority. A group can also expose one passive pad across units.
pub type PackageBonds = Vec<Vec<(u16, String)>>;

/// Instance IDs are local to a sheet. The original unit may have been deleted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Package {
    pub instance: u32,
    /// Empty for a physical package with electrically independent units.
    pub bonds: PackageBonds,
}

/// Self-contained unit. No references to the original library are needed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Drawing {
    pub style: u16,
    pub style_name: String,
    pub grid_nm: i32,
    pub pins: Vec<Terminal>,
    /// Implicit inputs have a pad identity but no physical connection point.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub supplies: Vec<Terminal>,
    /// Each group belongs to this instance. Its first pad represents the ERC endpoint.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bonds: Vec<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<Package>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power: Option<PowerScope>,
    pub artwork: Artwork,
}

impl Drawing {
    /// A shared contact repeats one physical number on different units.
    #[must_use]
    pub fn has_shared_pads(&self) -> bool {
        self.package.as_ref().is_some_and(|package| {
            package
                .bonds
                .iter()
                .any(|g| matches!(g.as_slice(), [a, b, ..] if a.1 == b.1))
        })
    }

    /// Resolve a physical pad, including supplies without a drawn endpoint.
    #[must_use]
    pub fn terminal(&self, number: &str) -> Option<&Terminal> {
        self.pins
            .iter()
            .chain(&self.supplies)
            .find(|p| p.number == number)
    }

    /// Group wire sites by physical pad. Distinct passive sites are safe only
    /// when they describe the same fixed terminal. Stacks and package bonds
    /// have their own connection semantics and cannot disambiguate aliases.
    #[must_use]
    pub fn repeated_pads(&self) -> Option<BTreeSet<&str>> {
        let repeated = repeated_pads(&self.pins, &self.supplies, &self.bonds)?;
        (repeated.is_empty() || (self.package.is_none() && self.power.is_none()))
            .then_some(repeated)
    }

    /// A one-pad device may expose the same passive contact at several sites.
    #[must_use]
    pub fn has_common_pad(&self) -> bool {
        matches!(self.pins.as_slice(), [first, _, ..] if self.pins.iter().all(|p| p.number == first.number))
            && self.repeated_pads().is_some()
    }

    /// A stack retains every source pad but occupies one physical endpoint.
    #[must_use]
    pub fn has_stacks(&self) -> bool {
        has_stacks(&self.pins)
    }

    /// The first visible pad represents the lead for electrical rules.
    /// Implicit supplies are outside the physical pin list.
    #[must_use]
    pub fn is_stack_companion(&self, number: &str) -> bool {
        let Some(pad) = self.pins.iter().find(|pin| pin.number == number) else {
            return false;
        };
        pad.hidden
            || self
                .pins
                .iter()
                .find(|pin| !pin.hidden && pin.position_nm == pad.position_nm)
                .is_some_and(|pin| pin.number != number)
    }

    /// Source pad positions on hidden supplies are deliberately never projected.
    #[must_use]
    pub fn valid_connections(&self) -> bool {
        self.pins.len() + self.supplies.len() <= MAX_GRID_PINS
            && grid_nm(&self.pins) == Some(self.grid_nm)
            && self.valid_bonds()
            && self.repeated_pads().is_some()
            && (self.power.is_none()
                || (self.supplies.is_empty()
                    && matches!(self.pins.as_slice(), [p]
                    if !p.hidden && p.functions.is_empty() && matches!(p.electrical.as_str(), "power_in" | "power_out"))))
            && self.supplies.iter().all(|p| {
                p.hidden
                    && p.electrical == "power_in"
                    && p.functions.is_empty()
                    && p.valid_function()
                    && !p.show_stack_numbers
                    && matches!(p.angle, 0 | 90 | 180 | 270)
                    && valid_supply_name(&p.name)
            })
    }

    /// Stacks may join units only if every member is itself a shared passive pad.
    #[must_use]
    pub fn valid_package(&self, unit: u16) -> bool {
        let Some(package) = &self.package else {
            return true;
        };
        if package.bonds.is_empty() {
            // These units share only a physical enclosure. A terminal common
            // to several units needs an explicit connection definition.
            return self.power.is_none()
                && unit != 0
                && !self.pins.is_empty()
                && self
                    .pins
                    .iter()
                    .chain(&self.supplies)
                    .all(|p| p.unit == unit);
        }
        let mut used = BTreeSet::new();
        let shared_pads: BTreeSet<_> = package
            .bonds
            .iter()
            .filter_map(|group| {
                let (_, pad) = group.first()?;
                (group.iter().all(|(_, id)| id == pad)
                    && group.iter().any(|(owner, _)| *owner == unit))
                .then_some(pad)
            })
            .collect();
        let mut participates = false;
        let valid = package.bonds.iter().all(|group| {
            let Some((_, first)) = group.first() else {
                return false;
            };
            let shared = group.iter().all(|(_, id)| id == first);
            let owns_shared = shared && shared_pads.contains(first);
            let mut owners = BTreeSet::new();
            group.len() >= 2
                && group.iter().enumerate().all(|(index, (owner, pad))| {
                    if *owner == 0
                        || !owners.insert(owner)
                        || ((!shared || index == 0) && !used.insert(pad))
                        || pad.trim().is_empty()
                        || pad.chars().count() > 128
                        || pad.chars().any(char::is_control)
                        || self.bonds.iter().flatten().any(|id| id == pad)
                    {
                        return false;
                    }
                    if *owner != unit {
                        return owns_shared || self.terminal(pad).is_none();
                    }
                    participates = true;
                    self.pins
                        .iter()
                        .find(|p| p.number == *pad)
                        .is_some_and(|p| {
                            (p.unit == unit || (shared && p.unit == 0))
                                && !p.hidden
                                && p.functions.is_empty()
                                && ((!shared && p.electrical == "power_in")
                                    || ((shared || index != 0) && p.electrical == "passive"))
                                && self
                                    .pins
                                    .iter()
                                    .filter(|q| q.position_nm == p.position_nm)
                                    .all(|q| {
                                        q.number == p.number
                                            || (shared && shared_pads.contains(&q.number))
                                    })
                        })
                })
        });
        valid && participates && self.power.is_none()
    }

    fn valid_bonds(&self) -> bool {
        let mut used = BTreeSet::new();
        self.bonds.iter().all(|group| {
            let mut first = None;
            group.len() >= 2
                // ERC skips companions and all but the first pad of a bond.
                && !self.is_stack_companion(&group[0])
                && group.iter().all(|number| {
                    used.insert(number)
                        && self
                            .pins
                            .iter()
                            .find(|p| p.number == *number)
                            .is_some_and(|p| {
                                let anchor = first.get_or_insert(p);
                                // The grid check already verified stack names and directions.
                                // Only an output can carry passive aliases onto a feedback net.
                                p.can_bond_to(anchor)
                                    && self.pins.iter().all(|q| {
                                        q.position_nm != p.position_nm
                                            || q.number == p.number
                                            // Every member of a passive stack must be listed.
                                            // Each listed pin must pass can_bond_to.
                                            || (anchor.electrical == "passive"
                                                && !q.hidden
                                                && q.unit == p.unit
                                                && q.style == p.style
                                                && group.contains(&q.number))
                                            || (p.number == anchor.number
                                                && p.electrical == "output"
                                                && q.hidden
                                                && q.electrical == "passive"
                                                && q.functions.is_empty())
                                    })
                            })
                })
        })
    }

    /// Local artwork bounds for initial fitting before the SVG has been measured.
    #[must_use]
    pub fn extents(&self) -> [Point; 2] {
        let mut min = [i32::MAX; 2];
        let mut max = [i32::MIN; 2];
        let mut add = |p: Point| {
            for i in 0..2 {
                min[i] = min[i].min(p[i]);
                max[i] = max[i].max(p[i]);
            }
        };
        for pin in &self.pins {
            add(pin.position_nm);
        }
        for g in &self.artwork.graphics {
            match &g.geometry {
                Geometry::Rectangle { start, end } => {
                    add(*start);
                    add(*end);
                }
                Geometry::Circle { center, radius_nm } => {
                    add(center.map(|x| x.saturating_sub(*radius_nm)));
                    add(center.map(|x| x.saturating_add(*radius_nm)));
                }
                Geometry::Arc { start, mid, end } => {
                    add(*start);
                    add(*mid);
                    add(*end);
                }
                Geometry::Polyline { points } => points.iter().copied().for_each(&mut add),
                Geometry::Bezier { points } => points.iter().copied().for_each(&mut add),
                Geometry::Text { label } => add(label.at),
            }
        }
        if min[0] > max[0] {
            [[0; 2]; 2]
        } else {
            [min, max]
        }
    }
}

/// Only identical fixed passive contacts at distinct sites can share a pad.
/// Apply the same rule to the schematic and the footprint pairing.
pub(crate) fn repeated_pads<'a>(
    pins: &'a [Terminal],
    supplies: &'a [Terminal],
    bonds: &[Vec<String>],
) -> Option<BTreeSet<&'a str>> {
    let mut first = BTreeMap::new();
    let mut repeated = BTreeSet::new();
    for pin in pins.iter().chain(supplies) {
        let number = pin.number.as_str();
        let Some(anchor) = first.insert(number, pin) else {
            continue;
        };
        if !supplies.is_empty()
            || pin.name != anchor.name
            || pin.shape != anchor.shape
            || [anchor, pin]
                .iter()
                .any(|p| p.electrical != "passive" || p.hidden || !p.functions.is_empty())
        {
            return None;
        }
        repeated.insert(number);
    }
    if !repeated.is_empty()
        && (has_stacks(pins)
            || bonds
                .iter()
                .flatten()
                .any(|pad| repeated.contains(pad.as_str())))
    {
        return None;
    }
    Some(repeated)
}

fn has_stacks(pins: &[Terminal]) -> bool {
    let mut positions = BTreeSet::new();
    pins.iter()
        .any(|pin| pin.hidden || !positions.insert(pin.position_nm))
}

/// Most pins a single unit may carry before a grid is refused.
const MAX_GRID_PINS: usize = 512;

/// Do not infer a shared rail from a placeholder, mechanical pad or exposed pad.
#[must_use]
pub fn valid_supply_name(name: &str) -> bool {
    name.len() <= 128
        && name.trim() == name
        && !name.chars().any(char::is_control)
        && !name.contains("${")
        && !matches!(
            name.to_ascii_uppercase().as_str(),
            "" | "~" | "NC" | "N/C" | "MECH" | "EP"
        )
}
/// Largest pin offset from the origin, in grid cells, on either axis.
const MAX_GRID_CELLS: i64 = 4095;
/// Exact candidate grids in nanometres, in order of preference: the normal
/// 1.27 mm grid, common metric grids at or below 1 mm, then imperial
/// fractions (1/40, 1/80, 1/100 and 1/200 inch).
const GRID_CANDIDATES_NM: [i32; 10] = [
    1_270_000, 1_000_000, 500_000, 250_000, 200_000, 100_000, 635_000, 317_500, 254_000, 127_000,
];

// Raw visibility must survive placement. A visible power input at a shared
// endpoint still needs a wire, whereas a hidden power input names a rail.
fn stack_conflict(pin: &Terminal, pad: &Terminal) -> Option<&'static str> {
    let named = !pin.name.trim().is_empty() && pin.name != "~";
    if pin.electrical == "no_connect" || pad.electrical == "no_connect" {
        Some("no-connect pads must stay separate")
    } else if pin.name != pad.name || !(named || pad.hidden && pin.electrical == "passive") {
        Some("pin names differ or are missing")
    } else if pin.angle != pad.angle {
        Some("lead directions differ")
    } else if pad.hidden && pad.electrical == "passive" && named {
        // KiCad expands a native number list into passive aliases. Only
        // the anchor has a drawn shape and may have alternate functions.
        None
    } else if pin.electrical != pad.electrical
        || !matches!(
            pin.electrical.as_str(),
            "passive"
                | "input"
                | "output"
                | "bidirectional"
                | "tri_state"
                | "open_collector"
                | "open_emitter"
                | "power_in"
                | "power_out"
        )
        || pad.hidden && pad.electrical == "power_in"
    {
        Some("electrical roles differ or cannot be stacked")
    } else if pin.shape != pad.shape || pin.length_nm != pad.length_nm {
        Some("lead shapes or lengths differ")
    } else if !pin.functions.is_empty() || !pad.functions.is_empty() {
        Some("pins with selectable functions require separate leads")
    } else {
        None
    }
}

/// Picks the first supported grid on which every pin position lies exactly.
///
/// Positions are never rounded. Returns `None` for no pins, more than 512
/// pins, an ambiguous stack, a pin without a canonical cardinal
/// direction, a pin more than 4095 cells from the origin on any axis, or when no
/// candidate grid divides every coordinate.
#[must_use]
pub fn grid_nm(pins: &[Terminal]) -> Option<i32> {
    placement_grid_nm(pins).ok()
}

/// Select a grid and explain which leads prevent placement.
///
/// # Errors
/// Returns a placement diagnostic for invalid pins, incompatible stacks or
/// coordinates outside the supported grids.
pub fn placement_grid_nm(pins: &[Terminal]) -> Result<i32, String> {
    if pins.is_empty()
        || pins.len() > MAX_GRID_PINS
        || pins
            .iter()
            .any(|pin| !matches!(pin.angle, 0 | 90 | 180 | 270) || !pin.valid_function())
    {
        return Err("Placement needs 1–512 pins with valid directions and functions.".into());
    }
    // Hidden power inputs are implicit supplies and never stack members.
    // Resolve only within the selected unit/style, independent of file order.
    let mut visible = BTreeMap::<Point, &Terminal>::new();
    for pin in pins.iter().filter(|pin| !pin.hidden) {
        match visible.entry(pin.position_nm) {
            std::collections::btree_map::Entry::Vacant(entry) => {
                entry.insert(pin);
            }
            std::collections::btree_map::Entry::Occupied(entry) => {
                let first = entry.get();
                if let Some(reason) = stack_conflict(first, pin) {
                    return Err(format!(
                        "Pads {} and {} overlap but {reason}.",
                        first.number, pin.number
                    ));
                }
            }
        }
    }
    for pad in pins.iter().filter(|pin| pin.hidden) {
        let Some(pin) = visible.get(&pad.position_nm) else {
            return Err(format!("Hidden pad {} has no visible lead.", pad.number));
        };
        if let Some(reason) = stack_conflict(pin, pad) {
            return Err(format!(
                "Hidden pad {} overlaps pad {} but {reason}.",
                pad.number, pin.number
            ));
        }
    }
    GRID_CANDIDATES_NM
        .iter()
        .copied()
        .find(|&grid| {
            let cell = i64::from(grid);
            visible.keys().flatten().all(|&coordinate| {
                let value = i64::from(coordinate);
                value % cell == 0 && value.abs() / cell <= MAX_GRID_CELLS
            })
        })
        .ok_or_else(|| "Pin coordinates do not fit a supported grid.".into())
}

#[cfg(test)]
mod grid_tests {
    use super::{Point, grid_nm};
    use crate::Terminal;

    fn pin_at(position_nm: Point, angle: u16) -> Terminal {
        Terminal {
            number: String::new(),
            show_stack_numbers: false,
            functions: vec![],
            function: 0,
            name: String::new(),
            electrical: String::new(),
            shape: String::new(),
            hidden: false,
            position_nm,
            angle,
            length_nm: 0,
            name_size_nm: 0,
            number_size_nm: 0,
            unit: 0,
            style: 0,
        }
    }

    fn pins(points: &[Point]) -> Vec<Terminal> {
        points.iter().map(|&point| pin_at(point, 0)).collect()
    }

    #[test]
    fn empty_input_has_no_grid() {
        assert_eq!(grid_nm(&[]), None);
    }

    #[test]
    fn normal_grid_wins_for_multiples_of_1_27_mm() {
        let set = pins(&[[0, 0], [-2_540_000, 1_270_000], [7_620_000, -3_810_000]]);
        assert_eq!(grid_nm(&set), Some(1_270_000));
    }

    #[test]
    fn single_pin_at_origin_uses_normal_grid() {
        assert_eq!(grid_nm(&pins(&[[0, 0]])), Some(1_270_000));
    }

    #[test]
    fn metric_grids_are_chosen_coarsest_first() {
        assert_eq!(
            grid_nm(&pins(&[[0, 0], [1_000_000, 2_000_000]])),
            Some(1_000_000)
        );
        assert_eq!(
            grid_nm(&pins(&[[0, 0], [500_000, 1_000_000]])),
            Some(500_000)
        );
        assert_eq!(grid_nm(&pins(&[[0, 0], [250_000, 750_000]])), Some(250_000));
        assert_eq!(grid_nm(&pins(&[[0, 0], [200_000, 600_000]])), Some(200_000));
        assert_eq!(grid_nm(&pins(&[[0, 0], [100_000, 300_000]])), Some(100_000));
    }

    #[test]
    fn imperial_fractions_are_used_when_metric_does_not_fit() {
        assert_eq!(
            grid_nm(&pins(&[[0, 0], [635_000, 1_905_000]])),
            Some(635_000)
        );
        assert_eq!(grid_nm(&pins(&[[0, 0], [317_500, 0]])), Some(317_500));
        assert_eq!(grid_nm(&pins(&[[0, 0], [254_000, 762_000]])), Some(254_000));
        assert_eq!(grid_nm(&pins(&[[0, 0], [127_000, 381_000]])), Some(127_000));
    }

    #[test]
    fn positions_are_never_rounded() {
        assert_eq!(grid_nm(&pins(&[[0, 0], [1_270_001, 0]])), None);
        assert_eq!(grid_nm(&pins(&[[123_400, 0]])), None);
    }

    #[test]
    fn unidentified_coincident_pins_are_refused() {
        let set = pins(&[[1_270_000, 0], [0, 0], [1_270_000, 0]]);
        assert_eq!(grid_nm(&set), None);
    }

    #[test]
    fn visible_leads_must_match_without_reclassifying_power_or_nc() {
        let mut a = pin_at([0, 0], 90);
        a.name = "GND".into();
        a.number = "2".into();
        a.electrical = "power_in".into();
        a.shape = "line".into();
        let mut b = a.clone();
        b.number = "3".into();
        let mut pair = [a, b];
        for _ in 0..2 {
            assert_eq!(grid_nm(&pair), Some(1_270_000));
            pair.reverse();
        }
        let mut rejected = pair.clone();
        rejected[1].angle = 270;
        assert_eq!(grid_nm(&rejected), None);
        rejected = pair.clone();
        "output".clone_into(&mut rejected[1].electrical);
        assert_eq!(grid_nm(&rejected), None);
        rejected = pair.clone();
        rejected[1].hidden = true;
        assert_eq!(grid_nm(&rejected), None);
        rejected = pair.clone();
        for pin in &mut rejected {
            "no_connect".clone_into(&mut pin.electrical);
        }
        assert_eq!(grid_nm(&rejected), None);
        let role = crate::PinFunction {
            name: "GND".into(),
            electrical: "power_in".into(),
            shape: "line".into(),
        };
        pair[1].functions = vec![role.clone(), role];
        assert!(pair[1].valid_function());
        assert_eq!(grid_nm(&pair), None);
    }

    #[test]
    fn hidden_passive_pads_must_match_one_visible_pin() {
        let mut supply = pin_at([0, -7_620_000], 90);
        supply.name = "V-".into();
        supply.number = "4".into();
        supply.electrical = "power_in".into();
        let mut pad = supply.clone();
        pad.number = "9".into();
        pad.hidden = true;
        pad.electrical = "passive".into();
        assert_eq!(grid_nm(std::slice::from_ref(&pad)), None);
        let mut group = [pad, supply];
        assert_eq!(grid_nm(&group), Some(1_270_000));
        group.reverse();
        assert_eq!(grid_nm(&group), Some(1_270_000));
        for kind in ["power_in", "output", "no_connect"] {
            kind.clone_into(&mut group[1].electrical);
            assert_eq!(grid_nm(&group), None);
        }
        "passive".clone_into(&mut group[1].electrical);
        group[1].angle = 270;
        assert_eq!(grid_nm(&group), None);
        group[1].angle = 90;
        "V+".clone_into(&mut group[1].name);
        assert_eq!(grid_nm(&group), None);
        "V-".clone_into(&mut group[1].name);
        "no_connect".clone_into(&mut group[0].electrical);
        assert_eq!(grid_nm(&group), None);
    }

    #[test]
    fn legacy_stacks_require_a_single_matching_lead() {
        let mut pin = pin_at([0, 0], 180);
        pin.number = "1".into();
        pin.electrical = "passive".into();
        pin.shape = "line".into();
        let mut pad = pin.clone();
        pad.number = "2".into();
        pad.hidden = true;
        let mut pair = [pad, pin];
        assert_eq!(grid_nm(&pair), Some(1_270_000));
        for member in &mut pair {
            "output".clone_into(&mut member.electrical);
        }
        assert_eq!(grid_nm(&pair), None);
        for member in &mut pair {
            "Y".clone_into(&mut member.name);
        }
        assert_eq!(grid_nm(&pair), Some(1_270_000));
        pair[0].length_nm = 1;
        assert_eq!(grid_nm(&pair), None);
        pair[0].length_nm = 0;
        "inverted".clone_into(&mut pair[0].shape);
        assert_eq!(grid_nm(&pair), None);
        "line".clone_into(&mut pair[0].shape);
        "input".clone_into(&mut pair[0].electrical);
        assert_eq!(grid_nm(&pair), None);
        for role in ["power_in", "no_connect", "unknown"] {
            for member in &mut pair {
                role.clone_into(&mut member.electrical);
            }
            assert_eq!(grid_nm(&pair), None);
        }
    }

    #[test]
    fn noncardinal_angle_is_refused() {
        let set = vec![pin_at([0, 0], 0), pin_at([1_270_000, 0], 45)];
        assert_eq!(grid_nm(&set), None);
        let set = vec![pin_at([0, 0], 0), pin_at([1_270_000, 0], 91)];
        assert_eq!(grid_nm(&set), None);
    }

    #[test]
    fn all_cardinal_angles_are_accepted() {
        let set: Vec<Terminal> = [0_u16, 90, 180, 270]
            .iter()
            .enumerate()
            .map(|(index, &angle)| {
                let x = i32::try_from(index).unwrap_or(0) * 1_270_000;
                pin_at([x, 0], angle)
            })
            .collect();
        assert_eq!(grid_nm(&set), Some(1_270_000));
    }

    #[test]
    fn pin_count_limit_is_512() {
        let make = |count: i32| -> Vec<Terminal> {
            (0..count)
                .map(|index| pin_at([index * 1_270_000, 0], 0))
                .collect()
        };
        assert_eq!(grid_nm(&make(512)), Some(1_270_000));
        assert_eq!(grid_nm(&make(513)), None);
    }

    #[test]
    fn offset_limit_is_4095_cells() {
        // The y coordinate pins the choice to the 0.1 mm grid.
        assert_eq!(grid_nm(&pins(&[[409_500_000, 100_000]])), Some(100_000));
        assert_eq!(grid_nm(&pins(&[[-409_500_000, 100_000]])), Some(100_000));
        assert_eq!(grid_nm(&pins(&[[409_600_000, 100_000]])), None);
        assert_eq!(grid_nm(&pins(&[[100_000, -409_600_000]])), None);
    }

    #[test]
    fn coarse_grid_is_preferred_over_one_that_exceeds_the_limit() {
        // 409.6 mm is 2048 cells of 0.2 mm, so a coarser exact grid fits.
        assert_eq!(grid_nm(&pins(&[[409_600_000, 0]])), Some(200_000));
    }

    #[test]
    fn extreme_coordinates_do_not_overflow() {
        assert_eq!(grid_nm(&pins(&[[i32::MIN, 0]])), None);
        assert_eq!(grid_nm(&pins(&[[i32::MAX, i32::MAX]])), None);
        assert_eq!(grid_nm(&pins(&[[i32::MIN, i32::MAX], [0, 0]])), None);
    }

    #[test]
    fn mixed_unsupported_pitch_has_no_grid() {
        // 1.27 mm and 1 mm share no supported common divisor.
        assert_eq!(
            grid_nm(&pins(&[[1_270_000, 0], [1_000_000, 1_000_000]])),
            None
        );
    }
}
