//! Check drawing topology on the same revision that is displayed. Contacts
//! are counted only after an entire item passes review.
use super::{Check, Circuit, Image, Label, Part, Point, Problem, Row, Section, Wire};
use std::collections::{BTreeMap, HashSet};

#[derive(Clone, Copy)]
pub(super) enum Item<'a> {
    Part(&'a Part),
    Wire(&'a Wire),
    Label(&'a Label),
}

impl Circuit {
    pub(super) fn rows(&self) -> impl Iterator<Item = (Row, Item<'_>)> {
        let row = |section| move |(index, item)| (Row { section, index }, item);
        self.parts
            .iter()
            .map(Item::Part)
            .enumerate()
            .map(row(Section::Parts))
            .chain(
                self.wires
                    .iter()
                    .map(Item::Wire)
                    .enumerate()
                    .map(row(Section::Wires)),
            )
            .chain(
                self.labels
                    .iter()
                    .map(Item::Label)
                    .enumerate()
                    .map(row(Section::Labels)),
            )
    }

    pub(super) fn get(&self, row: Row) -> Option<Item<'_>> {
        match row.section {
            Section::Parts => self.parts.get(row.index).map(Item::Part),
            Section::Wires => self.wires.get(row.index).map(Item::Wire),
            Section::Labels => self.labels.get(row.index).map(Item::Label),
        }
    }

    pub(super) fn inspect(&self, image: &Image) -> Check {
        let sites = self
            .rows()
            .flat_map(|(_, item)| item.pins())
            .collect::<Vec<_>>();
        let mut review = Review::default();
        for (row, item) in self.rows() {
            if let Some(message) = review.inspect(item, image, &sites, row.index) {
                let issues = match row.section {
                    Section::Parts => &mut review.check.issues.parts,
                    Section::Labels => &mut review.check.issues.labels,
                    Section::Wires => &mut review.check.issues.wires,
                };
                issues.resize(row.index + 1, None);
                issues[row.index] = Some(message.clone());
                review.check.problem.get_or_insert(Problem { row, message });
            } else {
                for point in item.pins() {
                    *review.contacts.entry(point.key()).or_default() += 1;
                }
            }
        }
        review.check.open = review
            .contacts
            .values()
            .filter(|&&count| count == 1)
            .count();
        review.check
    }
}

impl Item<'_> {
    pub(super) fn pins(self) -> impl Iterator<Item = Point> {
        let (first, second) = match self {
            Self::Part(part) => (part.pins.a, (part.kind != "GND").then_some(part.pins.b)),
            Self::Label(label) => (label.at, None),
            Self::Wire(wire) => (wire.a, Some(wire.b)),
        };
        std::iter::once(first).chain(second)
    }
}

impl Point {
    fn bounded(self, image: &Image) -> bool {
        let valid = |coordinate: Option<f64>, limit: u32| {
            coordinate.is_some_and(|n| n.fract() == 0.0 && (0.0..f64::from(limit)).contains(&n))
        };
        valid(self.x, image.width) && valid(self.y, image.height)
    }

    fn inside(self, wire: Wire) -> bool {
        let between =
            |a: Option<f64>, b: Option<f64>, v: Option<f64>| (a < v && v < b) || (b < v && v < a);
        if wire.a.x == wire.b.x {
            self.x == wire.a.x && between(wire.a.y, wire.b.y, self.y)
        } else {
            self.y == wire.a.y && between(wire.a.x, wire.b.x, self.x)
        }
    }
}

fn value_valid(part: &Part) -> bool {
    let unit = match part.kind.as_str() {
        "R" => 'Ω',
        "C" => 'F',
        "L" => 'H',
        "V" => 'V',
        _ => return false,
    };
    let text = part.value.trim();
    let value = text.strip_suffix(unit).map_or(text, str::trim_end);
    let normalized = value.to_ascii_lowercase();
    let number = normalized
        .strip_suffix("meg")
        .or_else(|| normalized.strip_suffix(['f', 'p', 'n', 'u', 'µ', 'm', 'k', 'g', 't']))
        .unwrap_or(&normalized);
    number
        .parse::<f64>()
        .is_ok_and(|n| n.is_finite() && (part.kind == "V" || n > 0.0))
}

#[derive(Default)]
struct Review {
    check: Check,
    contacts: BTreeMap<String, usize>,
    references: HashSet<String>,
    paths: HashSet<[String; 2]>,
}

impl Review {
    fn label(&self, label: &Label) -> Option<String> {
        if !(1..=64).contains(&label.text.len())
            || !label
                .text
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'_')
        {
            return Some("Use up to 64 letters, numbers or underscores for the net name.".into());
        }
        (!self.contacts.contains_key(&label.at.key()))
            .then(|| "Move the label to a pin or wire endpoint.".into())
    }

    fn component(&mut self, part: &Part) -> Option<String> {
        let fresh = self.references.insert(part.label.clone());
        if !fresh
            || !part
                .label
                .strip_prefix(part.kind.as_str())
                .is_some_and(|suffix| {
                    (1..=31).contains(&suffix.len()) && suffix.bytes().all(|c| c.is_ascii_digit())
                })
        {
            return Some(format!(
                "Enter a unique numbered reference such as {}1.",
                part.kind
            ));
        }
        (!value_valid(part))
            .then(|| "Enter a numeric component value with an optional engineering suffix.".into())
    }

    fn inspect(
        &mut self,
        item: Item<'_>,
        image: &Image,
        sites: &[Point],
        index: usize,
    ) -> Option<String> {
        if !item.pins().all(|pin| pin.bounded(image)) {
            return Some("Use integer pixel coordinates inside the image.".into());
        }
        let wire = match item {
            Item::Label(label) => return self.label(label),
            Item::Part(part) if part.kind == "GND" => return None,
            Item::Part(part) => part.pins,
            Item::Wire(wire) => *wire,
        };
        if wire.a.x == wire.b.x && wire.a.y == wire.b.y {
            return Some("The two endpoints must be distinct.".into());
        }
        if wire.a.x != wire.b.x && wire.a.y != wire.b.y {
            return Some("Align the two endpoints horizontally or vertically.".into());
        }
        if let Item::Part(part) = item {
            if let Some(error) = self.component(part) {
                return Some(error);
            }
        } else {
            let mut path = [wire.a.key(), wire.b.key()];
            path.sort_unstable();
            if !self.paths.insert(path) {
                return Some("Remove the duplicate wire.".into());
            }
        }
        let point = sites.iter().copied().find(|p| p.inside(wire))?;
        let key = point.key();
        if matches!(item, Item::Wire(_)) {
            self.check.junctions.insert(index, point);
            Some(format!("Split the wire at ({key}) or move the endpoint."))
        } else {
            Some(format!(
                "Move the endpoint at ({key}) outside the component."
            ))
        }
    }
}
